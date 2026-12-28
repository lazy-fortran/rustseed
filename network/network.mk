# The library network, by which cargo reaches crates.io, and its test:  make network CARGO=... RUSTC=...
CARGO ?= cargo
P256 := c9863ad85fa8f4460f9c48cb909d38a0d689dba1f6f6988a5e3e0d31071bcd4b
N := build/network
NETWORK := $(wildcard network/*.rs) network/Cargo.toml $N/config.toml
WITH = --config $N/config.toml --offline --release --manifest-path network/Cargo.toml --target-dir $N/target

.PHONY: network
network: $N/tested $N/target/release/libnetwork.a

# The packages that rustc brings along, and p256
$N/p256.crate:
	@mkdir -p $(@D)
	curl -fsSL -o $@.new https://static.crates.io/crates/p256/p256-0.13.2.crate
	echo "$(P256)  $@.new" | sha256sum -c -
	mv $@.new $@
build/p256-0.13.2/src/lib.rs: $N/p256.crate
	tar -xzf $< -C build
	touch $@
$N/config.toml: $X.tar.xz $N/p256.crate
	mkdir -p $N/packages
	tar -xJf $< -C $N/packages --strip-components=2 --wildcards 'rustc-$(VERSION)-src/vendor/*'
	tar -xzf $N/p256.crate -C $N/packages
	echo '{"files":{},"package":"$(P256)"}' > $N/packages/p256-0.13.2/.cargo-checksum.json
	printf '[source.crates-io]\nreplace-with = "here"\n[source.here]\ndirectory = "$(abspath $N/packages)"\n' > $@

$N/target/release/libnetwork.a: $(NETWORK)
	$(CARGO) build $(WITH)

# Signatures of the word message by OpenSSL, each with its key
KEYS := p256 p384 rsa2048 rsa2049 rsa3072 rsa4096
$(KEYS:%=$N/signatures/%.pem): $N/signatures/%.pem:
	@mkdir -p $(@D)
	printf message > $(@D)/message
	openssl genpkey -out $@ $(if $(filter rsa%,$*),-algorithm RSA -pkeyopt rsa_keygen_bits:$(*:rsa%=%),-algorithm EC -pkeyopt ec_paramgen_curve:$(*:p%=P-%))
$N/signatures/%.made: $(KEYS:%=$N/signatures/%.pem)
	openssl dgst -sha$(lastword $(subst -, ,$*)) -sign $(@D)/$(subst pss,rsa,$(firstword $(subst -, ,$*))).pem \
		$(if $(filter pss%,$*),-sigopt rsa_padding_mode:pss -sigopt rsa_pss_saltlen:digest) -out $(@D)/$*.signature $(@D)/message
	$(if $(filter p256% p384%,$*),openssl pkey -in $(@D)/$(firstword $(subst -, ,$*)).pem -pubout -outform DER | tail -c $(if $(filter p256%,$*),65,97), \
		openssl rsa -in $(@D)/$(subst pss,rsa,$(firstword $(subst -, ,$*))).pem -RSAPublicKey_out -outform DER) > $(@D)/$*.key
	@touch $@
SIGNATURES := p256-256 p256-384 p384-384 p384-256 rsa2048-256 rsa3072-384 rsa4096-512 pss2048-256 pss2049-256 pss3072-384 pss4096-512
$N/tested: $(NETWORK) $(SIGNATURES:%=$N/signatures/%.made)
	SIGNATURES=$(abspath $N/signatures) $(CARGO) test $(WITH)
	@touch $@
