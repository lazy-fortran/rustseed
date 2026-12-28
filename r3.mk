# R3 is built by R2. It writes assembly and translates itself, on x86-64 then also rustc 1.54, its cargo and the linker
VERSION := 1.54.0
R3 := r3/main.rs $(sort $(filter-out r3/main.rs r3/host.rs,$(wildcard r3/*.rs)))
X := build/rustc-$(VERSION)-src
O := build/made$(if $(filter x86_64,$(ARCH)),,-$(ARCH))
A := $(abspath $O)
# Programs of R3 start without the starter
QEMU := $(if $(filter $(ARCH),$(HOST)),,qemu-$(ARCH))

.PHONY: r3 rustc
r3: $(B)/same-r3 $O/r3/same

$(B)/r3-by-r2: $(R3) $(B)/r2
	cat $(R3) | $(RUN) $(B)/r2 > $@.a2
	cat $@.a2 $(FORTSEED)/runtime.a2 | $(RUN) $(S)/a2 > $@.new && mv $@.new $@
$(B)/same-r3: $(R3) $(B)/r3-by-r2 build/host
	cat $(R3) | build/host | cmp - $(B)/r3-by-r2.a2
	@touch $@

# The assembler of fortseed with room for 32 million names and 2 GB of text
$O/a2: $(S)/f0
	@mkdir -p $(@D)
	sed 's/5001000/c0001000/; s/1001000/40001000/; s/ 7ffff$$/ 1ffffff/; s/ 80000 error/ 2000000 error/' $(FORTSEED)/a2.a2 \
		| cat - $(FORTSEED)/$(ARCH)/table.a2 | $(RUN) $(S)/a2 > $@.new
	mv $@.new $@

build/rustc-%-src.tar.xz:
	@mkdir -p $(@D)
	curl -fsSL -o $@.new https://static.rust-lang.org/dist/$(@F)
	grep ' $(@F)$$' rustc/sources.sha256 | sed 's|  .*|  $@.new|' | sha256sum -c -
	mv $@.new $@
$X/version: build/rustc-$(VERSION)-src.tar.xz
	tar -xJf $< -C build
	touch $@

# $(1) = name of a program, which is made in $O/$(1), $(2) = R3, $(3) = its plan. The plan is the first file that R3 reads. Behind it
# follow the files in the folders of its crates, from this repository, from the released source and from programs that ran before.
# R3 stops with a list of the uses of procedural macros whose result it does not know. The program macros answers them
define translate =
@mkdir -p $O/$(1)
{ echo answers answers; sed 's/x86_64/$(ARCH)/' rustc/std.plan; cat $(or $(3),rustc/$(1).plan); } > $O/$(1)/plan
: > $O/$(1)/answers
cd $X && find $$(sed -nE 's|^crate [^ ]+ [^ ]+ [^ ]+ (.*)/[^/]*$$|\1|p' $A/$(1)/plan | grep -vx 'r3\|network\|rustc\|system\|linker\|tests/r3') \
	library/stdarch/crates/core_arch/src library/backtrace/src vendor/*/README.md compiler/*/README.md -type f \
	| LC_ALL=C sort -u > $A/$(1)/files
while :; do \
	tar --format=gnu -P -cf $O/$(1)/in.tar --transform 's|^$O/out|/out|' -C $A/$(1) plan answers \
		-C $(CURDIR) $(wildcard r3/*.rs rustc/*.rs network/absent.rs network/none.rs system/*.rs linker/*.rs tests/r3/*.rs) \
		$$(ls -d $O/out 2> /dev/null) -C $(abspath $X) -T $A/$(1)/files; \
	$(2) < $O/$(1)/in.tar > $O/$(1)/out.a2 2> $O/$(1)/log || { tail -n 3 $O/$(1)/log; exit 1; }; \
	head -n 1 $O/$(1)/out.a2 | grep -qx wanted || break; \
	tail -n +2 $O/$(1)/out.a2 | $(QEMU) $O/macros/program >> $O/$(1)/answers || exit 1; \
done
cat r3/$(ARCH).a2 r3/common.a2 $O/$(1)/out.a2 | $(RUN) $O/a2 > $O/$(1)/program.new
chmod +x $O/$(1)/program.new
mv $O/$(1)/program.new $O/$(1)/program
endef
SYSTEM := rustc/std.plan r3/$(ARCH).a2 r3/common.a2 $(wildcard system/*.rs) $X/version $O/a2

# R3 from R3 by R2, then the same from itself
$O/r3/program: $(R3) r3/host.rs rustc/r3.plan $(SYSTEM) $(B)/r3-by-r2
	$(call translate,r3,$(RUN) $(B)/r3-by-r2)
$O/r3/same: $O/r3/program
	$(QEMU) $< < $O/r3/in.tar | cmp - $O/r3/out.a2
	@touch $@

# Test programs. The names of those that end with a panic begin with stopped_. NAME.expected comes from rustc
$O/tests/%.plan: rustc/r3.plan
	@mkdir -p $(@D)
	sed 's|r3/main.rs|tests/r3/$*.rs|' $< > $@
$O/tests/%/program: tests/r3/%.rs $O/tests/%.plan $(SYSTEM) $O/r3/program
	$(call translate,tests/$*,$(QEMU) $O/r3/program,$O/tests/$*.plan)
$O/tests/%.passed: $O/tests/%/program tests/r3/%.expected
	ulimit -c 0; timeout 100 $(QEMU) $< > $@.output 2> $@.error < /dev/null; test $$? = $(if $(filter stopped_%,$*),134,0)
	cmp $@.output tests/r3/$*.expected
	@touch $@
R3_TESTS := $(patsubst tests/r3/%.rs,$O/tests/%.passed,$(wildcard tests/r3/*.rs))
r3: $(R3_TESTS)
	@echo "R3 translates itself to the same bytes and $(words $(R3_TESTS)) test programs correctly"

GENERATORS := snap typenum target_lexicon cranelift_codegen
$(patsubst %,$O/%/program,macros $(GENERATORS) linker rustc cargo): $O/%/program: rustc/%.plan $(SYSTEM) $(wildcard rustc/*.rs linker/*.rs) network/absent.rs network/none.rs $O/r3/program
	$(call translate,$*,$(QEMU) $O/r3/program)

# These programs from the packages of rustc write a part of their source
$(GENERATORS:%=$O/%/written): $O/%/written: $O/%/program
	mkdir -p $O/out/$*
	cd $O/out/$* && CARGO_PKG_VERSION=0.74.0 CARGO_MANIFEST_DIR=. TARGET=x86_64-unknown-linux-gnu OUT_DIR=. ../../$*/program > ../../$*/output
	touch $@
# The manual of cargo is left out
$O/out/cargo/man.tgz:
	mkdir -p $(@D)
	: > $@
$O/rustc/program $O/cargo/program: $O/macros/program $(GENERATORS:%=$O/%/written) $O/out/cargo/man.tgz

# Both programs with the library, which this rustc translates, in the folders that rustc expects
M := $O/$(VERSION)
L := $M/lib/rustlib/x86_64-unknown-linux-gnu/lib
# The settings of a crate in the plan as one command. What stands behind extern is usually found in the folder of the library
COMMAND := /^crate system /,/^crate/{/^crate system /d; /^crate/!d}; /^extern (core|compiler_builtins|std) /d; /^crate std /,/^crate/!{/^extern alloc /d}; /^env/d; \
	s|^crate (.*) (.*) (.*) (.*)|\n$M/bin/rustc $X/\4 --crate-name \2 --edition \3 -Cmetadata=\1 --emit=link=$L/lib\1.rlib $$OPTIONS|; \
	s|^cfg (.*)=(.*)|--cfg \1=\\"\2\\"|; s|^cfg (.*)|--cfg \1|; s|^extern (.*) (.*)|--extern \1=$L/lib\2.rlib|
$M/made: $O/rustc/program $O/cargo/program $O/linker/program rustc/std.plan
	mkdir -p $M/bin $L
	for name in rustc cargo; do rm -f $M/bin/$$name && cp $O/$$name/program $M/bin/$$name || exit 1; done
	rm -f $M/bin/rld && cp $O/linker/program $M/bin/rld
	{ sed '1,/^env RUSTC_INSTALL/d' rustc/std.plan; sed 4q rustc/cargo.plan; } | sed -E '$(COMMAND)' | sed ':a; N; $$!ba; s/\n\([^\n]\)/ \1/g' > $M/commands
	RUSTC_BOOTSTRAP=1 STD_ENV_ARCH=x86_64 OPTIONS="-Copt-level=3 --cap-lints allow --crate-type rlib -Zforce-unstable-if-unmarked" sh -ex $M/commands
	cp $L/libcore.rlib $M/bin/libsystem_core.rlib
	$M/bin/rustc system/lib.rs --crate-name system --edition 2018 -O --crate-type rlib -o $M/bin/libsystem.rlib
	$M/bin/rustc network/none.rs --crate-name no_network --edition 2018 -O --crate-type rlib -o $M/bin/libno_network.a
	$M/bin/rustc assembler/main.rs --crate-name assembler --edition 2018 -O -o $M/bin/ras
	touch $@

# Every kind of instruction. The expected bytes agree with those of the GNU assembler, apart from its short jumps
$M/tests/as.passed: $M/made $(wildcard tests/assembler/*)
	@mkdir -p $(@D)
	$M/bin/ras -o $(@D)/all.o < tests/assembler/all.s
	od -An -v -tx1 $(@D)/all.o | cmp - tests/assembler/all.expected
	@touch $@

# The same test programs by this rustc, its library and the linker
$M/tests/%.passed: $M/made tests/r3/%.rs tests/r3/%.expected
	@mkdir -p $(@D)
	$M/bin/rustc tests/r3/$*.rs --edition 2018 -O -A warnings -o $(@D)/$*
	ulimit -c 0; timeout 20 $(@D)/$* > $@.output 2> $@.error < /dev/null; test $$? = $(if $(filter stopped_%,$*),134,0)
	cmp $@.output tests/r3/$*.expected
	@touch $@
RUSTC_TESTS := $(patsubst tests/r3/%.rs,$M/tests/%.passed,$(wildcard tests/r3/*.rs))
# rustc loads a procedural macro as a library
$M/tests/macro.passed: $M/made $(wildcard tests/macro/*)
	@mkdir -p $(@D)
	$M/bin/rustc tests/macro/counted.rs --edition 2018 --crate-type proc-macro -o $(@D)/libcounted.so
	$M/bin/rustc tests/macro/main.rs --edition 2018 -A warnings --extern counted=$(@D)/libcounted.so -o $(@D)/macro
	$(@D)/macro | cmp - tests/macro/main.expected
	@touch $@
rustc: $(RUSTC_TESTS) $M/tests/macro.passed $M/tests/as.passed
	@echo "rustc $(VERSION) translates its library and $(words $(RUSTC_TESTS)) test programs correctly"
