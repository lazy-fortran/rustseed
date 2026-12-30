// The mathematics that rustls needs for TLS 1.3, from packages in pure Rust: one cipher, one key exchange and the signatures of
// today's certificates. RSA is here, on whole numbers of 4096 bits
use crypto_bigint::modular::runtime_mod::{DynResidue, DynResidueParams};
use crypto_bigint::{Encoding, U4096, U64};
use ed25519_compact::x25519::{PublicKey, SecretKey};
use hmac::Mac;
use orion::hazardous::aead::chacha20poly1305 as cipher;
use p256::ecdsa::signature::hazmat::PrehashVerifier;
use rustls::crypto::cipher::{
    make_tls13_aad, AeadKey, InboundOpaqueMessage, InboundPlainMessage, Iv, MessageDecrypter, MessageEncrypter, Nonce,
    OutboundOpaqueMessage, OutboundPlainMessage, PrefixedPayload, Tls13AeadAlgorithm, UnsupportedOperationError,
};
use rustls::crypto::tls13::HkdfUsingHmac;
use rustls::crypto::{hash, hmac as keyed, ActiveKeyExchange, CipherSuiteCommon, CryptoProvider, GetRandomFailed};
use rustls::crypto::{KeyProvider, SecureRandom, SharedSecret, SupportedKxGroup, WebPkiSupportedAlgorithms};
use rustls::pki_types::{alg_id, AlgorithmIdentifier, InvalidSignature, PrivateKeyDer, SignatureVerificationAlgorithm};
use rustls::{CipherSuite, ConnectionTrafficSecrets, ContentType, Error, NamedGroup, ProtocolVersion, SignatureScheme};
use rustls::{PeerMisbehaved, SupportedCipherSuite, Tls13CipherSuite};
use sha2::{Digest, Sha256, Sha384, Sha512};
use std::fs::File;
use std::io::Read;

pub fn provider() -> CryptoProvider {
    CryptoProvider {
        cipher_suites: vec![SupportedCipherSuite::Tls13(&SUITE)],
        kx_groups: vec![&Exchange],
        signature_verification_algorithms: SIGNATURES,
        secure_random: &Random,
        key_provider: &NoKeys,
    }
}

static SUITE: Tls13CipherSuite = Tls13CipherSuite {
    common: CipherSuiteCommon {
        suite: CipherSuite::TLS13_CHACHA20_POLY1305_SHA256,
        hash_provider: &Hash,
        confidentiality_limit: u64::MAX,
    },
    hkdf_provider: &HkdfUsingHmac(&Keyed),
    aead_alg: &ChaCha,
    quic: None,
};

// Random numbers of the operating system
#[derive(Debug)]
struct Random;

impl SecureRandom for Random {
    fn fill(&self, bytes: &mut [u8]) -> Result<(), GetRandomFailed> {
        File::open("/dev/urandom").and_then(|mut file| file.read_exact(bytes)).map_err(|_| GetRandomFailed)
    }
}

// A client of cargo has no certificate of its own
#[derive(Debug)]
struct NoKeys;

impl KeyProvider for NoKeys {
    fn load_private_key(&self, _: PrivateKeyDer<'static>) -> Result<std::sync::Arc<dyn rustls::sign::SigningKey>, Error> {
        Err(Error::General("no certificates of clients".into()))
    }
}

// SHA-256, alone and with a key
struct Hash;
#[derive(Clone)]
struct Hashing(Sha256);

impl hash::Hash for Hash {
    fn start(&self) -> Box<dyn hash::Context> {
        Box::new(Hashing(Sha256::new()))
    }
    fn hash(&self, data: &[u8]) -> hash::Output {
        hash::Output::new(&Sha256::digest(data))
    }
    fn output_len(&self) -> usize {
        32
    }
    fn algorithm(&self) -> hash::HashAlgorithm {
        hash::HashAlgorithm::SHA256
    }
}

impl hash::Context for Hashing {
    fn fork_finish(&self) -> hash::Output {
        hash::Output::new(&self.0.clone().finalize())
    }
    fn fork(&self) -> Box<dyn hash::Context> {
        Box::new(self.clone())
    }
    fn finish(self: Box<Self>) -> hash::Output {
        self.fork_finish()
    }
    fn update(&mut self, data: &[u8]) {
        self.0.update(data)
    }
}

struct Keyed;
struct Key(hmac::Hmac<Sha256>);

impl keyed::Hmac for Keyed {
    fn with_key(&self, key: &[u8]) -> Box<dyn keyed::Key> {
        Box::new(Key(hmac::Hmac::new_from_slice(key).expect("a key of any length")))
    }
    fn hash_output_len(&self) -> usize {
        32
    }
}

impl keyed::Key for Key {
    fn sign_concat(&self, first: &[u8], middle: &[&[u8]], last: &[u8]) -> keyed::Tag {
        let mut mac = self.0.clone();
        mac.update(first);
        middle.iter().for_each(|part| mac.update(part));
        mac.update(last);
        keyed::Tag::new(&mac.finalize().into_bytes())
    }
    fn tag_len(&self) -> usize {
        32
    }
}

// The cipher ChaCha20 with the seal Poly1305 of 16 bytes
const SEAL: usize = 16;
struct ChaCha;
struct Direction {
    key: cipher::SecretKey,
    iv: Iv,
}

impl Direction {
    fn new(key: AeadKey, iv: Iv) -> Box<Direction> {
        Box::new(Direction { key: cipher::SecretKey::from_slice(key.as_ref()).expect("32 bytes"), iv })
    }
    fn nonce(&self, number: u64) -> cipher::Nonce {
        cipher::Nonce::from(Nonce::new(&self.iv, number).0)
    }
}

impl Tls13AeadAlgorithm for ChaCha {
    fn encrypter(&self, key: AeadKey, iv: Iv) -> Box<dyn MessageEncrypter> {
        Direction::new(key, iv)
    }
    fn decrypter(&self, key: AeadKey, iv: Iv) -> Box<dyn MessageDecrypter> {
        Direction::new(key, iv)
    }
    fn key_len(&self) -> usize {
        32
    }
    fn extract_keys(&self, key: AeadKey, iv: Iv) -> Result<ConnectionTrafficSecrets, UnsupportedOperationError> {
        Ok(ConnectionTrafficSecrets::Chacha20Poly1305 { key, iv })
    }
}

impl MessageEncrypter for Direction {
    fn encrypt(&mut self, message: OutboundPlainMessage<'_>, number: u64) -> Result<OutboundOpaqueMessage, Error> {
        let length = self.encrypted_payload_len(message.payload.len());
        let mut plain = message.payload.to_vec();
        plain.push(message.typ.into());
        let mut sealed = vec![0; length];
        cipher::seal(&self.key, &self.nonce(number), &plain, Some(&make_tls13_aad(length)), &mut sealed)
            .map_err(|_| Error::EncryptError)?;
        let mut payload = PrefixedPayload::with_capacity(length);
        payload.extend_from_slice(&sealed);
        Ok(OutboundOpaqueMessage::new(ContentType::ApplicationData, ProtocolVersion::TLSv1_2, payload))
    }
    fn encrypted_payload_len(&self, length: usize) -> usize {
        length + 1 + SEAL
    }
}

impl MessageDecrypter for Direction {
    fn decrypt<'a>(&mut self, mut message: InboundOpaqueMessage<'a>, number: u64) -> Result<InboundPlainMessage<'a>, Error> {
        let sealed = message.payload.to_vec();
        let length = sealed.len().checked_sub(SEAL).ok_or(Error::DecryptError)?;
        let aad = make_tls13_aad(sealed.len());
        cipher::open(&self.key, &self.nonce(number), &sealed, Some(&aad), &mut message.payload[..length])
            .map_err(|_| Error::DecryptError)?;
        message.payload.truncate(length);
        message.into_tls13_unpadded_message()
    }
}

// The key exchange X25519
#[derive(Debug)]
struct Exchange;
struct Exchanging {
    secret: SecretKey,
    public: PublicKey,
}

impl SupportedKxGroup for Exchange {
    fn start(&self) -> Result<Box<dyn ActiveKeyExchange>, Error> {
        let mut bytes = [0; 32];
        Random.fill(&mut bytes)?;
        let secret = SecretKey::new(bytes);
        let public = secret.recover_public_key().map_err(|_| GetRandomFailed)?;
        Ok(Box::new(Exchanging { secret, public }))
    }
    fn name(&self) -> NamedGroup {
        NamedGroup::X25519
    }
}

impl ActiveKeyExchange for Exchanging {
    fn complete(self: Box<Self>, other: &[u8]) -> Result<SharedSecret, Error> {
        let wrong = Error::PeerMisbehaved(PeerMisbehaved::InvalidKeyShare);
        let other = <[u8; 32]>::try_from(other).map_err(|_| wrong.clone())?;
        let shared = PublicKey::new(other).dh(&self.secret).map_err(|_| wrong)?;
        Ok(SharedSecret::from(&shared[..]))
    }
    fn pub_key(&self) -> &[u8] {
        &self.public[..]
    }
    fn group(&self) -> NamedGroup {
        NamedGroup::X25519
    }
}

// The signatures of certificates and of the server
#[derive(Debug, Clone, Copy)]
enum Digested {
    By256,
    By384,
    By512,
}

impl Digested {
    fn of(self, parts: &[&[u8]]) -> Vec<u8> {
        let bytes = parts.concat();
        match self {
            Digested::By256 => Sha256::digest(bytes).to_vec(),
            Digested::By384 => Sha384::digest(bytes).to_vec(),
            Digested::By512 => Sha512::digest(bytes).to_vec(),
        }
    }
}

#[derive(Debug, Clone, Copy)]
enum Kind {
    P256,
    P384,
    Rsa,
    RsaPss,
}

#[derive(Debug)]
struct Signature(Kind, Digested, AlgorithmIdentifier, AlgorithmIdentifier);

macro_rules! signatures {
    ($($scheme:ident $name:ident $kind:ident $digest:ident $key:ident $id:ident)*) => {
        $(static $name: Signature = Signature(Kind::$kind, Digested::$digest, alg_id::$key, alg_id::$id);)*
        const SIGNATURES: WebPkiSupportedAlgorithms = WebPkiSupportedAlgorithms {
            all: &[$(&$name),* , &P256_BY_384, &P384_BY_256],
            mapping: &[$((SignatureScheme::$scheme, &[&$name])),*],
        };
    };
}
signatures! {
    ECDSA_NISTP256_SHA256 P256_BY_256 P256 By256 ECDSA_P256 ECDSA_SHA256
    ECDSA_NISTP384_SHA384 P384_BY_384 P384 By384 ECDSA_P384 ECDSA_SHA384
    RSA_PSS_SHA256 PSS_BY_256 RsaPss By256 RSA_ENCRYPTION RSA_PSS_SHA256
    RSA_PSS_SHA384 PSS_BY_384 RsaPss By384 RSA_ENCRYPTION RSA_PSS_SHA384
    RSA_PSS_SHA512 PSS_BY_512 RsaPss By512 RSA_ENCRYPTION RSA_PSS_SHA512
    RSA_PKCS1_SHA256 RSA_BY_256 Rsa By256 RSA_ENCRYPTION RSA_PKCS1_SHA256
    RSA_PKCS1_SHA384 RSA_BY_384 Rsa By384 RSA_ENCRYPTION RSA_PKCS1_SHA384
    RSA_PKCS1_SHA512 RSA_BY_512 Rsa By512 RSA_ENCRYPTION RSA_PKCS1_SHA512
}
// These two occur in certificates only
static P256_BY_384: Signature = Signature(Kind::P256, Digested::By384, alg_id::ECDSA_P256, alg_id::ECDSA_SHA384);
static P384_BY_256: Signature = Signature(Kind::P384, Digested::By256, alg_id::ECDSA_P384, alg_id::ECDSA_SHA256);

impl SignatureVerificationAlgorithm for Signature {
    fn verify_signature(&self, key: &[u8], message: &[u8], signature: &[u8]) -> Result<(), InvalidSignature> {
        let digest = self.1.of(&[message]);
        let right = match self.0 {
            Kind::P256 => p256::ecdsa::VerifyingKey::from_sec1_bytes(key)
                .and_then(|key| key.verify_prehash(&digest, &p256::ecdsa::Signature::from_der(signature)?))
                .is_ok(),
            Kind::P384 => p384::ecdsa::VerifyingKey::from_sec1_bytes(key)
                .and_then(|key| key.verify_prehash(&digest, &p384::ecdsa::Signature::from_der(signature)?))
                .is_ok(),
            Kind::Rsa => rsa(key, signature).map_or(false, |(padded, _)| padded == padding(self.1, &digest, padded.len())),
            Kind::RsaPss => rsa(key, signature).map_or(false, |(padded, bits)| salted(self.1, &digest, padded, bits)),
        };
        right.then_some(()).ok_or(InvalidSignature)
    }
    fn public_key_alg_id(&self) -> AlgorithmIdentifier {
        self.2
    }
    fn signature_alg_id(&self) -> AlgorithmIdentifier {
        self.3
    }
}

// signature^exponent mod modulus, as many bytes as the modulus has, and the number of bits of the modulus. The key is a sequence (0x30)
// of the two whole numbers (0x02), each with its length in front
#[allow(deprecated)]
fn rsa(key: &[u8], signature: &[u8]) -> Option<(Vec<u8>, usize)> {
    fn part<'a>(kind: u8, bytes: &mut &'a [u8]) -> Option<&'a [u8]> {
        let (&[found, short], mut rest) = bytes.split_first_chunk::<2>()?;
        let mut length = short as usize;
        if short >= 0x80 {
            let digits = rest.get(..length - 0x80).filter(|digits| (1..=2).contains(&digits.len()))?;
            length = digits.iter().fold(0, |length, &digit| length << 8 | digit as usize);
            rest = &rest[digits.len()..];
        }
        let inner = rest.get(..length).filter(|_| found == kind)?;
        *bytes = &rest[length..];
        Some(inner)
    }
    let (mut all, mut wide) = (key, [0; 512]);
    let mut numbers = part(0x30, &mut all)?;
    let modulus = part(0x02, &mut numbers)?.strip_prefix(&[0])?;
    let exponent = part(0x02, &mut numbers)?;
    let size = modulus.len();
    if !all.is_empty() || !numbers.is_empty() || !(256..=512).contains(&size) || modulus[0] == 0 || signature.len() != size {
        return None;
    }
    if exponent.len() > 5 || exponent.first()? >= &0x80 {
        return None;
    }
    wide[512 - size..].copy_from_slice(modulus);
    let n = U4096::from_be_bytes(wide);
    wide[512 - size..].copy_from_slice(signature);
    let s = U4096::from_be_bytes(wide);
    let e = exponent.iter().fold(0, |e, &digit| e << 8 | digit as u64);
    if s >= n || e < 3 || e % 2 == 0 {
        return None;
    }
    let params = Option::from(DynResidueParams::new_checked(&n))?;
    let power = DynResidue::new(&s, params).pow_bounded_exp(&U64::from_u64(e), 40).retrieve();
    Some((power.to_be_bytes()[512 - size..].to_vec(), size * 8 - modulus[0].leading_zeros() as usize))
}

// RFC 8017, 9.2: 0, 1, many 255, 0, the name of the digest, the digest
fn padding(by: Digested, digest: &[u8], size: usize) -> Vec<u8> {
    let (kind, length) = match by {
        Digested::By256 => (1, 32),
        Digested::By384 => (2, 48),
        Digested::By512 => (3, 64),
    };
    let name = [0x30, 17 + length, 0x30, 13, 6, 9, 0x60, 0x86, 0x48, 1, 0x65, 3, 4, 2, kind, 5, 0, 4, length];
    let mut padded = vec![255; size - name.len() - digest.len()];
    padded[0] = 0;
    padded[1] = 1;
    *padded.last_mut().unwrap() = 0;
    padded.extend(name);
    padded.extend(digest);
    padded
}

// RFC 8017, 9.1.2, with a salt as long as the digest
fn salted(by: Digested, digest: &[u8], mut padded: Vec<u8>, bits: usize) -> bool {
    let length = digest.len();
    if (bits - 1) % 8 == 0 && padded.remove(0) != 0 {
        return false;
    }
    let unused = 8 * padded.len() - (bits - 1);
    if padded.pop() != Some(0xbc) || padded[0].leading_zeros() < unused as u32 {
        return false;
    }
    let check = padded.split_off(padded.len() - length);
    let mask = (0u32..).flat_map(|i| by.of(&[&check, &i.to_be_bytes()]));
    padded.iter_mut().zip(mask).for_each(|(byte, mask)| *byte ^= mask);
    padded[0] &= 255 >> unused;
    let (zeros, salt) = padded.split_at(padded.len() - length);
    let (one, zeros) = zeros.split_last().unwrap();
    *one == 1 && zeros.iter().all(|&zero| zero == 0) && by.of(&[&[0; 8], digest, salt]) == check
}

#[cfg(test)]
mod tests {
    use super::*;

    // The test network_slow makes the keys and the signatures by OpenSSL
    #[test]
    fn signatures_of_others() {
        for (name, signature) in [
            ("p256-256", &P256_BY_256), ("p256-384", &P256_BY_384), ("p384-384", &P384_BY_384), ("p384-256", &P384_BY_256),
            ("rsa2048-256", &RSA_BY_256), ("rsa3072-384", &RSA_BY_384), ("rsa4096-512", &RSA_BY_512),
            ("pss2048-256", &PSS_BY_256), ("pss3072-384", &PSS_BY_384), ("pss4096-512", &PSS_BY_512), ("pss2049-256", &PSS_BY_256),
        ] {
            let read = |end: &str| std::fs::read(format!("{}/{name}.{end}", std::env::var("SIGNATURES").unwrap())).unwrap();
            let (key, mut signed) = (read("key"), read("signature"));
            assert!(signature.verify_signature(&key, b"message", &signed).is_ok(), "{name}");
            assert!(signature.verify_signature(&key, b"massage", &signed).is_err(), "{name}, another message");
            *signed.last_mut().unwrap() ^= 1;
            assert!(signature.verify_signature(&key, b"message", &signed).is_err(), "{name}, another signature");
        }
    }
}
