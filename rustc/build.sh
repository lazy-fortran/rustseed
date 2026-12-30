# R3 is built by R2. It writes assembly and translates itself. On x86-64 it then translates rustc 1.100, which builds everything that follows.
# Read by bootstrap.sh
version=1.100.0
source=build/rustc-$version-src
made=made
[ "$arch" = x86_64 ] || made=made-$arch
o=build/$made
all=$here/$o
# Programs of R3 start without the starter
emulator=
[ "$(uname -m | sed s/arm64/aarch64/)" = "$arch" ] || emulator=qemu-$arch
mkdir -p $o

download $source.tar.xz https://static.rust-lang.org/dist/rustc-$version-src.tar.xz 90dab90b8084eb57c35ae2b1d0b70c8e5138ace6023b22c60a5a400f586f63b2
unpacked() { rm -rf $source; tar -xJf "$2" -C build; touch "$1"; }
build ../rustc-source unpacked $source.tar.xz

system="rustc/computer.plan rustc/release.plan rustc/std.plan r3/$arch.a2 r3/common.a2 $(ls system/*.rs) build/rustc-source.state"
release_variables=$(sed -n 's/^env \(.*\) \(.*\)/\1=\2/p' rustc/release.plan)

# A program by R3, in a folder of its own. ANSWERS is the program that answers for its procedural macros and also wants to know the release.
# The plan is the first file that R3 reads, that of the library and then that of the program. Behind it follow the source of this repository,
# that of rustc and the files that programs wrote before. R3 stops with a list of the uses of procedural macros whose result it does not know yet
translate() {                                        # RESULT PLAN COMPILER ANSWERS
  place=${1%/*}
  { echo answers answers; sed "s/x86_64/$arch/g" rustc/computer.plan rustc/release.plan rustc/std.plan; cat "$2"; } > $place/plan
  : > $place/answers
  (cd $source && find $(sed -nE 's,^crate [^ ]+ [^ ]+ ((library|compiler|vendor)/.*),\1,p' "$here/$place/plan" | sed -E 's,/[^/]*[.]rs$,,') \
    library/stdarch/crates/core_arch library/portable-simd library/backtrace library/compiler-builtins vendor/*/data vendor/*/README.md \
    compiler/*/README.md -type f | grep -v '/tests/.*/\|[.]c$\|[.]h$' | LC_ALL=C sort -u > "$here/$place/files")
  while :; do
    tar --hard-dereference --format=gnu -P -cf $place/in.tar --transform "s|^$o/out|/out|" -C "$here/$place" plan answers \
      -C "$here" r3/*.rs rustc/*.rs system/*.rs linker/*.rs assembler/*.rs builder/*.rs tests/r3/*.rs \
      $(ls -d $o/out 2> /dev/null) -C "$here/$source" -T "$here/$place/files"
    $3 < $place/in.tar > $place/out.a2 2> $place/log || { tail -n 3 $place/log; exit 1; }
    head -n 1 $place/out.a2 | grep -qx wanted || break
    tail -n +2 $place/out.a2 | env $release_variables $emulator $4 >> $place/answers || exit 1
  done
  cat r3/$arch.a2 r3/common.a2 $place/out.a2 | $run "$seed/a2" > "$1"
  chmod +x "$1"
}
# The plan of a program that uses nothing but the library: its edition and file
simple() { echo "crate main $2" > "${1%/*}/main.plan"; }

# R3 from R3 by R2, then the same from itself
r3_program() { simple "$1" '2018 r3/main.rs'; translate "$1" "${1%/*}/main.plan" "$run $b/r3-by-r2"; }
r3_again() { $emulator $o/r3/program < $o/r3/in.tar | cmp - $o/r3/out.a2; touch "$1"; }
make_r3() {
  build ../$made/r3/program r3_program $b/r3-by-r2 r3/*.rs $system
  build ../$made/r3/same r3_again $o/r3/program
}
test_program() { simple "$1" "2024 $2"; by_r3 "$1" "${1%/*}/main.plan"; }
make_test_programs() {
  make_r3
  for one in tests/r3/*.rs; do start build ../$made/tests/$(basename "$one" .rs)/program test_program "$one" $o/r3/program $system; done
  all_done
}
by_r3() { translate "$1" "$2" "$emulator $o/r3/program" "${3:-}"; }

# The tools of rustc that others have in C or C++, and the builder
tool() { simple "$1" "2021 $(basename "${1%/*}")/main.rs"; by_r3 "$1" "${1%/*}/main.plan"; }
# Programs in the packages of rustc that write a part of the source
writer() { by_r3 "$1" "$2"; }

# The names of the modules in private.rs contain the version of the package
written() {
  out=$o/out
  for one in cranelift_assembler_x64 cranelift_codegen target_lexicon serde serde_core ref_cast thiserror thiserror_18 rustversion libsqlite3_sys cargo; do
    mkdir -p $out/$one
  done
  (cd $out/cranelift_assembler_x64 && OUT_DIR=. "$all/cranelift_assembler_x64/program" > "$all/out/log")
  (cd $source/vendor/target-lexicon-0.13.5 &&
    env -i RUSTC=/bin/true OUT_DIR="$all/out/target_lexicon" TARGET=x86_64-unknown-linux-gnu "$all/target_lexicon/program" >> "$all/out/log")
  (cd $source/vendor/cranelift-codegen-0.135.0 &&
    env -i PATH=/none OUT_DIR="$all/out/cranelift_codegen" TARGET=x86_64-unknown-linux-gnu CARGO_PKG_VERSION=0.135.0 CARGO_MANIFEST_DIR=. \
      CARGO_FEATURE_ALL_NATIVE_ARCH=1 CARGO_FEATURE_ARM64=1 CARGO_FEATURE_RISCV64=1 CARGO_FEATURE_S390X=1 CARGO_FEATURE_X86=1 \
      "$all/cranelift_codegen/program" >> "$all/out/log")
  for one in serde_core/228 serde/228 ref_cast/25 thiserror/17 thiserror_18/18; do
    printf '#[doc(hidden)]\npub mod __private%s {\n    #[doc(hidden)]\n    pub use crate::private::*;\n}\n' "${one#*/}" > $out/${one%/*}/private.rs
  done
  echo 'use serde_core::__private228 as serde_core_private;' >> $out/serde/private.rs
  echo 'crate::version::Version { minor: 100, patch: 0, channel: crate::version::Channel::Stable }' > $out/rustversion/version.expr
  cp $source/vendor/libsqlite3-sys-0.38.1/sqlite3/bindgen_bundled_version.rs $out/libsqlite3_sys/bindgen.rs
  : > $out/cargo/man.tgz
  touch "$1"
}

# The procedural macros of rustc and its packages as programs, then rustc
first_macros() {
  { sed '/^# The program first_macros ends/,$d' rustc/macros.plan; echo 'crate main 2018 rustc/macros.rs'; echo cfg first
    echo uses proc_macro displaydoc thiserror_impl proc_macro_hack darling_macro; } > "${1%/*}/main.plan"
  by_r3 "$1" "${1%/*}/main.plan"
}
macros() {
  { cat rustc/macros.plan; echo 'crate main 2018 rustc/macros.rs'; echo uses proc_macro \
    $(sed -n '/^crate/{s/^crate \([a-z_]*\).*/\1/;h;}; /^macros$/{g;p;}' rustc/macros.plan); } > "${1%/*}/main.plan"
  by_r3 "$1" "${1%/*}/main.plan" $o/first_macros/program
}
first_rustc() { by_r3 "$1" "$2" $o/macros/program; }

# Generation 1 is the rustc that R3 made, each other one is made by that before it: a folder with rustc, its tools and the library
library_plans="rustc/release.plan rustc/std.plan rustc/library.plan"
program_plans="rustc/release.plan rustc/macros.plan rustc/rustc.plan"
builder() {                                          # KIND GENERATION FOLDER PLANS -- OPTIONS
  kind=$1 number=$2 folder=$3
  shift 3
  $o/builder/program $kind "$all/$number/bin/rustc" "$here/$source" "$all/out" "$all/$folder" "$jobs_limit" "$@"
}
generation() {                                       # RESULT RUSTC
  number=$(basename "${1%/*}")
  mkdir -p $o/$number/bin
  cp "$2" $o/$number/bin/rustc
  cp $o/linker/program $o/$number/bin/rld
  cp $o/assembler/program $o/$number/bin/ras
  builder library $number $number/lib/rustlib/x86_64-unknown-linux-gnu/lib $library_plans -- -O -Zforce-unstable-if-unmarked
  touch "$1"
}
# The builder writes the program itself
next_rustc() {                                       # RESULT GENERATION
  builder program "$(basename "${2%/*}")" "$(basename "${1%/*}")" $program_plans -- -O
  mv "${1%.new}" "$1"
}
cargo_program() { builder program 2 cargo rustc/release.plan rustc/cargo.plan -- -O; mv "${1%.new}" "$1"; }

make_rustc() {
  [ "$arch $(uname -sm)" = "x86_64 Linux x86_64" ] || { echo "rustc is for Linux on x86-64" >&2; exit 1; }
  make_r3
  for one in linker assembler builder; do
    start build ../made/$one/program tool $one/*.rs linker/*.rs assembler/*.rs $o/r3/program $system
  done
  for one in cranelift_assembler_x64 cranelift_codegen target_lexicon; do
    start build ../made/$one/program writer rustc/$one.plan $o/r3/program $system
  done
  all_done
  build ../made/out/written written $o/cranelift_assembler_x64/program $o/cranelift_codegen/program $o/target_lexicon/program
  behind="$o/r3/program $system"
  build ../made/first_macros/program first_macros rustc/macros.plan rustc/macros.rs rustc/proc_macro.rs $o/out/written.state
  build ../made/macros/program macros $o/first_macros/program
  build ../made/rustc/program first_rustc rustc/rustc.plan rustc/main.rs rustc/stop.rs $o/macros/program
  behind=
  build ../made/1/made generation $o/rustc/program $o/linker/program $o/assembler/program $o/builder/program $library_plans
  build ../made/rustc2/program next_rustc $o/1/made.state $program_plans rustc/*.rs
  build ../made/2/made generation $o/rustc2/program $o/linker/program $o/assembler/program $o/builder/program $library_plans
}
# The library network needs the packages that rustc brings along, and p256
p256=c9863ad85fa8f4460f9c48cb909d38a0d689dba1f6f6988a5e3e0d31071bcd4b
get_p256() { download build/network/p256.crate https://static.crates.io/crates/p256/p256-0.13.2.crate $p256; }
# For its test, as the usual cargo wants them
make_packages() { get_p256; build ../network/config.toml packages $source.tar.xz build/network/p256.crate; }
packages() {
  rm -rf build/network/packages
  mkdir -p build/network/packages
  tar -xJf "$2" -C build/network/packages --strip-components=2 --wildcards "rustc-$version-src/vendor/*"
  tar -xzf "$3" -C build/network/packages
  echo "{\"files\":{},\"package\":\"$p256\"}" > build/network/packages/p256-0.13.2/.cargo-checksum.json
  printf '[source.crates-io]\nreplace-with = "here"\n[source.here]\ndirectory = "%s"\n' "$here/build/network/packages" > "$1"
}
make_cargo() {
  make_rustc
  get_p256
  [ -d build/p256-0.13.2 ] || tar -xzf build/network/p256.crate -C build
  build ../made/cargo/program cargo_program $o/2/made.state rustc/release.plan rustc/cargo.plan rustc/*.rs network/*.rs
  cp $o/cargo/program $o/2/bin/cargo
}
# The proof: the second and the third rustc have the same bytes, although R3 made the code of the first and Cranelift that of the second
make_third() { make_cargo; build ../made/rustc3/program next_rustc $o/2/made.state $program_plans rustc/*.rs; }
make_same() {
  make_third
  cmp $o/rustc2/program $o/rustc3/program
  (cd $o && sha256sum -c "$here/rustc/hashes")
  echo "rustc $version translates itself to the same bytes, and everything has the published hashes"
}
make_hashes() {
  make_third
  (cd $o && sha256sum $(for one in r3 linker assembler builder rustc rustc2; do echo $one/program; done) 2/bin/cargo \
    $(ls 2/lib/rustlib/*/lib/* | LC_ALL=C sort) > "$here/rustc/hashes")
}
