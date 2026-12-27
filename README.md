# rustseed

A Rust compiler that builds itself from a few bytes, on the way to rustc.

| Step | Written in | Translates | State |
|---|---|---|---|
| [fortseed](https://github.com/lazy-fortran/fortseed): seed, A1, A2, F0 | bytes, assembly | the Fortran of F0 | runs on three processors |
| R1 | Fortran of F0 | the Rust of `r2.rs` | after C1 and G1 |
| R2, [r2.rs](r2.rs) | Rust, 14,700 tokens | a subset of Rust, itself | runs, translates itself |
| R3 … | Rust | what rustc needs | open |
| rustc, downloaded | Rust | Rust | |

This is the longest path of all. Today [mrustc](https://github.com/thepowersgang/mrustc) builds rustc 1.90 with 1.14 million tokens of C++. It does not check borrowing. rustc also needs LLVM, which is C++. The back end
[Cranelift](https://github.com/rust-lang/rustc_codegen_cranelift) is written in Rust and may replace it, so that no C++ is needed.

## R2

It knows `usize`, `i64`, `bool`, `i32` and `u8` as elements, arrays, `struct`, functions, constants, `if`, `while`, `loop`, `for` over a range and `match` with numbers. References and slices exist only as arguments, so none
can outlive its value. Every index and division is checked. It accepts the use of a variable without a value, which rustc rejects.

## Run it

```sh
make -j4 test                 # for this computer: x86-64, ARM64 (aarch64) or RISC-V (riscv64)
make -j4 test ARCH=riscv64    # for another processor, with qemu-user
```

The Makefile downloads [fortseed](https://github.com/lazy-fortran/fortseed) at a fixed commit. rustc builds R2 until R1 exists. R2 then translates itself and has to write the same bytes. `tests/`
holds programs whose output comes from the usual compiler (`NAME.expected`), and programs that must be rejected or stopped.

## Plan

1. R1 in the Fortran of F0, for exactly the Rust of `r2.rs`.
2. Shorten `r2.rs`. It has about 55 % more tokens than its counterparts in C and Go.
3. Measure what the oldest version of rustc with Cranelift needs, then decide between rustc and a smaller Rust compiler of our own.
4. The next files: enums and `match` on them, traits, generics, closures, `Box` and `Vec`, macros. Borrowing is checked in the last stage, by rustc itself.

Open: the version of rustc, procedural macros, which rustc loads as programs while it translates, and the crates that rustc uses.

Rules that all languages share: [fortseed](https://github.com/lazy-fortran/fortseed#rules-for-all-of-them). MIT licence.

Rust is a trademark of the Rust Foundation. This project is independent of the owner and not endorsed by it.
