# R3 is built by R2. It writes assembly and translates itself. On x86-64 it then translates rustc 1.100, which builds everything that follows
VERSION := 1.100.0
RUSTC_SHA256 := 90dab90b8084eb57c35ae2b1d0b70c8e5138ace6023b22c60a5a400f586f63b2
R3 := r3/main.rs $(sort $(filter-out r3/main.rs r3/host.rs,$(wildcard r3/*.rs)))
X := build/rustc-$(VERSION)-src
O := build/made$(if $(filter x86_64,$(ARCH)),,-$(ARCH))
A := $(abspath $O)
JOBS ?= $(shell nproc)
# Programs of R3 start without the starter
QEMU := $(if $(filter $(ARCH),$(HOST)),,qemu-$(ARCH))

.PHONY: r3 rustc cargo same hashes
r3: $(B)/same-r3 $O/r3/same

$(B)/r3-by-r2: $(R3) $(B)/r2
	cat $(R3) | $(RUN) $(B)/r2 > $@.a2
	cat $@.a2 $(FORTSEED)/runtime.a2 | $(RUN) $(S)/a2 > $@.new && mv $@.new $@
$(B)/same-r3: $(R3) $(B)/r3-by-r2 build/host
	cat $(R3) | build/host | cmp - $(B)/r3-by-r2.a2
	@touch $@

$X.tar.xz:
	@mkdir -p $(@D)
	curl -fsSL -o $@.new https://static.rust-lang.org/dist/$(@F)
	echo "$(RUSTC_SHA256)  $@.new" | sha256sum -c -
	mv $@.new $@
$X/version: $X.tar.xz
	tar -xJf $< -C build
	touch $@

# $(1) = name of a program, which is made in $O/$(1), $(2) = R3, $(3) = its plan behind that of the library, $(4) = the program that answers
# for its procedural macros and also wants to know the release. The plan is the first file that R3 reads. Behind it follow the source of this repository, that of rustc and the
# files that programs wrote before. R3 stops with a list of the uses of procedural macros whose result it does not know yet
RELEASE_VARIABLES := $(shell sed -n 's/^env \(.*\) \(.*\)/\1=\2/p' rustc/release.plan)
SOURCES_OF = sed -nE 's,^crate [^ ]+ [^ ]+ ((library|compiler|vendor)/.*),\1,p' $(1) | sed -E 's,/[^/]*[.]rs$$,,'
define translate =
@mkdir -p $O/$(1)
{ echo answers answers; sed 's/x86_64/$(ARCH)/g' rustc/computer.plan rustc/release.plan rustc/std.plan; cat $(3); } > $O/$(1)/plan
: > $O/$(1)/answers
cd $X && find $$($(call SOURCES_OF,$A/$(1)/plan)) library/stdarch/crates/core_arch library/portable-simd library/backtrace \
	library/compiler-builtins vendor/*/data vendor/*/README.md compiler/*/README.md -type f | grep -v '/tests/.*/\|[.]c$$\|[.]h$$' | LC_ALL=C sort -u > $A/$(1)/files
while :; do \
	tar --hard-dereference --format=gnu -P -cf $O/$(1)/in.tar --transform 's|^$O/out|/out|' -C $A/$(1) plan answers \
		-C $(CURDIR) $(wildcard r3/*.rs rustc/*.rs system/*.rs linker/*.rs assembler/*.rs builder/*.rs tests/r3/*.rs) \
		$$(ls -d $O/out 2> /dev/null) -C $(abspath $X) -T $A/$(1)/files; \
	$(2) < $O/$(1)/in.tar > $O/$(1)/out.a2 2> $O/$(1)/log || { tail -n 3 $O/$(1)/log; exit 1; }; \
	head -n 1 $O/$(1)/out.a2 | grep -qx wanted || break; \
	tail -n +2 $O/$(1)/out.a2 | env $(RELEASE_VARIABLES) $(QEMU) $(4) >> $O/$(1)/answers || exit 1; \
done
cat r3/$(ARCH).a2 r3/common.a2 $O/$(1)/out.a2 | $(RUN) $(S)/a2 > $O/$(1)/program.new
chmod +x $O/$(1)/program.new
mv $O/$(1)/program.new $O/$(1)/program
endef
SYSTEM := rustc/computer.plan rustc/release.plan rustc/std.plan r3/$(ARCH).a2 r3/common.a2 $(wildcard system/*.rs) $X/version
# The plan of a program that uses nothing but the library: $(1) = edition and file
simple = @mkdir -p $(@D); echo 'crate main $(1)' > $(@D)/main.plan

# R3 from R3 by R2, then the same from itself
$O/r3/program: $(R3) r3/host.rs $(SYSTEM) $(B)/r3-by-r2
	$(call simple,2018 r3/main.rs)
	$(call translate,r3,$(RUN) $(B)/r3-by-r2,$O/r3/main.plan)
$O/r3/same: $O/r3/program
	$(QEMU) $< < $O/r3/in.tar | cmp - $O/r3/out.a2
	@touch $@

# Test programs. The names of those that end with a panic begin with stopped_. NAME.expected comes from the official rustc
$O/tests/%/program: tests/r3/%.rs $(SYSTEM) $O/r3/program
	$(call simple,2024 tests/r3/$*.rs)
	$(call translate,tests/$*,$(QEMU) $O/r3/program,$O/tests/$*/main.plan)
$O/tests/%.passed: $O/tests/%/program tests/r3/%.expected
	ulimit -c 0; timeout 100 $(QEMU) $< > $@.output 2> $@.error < /dev/null; test $$? = $(if $(filter stopped_%,$*),134,0)
	cmp $@.output tests/r3/$*.expected
	@touch $@
R3_TESTS := $(patsubst tests/r3/%.rs,$O/tests/%.passed,$(wildcard tests/r3/*.rs))
r3: $(R3_TESTS)
	@echo "R3 translates itself to the same bytes and $(words $(R3_TESTS)) test programs correctly"

# The tools of rustc that others have in C or C++, and the builder
TOOLS := linker assembler builder
$(TOOLS:%=$O/%/program): $O/%/program: $(wildcard linker/*.rs assembler/*.rs builder/*.rs) $(SYSTEM) $O/r3/program
	$(call simple,2021 $*/main.rs)
	$(call translate,$*,$(QEMU) $O/r3/program,$O/$*/main.plan)

# Programs in the packages of rustc that write a part of the source. The names of the modules in private.rs contain the version of the package
WRITERS := cranelift_assembler_x64 cranelift_codegen target_lexicon
$(WRITERS:%=$O/%/program): $O/%/program: rustc/%.plan $(SYSTEM) $O/r3/program
	$(call translate,$*,$(QEMU) $O/r3/program,$<)
FOR_X86_64 := TARGET=x86_64-unknown-linux-gnu
$O/out/written: $(WRITERS:%=$O/%/program)
	mkdir -p $(addprefix $(@D)/,$(WRITERS) serde serde_core ref_cast thiserror thiserror_18 rustversion libsqlite3_sys cargo)
	cd $(@D)/cranelift_assembler_x64 && OUT_DIR=. $A/cranelift_assembler_x64/program > $A/out/log
	cd $X/vendor/target-lexicon-0.13.5 && \
		env -i RUSTC=/bin/true OUT_DIR=$A/out/target_lexicon $(FOR_X86_64) $A/target_lexicon/program >> $A/out/log
	cd $X/vendor/cranelift-codegen-0.135.0 && \
		env -i PATH=/none OUT_DIR=$A/out/cranelift_codegen $(FOR_X86_64) CARGO_PKG_VERSION=0.135.0 CARGO_MANIFEST_DIR=. \
		$(patsubst %,CARGO_FEATURE_%=1,ALL_NATIVE_ARCH ARM64 RISCV64 S390X X86) $A/cranelift_codegen/program >> $A/out/log
	for one in serde_core/228 serde/228 ref_cast/25 thiserror/17 thiserror_18/18; do \
		printf '#[doc(hidden)]\npub mod __private%s {\n    #[doc(hidden)]\n    pub use crate::private::*;\n}\n' $$(basename $$one) \
			> $(@D)/$$(dirname $$one)/private.rs; done
	echo 'use serde_core::__private228 as serde_core_private;' >> $(@D)/serde/private.rs
	echo 'crate::version::Version { minor: 100, patch: 0, channel: crate::version::Channel::Stable }' > $(@D)/rustversion/version.expr
	cp $X/vendor/libsqlite3-sys-0.38.1/sqlite3/bindgen_bundled_version.rs $(@D)/libsqlite3_sys/bindgen.rs
	: > $(@D)/cargo/man.tgz
	touch $@

# The procedural macros of rustc and its packages as programs, then rustc
$O/first_macros/program: rustc/macros.plan rustc/macros.rs rustc/proc_macro.rs $(SYSTEM) $O/r3/program $O/out/written
	@mkdir -p $(@D)
	{ sed '/^# The program first_macros ends/,$$d' $<; echo 'crate main 2018 rustc/macros.rs'; echo cfg first; \
		echo uses proc_macro displaydoc thiserror_impl proc_macro_hack darling_macro; } > $(@D)/main.plan
	$(call translate,first_macros,$(QEMU) $O/r3/program,$(@D)/main.plan)
$O/macros/program: $O/first_macros/program
	@mkdir -p $(@D)
	{ cat rustc/macros.plan; echo 'crate main 2018 rustc/macros.rs'; echo uses proc_macro \
		$$(sed -n '/^crate/{s/^crate \([a-z_]*\).*/\1/;h}; /^macros$$/{g;p}' rustc/macros.plan); } > $(@D)/main.plan
	$(call translate,macros,$(QEMU) $O/r3/program,$(@D)/main.plan,$O/first_macros/program)
$O/rustc/program: rustc/rustc.plan rustc/main.rs rustc/stop.rs $O/macros/program
	$(call translate,rustc,$(QEMU) $O/r3/program,$<,$O/macros/program)

# Generation 1 is the rustc that R3 made, each other one is made by that before it: a folder with rustc, its tools and the library
LIBRARY := rustc/release.plan rustc/std.plan rustc/library.plan
PROGRAM := rustc/release.plan rustc/macros.plan rustc/rustc.plan
# $(1) = number of the generation, $(2) = folder for the result
FROM_TO = $A/$(1)/bin/rustc $(abspath $X) $A/out $A/$(2) $(JOBS)
define generation =
@mkdir -p $(@D)/bin
cp $< $(@D)/bin/rustc
cp $O/linker/program $(@D)/bin/rld
cp $O/assembler/program $(@D)/bin/ras
$O/builder/program library $(call FROM_TO,$(1),$(1)/lib/rustlib/x86_64-unknown-linux-gnu/lib) $(LIBRARY) -- -O -Zforce-unstable-if-unmarked
touch $@
endef
$O/1/made: $O/rustc/program $(TOOLS:%=$O/%/program) $(LIBRARY)
	$(call generation,1)
$O/2/made: $O/rustc2/program
	$(call generation,2)
$O/rustc2/program: $O/1/made $(PROGRAM)
	$O/builder/program program $(call FROM_TO,1,rustc2) $(PROGRAM) -- -O
$O/rustc3/program: $O/2/made $(PROGRAM)
	$O/builder/program program $(call FROM_TO,2,rustc3) $(PROGRAM) -- -O

# cargo with the library network, which stands for curl
$O/2/bin/cargo: $O/2/made rustc/cargo.plan $(wildcard network/*.rs) build/p256-0.13.2/src/lib.rs
	$O/builder/program program $(call FROM_TO,2,cargo) rustc/release.plan rustc/cargo.plan -- -O
	cp $O/cargo/program $@

# Every kind of instruction. The expected bytes agree with those of the GNU assembler, apart from its short jumps
$O/2/tests/as.passed: $O/assembler/program $(wildcard tests/assembler/*)
	@mkdir -p $(@D)
	$< -o $(@D)/all.o < tests/assembler/all.s
	od -An -v -tx1 $(@D)/all.o | cmp - tests/assembler/all.expected
	@touch $@

# The same test programs by the second rustc, its library and the linker
$O/2/tests/%.passed: tests/r3/%.rs tests/r3/%.expected $O/2/made
	@mkdir -p $(@D)
	$O/2/bin/rustc $< --edition 2024 -O -A warnings -o $(@D)/$*
	ulimit -c 0; timeout 20 $(@D)/$* > $@.output 2> $@.error < /dev/null; test $$? = $(if $(filter stopped_%,$*),134,0)
	cmp $@.output tests/r3/$*.expected
	@touch $@
RUSTC_TESTS := $(patsubst tests/r3/%.rs,$O/2/tests/%.passed,$(wildcard tests/r3/*.rs))
# rustc loads a procedural macro as a library
$O/2/tests/macro.passed: $(wildcard tests/macro/*) $O/2/made
	@mkdir -p $(@D)
	$O/2/bin/rustc tests/macro/counted.rs --edition 2018 --crate-type proc-macro -o $(@D)/libcounted.so
	$O/2/bin/rustc tests/macro/main.rs --edition 2018 -A warnings --extern counted=$(@D)/libcounted.so -o $(@D)/macro
	$(@D)/macro | cmp - tests/macro/main.expected
	@touch $@
rustc: $(RUSTC_TESTS) $O/2/tests/macro.passed $O/2/tests/as.passed
	@echo "rustc $(VERSION) translates itself, its library and $(words $(RUSTC_TESTS)) test programs correctly"
# A package with a program, a library, a feature and a program of its own for the build
$O/2/tests/cargo.passed: $O/2/bin/cargo $(shell find tests/cargo -type f)
	@mkdir -p $(@D)/home
	env CARGO_HOME=$A/2/tests/home RUSTC=$A/2/bin/rustc $< run -q --release --offline --manifest-path tests/cargo/Cargo.toml \
		--target-dir $(@D)/cargo | cmp - tests/cargo/expected
	@touch $@
cargo: $O/2/tests/cargo.passed

# The proof: the second and the third rustc have the same bytes, although R3 made the code of the first and Cranelift that of the second
same: $O/rustc3/program $O/2/bin/cargo
	cmp $O/rustc2/program $O/rustc3/program
	cd $O && sha256sum -c $(CURDIR)/rustc/hashes
	@echo "rustc $(VERSION) translates itself to the same bytes, and everything has the published hashes"
RESULTS = $(patsubst %,%/program,r3 linker assembler builder rustc rustc2) 2/bin/cargo $(patsubst $O/%,%,$(sort $(wildcard $O/2/lib/rustlib/*/lib/*)))
hashes: $O/rustc3/program $O/2/bin/cargo
	cd $O && sha256sum $(RESULTS) > $(CURDIR)/rustc/hashes
