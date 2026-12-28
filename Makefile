# Fetches fortseed at a fixed commit and uses its rules. rustc checks both R1 and R2.
#   make -j4 test                 ARCH=riscv64 or ARCH=aarch64 for another processor, with qemu-user
FORTSEED_COMMIT := 3d5a9a88d93b912ea0b531412bbdd92d9b98ab84
# The archive of a release contains it already
FORTSEED ?= $(if $(wildcard fortseed/stage.mk),fortseed,build/fortseed-$(FORTSEED_COMMIT))
FIRST := r1
STAGE := r2
SOURCES := r2.rs
SUFFIX := rs
include $(FORTSEED)/stage.mk

build/fortseed-$(FORTSEED_COMMIT)/stage.mk:
	@mkdir -p $(@D)
	git -C $(@D) init -q
	git -C $(@D) fetch -q --depth 1 https://github.com/lazy-fortran/fortseed $(FORTSEED_COMMIT)
	git -C $(@D) -c advice.detachedHead=false checkout -q FETCH_HEAD

build/host: r2.rs host.rs
	@mkdir -p build
	rustc -O -A warnings -o $@ $<
include r3.mk
include network/network.mk

# One file with all sources of this repository and of fortseed, texts only, and the crate that contains it. Nothing is published by this
RELEASE := 1.0.0
.PHONY: archive crate
archive: build/rustseed-$(RELEASE).tar
	gzip -n9 < $< > $<.gz
	cd build && sha256sum rustseed-$(RELEASE).tar.gz | tee rustseed-$(RELEASE).tar.gz.sha256
build/rustseed-$(RELEASE).tar: $(FORTSEED)/stage.mk $(shell git ls-files 2> /dev/null)
	tar --format=ustar --mode='u=rwX,go=rX' --exclude=.git --exclude=.github --exclude=.gitignore --exclude=$(FORTSEED)/build --sort=name \
		--owner=0 --group=0 --numeric-owner --mtime='2026-12-28 00:00Z' --transform='s,^$(FORTSEED),fortseed,;s,^,rustseed-$(RELEASE)/,' \
		-cf $@ $$(git ls-files) $(FORTSEED)
crate: build/rustseed-$(RELEASE).tar $(wildcard crate/*)
	@mkdir -p build/crate
	cp crate/* LICENSE-MIT LICENSE-APACHE build/crate
	cp $< build/crate/rustseed.tar
	cd build/crate && cargo package --allow-dirty
