// The part of the crate crypto-hash that cargo uses, without OpenSSL: SHA-256 by the crate sha2
use sha2::{Digest, Sha256};
use std::io::{Result, Write};

pub enum Algorithm {
    SHA256,
}

pub struct Hasher(Sha256);

impl Hasher {
    pub fn new(_: Algorithm) -> Hasher {
        Hasher(Sha256::new())
    }
    pub fn finish(&mut self) -> Vec<u8> {
        self.0.finalize_reset().to_vec()
    }
}

impl Write for Hasher {
    fn write(&mut self, bytes: &[u8]) -> Result<usize> {
        self.0.update(bytes);
        Ok(bytes.len())
    }
    fn flush(&mut self) -> Result<()> {
        Ok(())
    }
}
