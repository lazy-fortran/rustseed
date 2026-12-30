#!/bin/sh
# R1 and R2 from the seed, into build/ARCH, without another compiler. It needs a shell with the usual tools, and git unless fortseed is here.
#   sh bootstrap.sh            for this processor
#   sh bootstrap.sh riscv64    or aarch64, x86_64: for another one, with qemu-user
#   sh bootstrap.sh r3         R3 from R2 and then from itself, on x86-64 and ARM64
#   sh bootstrap.sh rustc      rustc 1.100 with its library, on Linux with x86-64, build/made/2. JOBS=4 limits the translations at the same time
#   sh bootstrap.sh cargo      cargo, build/made/2/bin
#   sh bootstrap.sh same       the proof: rustc once more, and everything compared with rustc/hashes
#   sh bootstrap.sh hashes     writes rustc/hashes
#   sh bootstrap.sh test-programs, packages    what the tests of R3 and of the library network need
#   sh bootstrap.sh r3-by-r2   only R3 as R2 translates it
#   sh bootstrap.sh archive    the archive of a release, build/rustseed-VERSION.tar.gz
set -eu
cd "$(dirname "$0")"
# fortseed stands in a folder here, as in the archive of a release, where FORTSEED says, or is fetched at the commit in fpm.toml
fortseed=${FORTSEED:-fortseed}
if [ ! -d "$fortseed" ]; then
  fortseed=build/dependencies/fortseed
  revision=$(sed -n 's/^fortseed = .*rev = "\([0-9a-f]*\)".*/\1/p' fpm.toml)
  if [ "$(git -C $fortseed rev-parse HEAD 2> /dev/null)" != "$revision" ]; then
    git init -q $fortseed
    git -C $fortseed fetch -q --depth 1 https://github.com/lazy-fortran/fortseed "$revision"
    git -C $fortseed -c advice.detachedHead=false checkout -qf FETCH_HEAD
  fi
fi
. "$fortseed/language.sh"
scripts="bootstrap.sh rustc/build.sh"
[ $# -gt 0 ] || set -- r2
here=$PWD

# One file with all sources of this repository and of fortseed, texts only
archive() {
  version=$(sed -n 's/^version = "\(.*\)"/\1/p' fpm.toml)
  tar --format=ustar --mode='u=rwX,go=rX' --exclude=.git --exclude=.github --exclude=.gitignore --exclude="$fortseed/build" --sort=name \
    --owner=0 --group=0 --numeric-owner --mtime='2026-12-28 00:00Z' --transform="s,^$fortseed,fortseed,;s,^,rustseed-$version/," \
    -cf - $(git ls-files) "$fortseed" | gzip -n9 > "build/rustseed-$version.tar.gz"
  (cd build && sha256sum "rustseed-$version.tar.gz" | tee "rustseed-$version.tar.gz.sha256")
}

build_stage r1 r2 r2.rs
for target in "$@"; do
  case $target in
    r2) ;;
    archive) archive ;;
    r3-by-r2) build r3-by-r2 by $b/r2 r3/main.rs $(ls r3/*.rs | grep -v 'r3/main.rs\|r3/host.rs' | LC_ALL=C sort) ;;
    r3 | test-programs | rustc | cargo | same | hashes | packages)
      build r3-by-r2 by $b/r2 r3/main.rs $(ls r3/*.rs | grep -v 'r3/main.rs\|r3/host.rs' | LC_ALL=C sort)
      . rustc/build.sh
      "make_$(echo "$target" | tr - _)" ;;
    *) echo "unknown: $target, see the first lines of bootstrap.sh" >&2; exit 1 ;;
  esac
done
