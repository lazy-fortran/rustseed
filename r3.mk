# R3 is built by R2. It writes C, which GCC translates, and then translates itself, rustc 1.54 and its cargo
VERSION := 1.54.0
R3 := r3/main.rs $(sort $(filter-out r3/main.rs r3/host.rs,$(wildcard r3/*.rs)))
X := build/rustc-$(VERSION)-src
O := build/made
A := $(abspath $O)

.PHONY: r3 rustc
r3: $(B)/same-r3 $O/r3/same
rustc: $O/rustc/program $O/cargo/program

$(B)/r3-by-r2: $(R3) $(B)/r2
	cat $(R3) | $(RUN) $(B)/r2 > $@.a2
	cat $@.a2 $(FORTSEED)/runtime.a2 | $(RUN) $(S)/a2 > $@.new && mv $@.new $@
$(B)/same-r3: $(R3) $(B)/r3-by-r2 build/host
	cat $(R3) | build/host | cmp - $(B)/r3-by-r2.a2
	@touch $@

build/rustc-%-src.tar.xz:
	@mkdir -p $(@D)
	curl -fsSL -o $@.new https://static.rust-lang.org/dist/$(@F)
	grep ' $(@F)$$' rustc/sources.sha256 | sed 's|  .*|  $@.new|' | sha256sum -c -
	mv $@.new $@
$X/version: build/rustc-$(VERSION)-src.tar.xz
	tar -xJf $< -C build
	touch $@

# $(1) = name of a program, which is made in $O/$(1), $(2) = R3. The first file that R3 reads is the plan. Behind it follow the files
# in the folders of its crates, from this repository, from the released source and from programs that ran before.
# R3 stops with a list of the uses of procedural macros whose result it does not know. The program macros answers them
define translate =
@mkdir -p $O/$(1)/c
{ echo answers answers; cat rustc/std.plan rustc/$(1).plan; } > $O/$(1)/plan
: > $O/$(1)/answers
cd $X && find $$(sed -nE 's|^crate [^ ]+ [^ ]+ [^ ]+ (.*)/[^/]*$$|\1|p' $A/$(1)/plan | grep -vx 'r3\|rustc') \
	library/stdarch/crates/core_arch/src library/backtrace/src vendor/*/README.md compiler/*/README.md -type f \
	| LC_ALL=C sort -u > $A/$(1)/files
while :; do \
	tar --format=gnu -P -cf $O/$(1)/in.tar --transform 's|^$O/out|/out|' -C $A/$(1) plan answers -C $(CURDIR) $(wildcard r3/*.rs rustc/*.rs) \
		$$(ls -d $O/out 2> /dev/null) -C $(abspath $X) -T $A/$(1)/files; \
	$(2) < $O/$(1)/in.tar > $O/$(1)/out.tar 2> $O/$(1)/log || { tail -n 3 $O/$(1)/log; exit 1; }; \
	tar -tf $O/$(1)/out.tar | grep -qx wanted || break; \
	tar -xOf $O/$(1)/out.tar wanted | $O/macros/program >> $O/$(1)/answers || exit 1; \
done
tar -xmf $O/$(1)/out.tar -C $O/$(1)/c
endef
# $(1) = name, $(2) = settings
define compile =
+$(MAKE) --no-builtin-rules -C $O/$(1)/c -f $(CURDIR)/rustc/c.mk $(2)
mv $O/$(1)/c/program $O/$(1)/program
endef

# R3 from R3 by R2, then the same from itself
$O/r3/program: $(R3) r3/host.rs rustc/r3.plan rustc/std.plan $(B)/r3-by-r2 $X/version
	$(call translate,r3,$(RUN) $(B)/r3-by-r2)
	$(call compile,r3)
$O/r3/same: $O/r3/program
	$< < $O/r3/in.tar | cmp - $O/r3/out.tar
	@touch $@

GENERATORS := snap typenum target_lexicon cranelift_codegen
$(patsubst %,$O/%/out.tar,macros $(GENERATORS) rustc cargo): $O/%/out.tar: rustc/%.plan rustc/std.plan $(wildcard rustc/*.rs) $O/r3/program
	$(call translate,$*,$O/r3/program)
$(patsubst %,$O/%/program,macros $(GENERATORS)): $O/%/program: $O/%/out.tar
	$(call compile,$*)

# These programs from the packages of rustc write a part of their source
$(GENERATORS:%=$O/%/written): $O/%/written: $O/%/program
	mkdir -p $O/out/$*
	cd $O/out/$* && CARGO_PKG_VERSION=0.74.0 CARGO_MANIFEST_DIR=. TARGET=x86_64-unknown-linux-gnu OUT_DIR=. ../../$*/program > ../../$*/output
	touch $@
# The manual of cargo is left out
$O/out/cargo/man.tgz:
	mkdir -p $(@D)
	: > $@
$O/rustc/out.tar $O/cargo/out.tar: $O/macros/program $(GENERATORS:%=$O/%/written) $O/out/cargo/man.tgz

# The change of stacks is written in assembly
$O/psm.o: $X/version
	$(CC) -DCFG_TARGET_OS_linux -DCFG_TARGET_ARCH_x86_64 -DCFG_TARGET_ENV_gnu -xassembler-with-cpp -c $X/vendor/psm/src/arch/x86_64.s -o $@
$O/rustc/program: $O/rustc/out.tar $O/psm.o
	$(call compile,rustc,OBJECTS=$A/psm.o)
$O/cargo/libraries.a: $X/version
	+$(MAKE) --no-builtin-rules -f rustc/libraries.mk X=$X O=$O/cargo
$O/cargo/program: $O/cargo/out.tar $O/cargo/libraries.a
	$(call compile,cargo,OBJECTS=$A/cargo/libraries.a)
