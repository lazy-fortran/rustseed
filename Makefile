# Fetches fortseed at a fixed commit and uses its rules. rustc checks both R1 and R2.
#   make -j4 test                 ARCH=riscv64 or ARCH=aarch64 for another processor, with qemu-user
FORTSEED_COMMIT := c98d8de463be337dd1a09af247b04b2d27b01b84
FORTSEED ?= build/fortseed-$(FORTSEED_COMMIT)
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
