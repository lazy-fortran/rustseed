# rustseed

A Rust compiler that builds itself from a few bytes, on the way to rustc.

| Step | Written in | Translates | State |
|---|---|---|---|
| [fortseed](https://github.com/lazy-fortran/fortseed): seed, A1, A2, F0 | bytes, assembly | the Fortran of F0 | runs on three processors |
| R1, [r1.f90](r1.f90) | Fortran of F0, 5,100 tokens and the common 2,700 | the Rust of `r2.rs` | runs, builds R2 |
| R2, [r2.rs](r2.rs) | Rust, 14,800 tokens | a subset of Rust, itself | runs, translates itself |
| R3 … | Rust | what rustc needs | open |
| rustc, downloaded | Rust | Rust | |

rustc is written in Rust, but its usual back end LLVM is C++. The back end [Cranelift](https://github.com/rust-lang/rustc_codegen_cranelift) is written in Rust,
so this path needs no C++. [mrustc](https://github.com/thepowersgang/mrustc), a Rust compiler in 1.14 million tokens of C++, builds rustc 1.90. Built by the GCC of
[cseed](https://github.com/lazy-fortran/cseed), it can later confirm the result in a second way.

## R1

It knows only what `r2.rs` uses: `usize`, `i64`, `u8` and `bool`, constants, functions, `let`, `if`, `while`, `for` over a range, `match` with numbers. There is one struct and one variable of it, so
its fields are the global variables of the program and references to it need no address. Every index, division and shift is checked while the program runs, and the arguments of a call are compared
with the function. That `usize`, `i64` and `u8` agree and that references are used by the rules is left to rustc, which translates the same `r2.rs` in every test.

## R2

It knows `usize`, `i64`, `bool`, `i32` and `u8` as elements, arrays, `struct`, functions, constants, `if`, `while`, `loop`, `for` over a range and `match` with numbers. References and slices exist only as arguments, so none
can outlive its value. Every index and division is checked. It accepts the use of a variable without a value, which rustc rejects.

## Run it

```sh
make -j4 test                 # for this computer: x86-64, ARM64 (aarch64) or RISC-V (riscv64)
make -j4 test ARCH=riscv64    # for another processor, with qemu-user
```

The Makefile downloads [fortseed](https://github.com/lazy-fortran/fortseed) at a fixed commit. It builds R1, R2 and R2 with itself. The test also builds R2 with rustc. That one has to write the same
bytes, so a hidden error in one of the two ways would show. `tests/` holds programs, in `tests/r1/` those for R1, whose output comes from rustc (`NAME.expected`), and programs that must be rejected or stopped.

## Plan

1. Done: R1.
2. Choose the version of rustc: the oldest one that Cranelift can serve. Count in its source and in the library `core` which parts of Rust they use, and how often.
3. The next files in the order of that count, expected: several structs and references as values, enums and `match` on them, `impl`, generics, traits, `Box` and `Vec`, closures, `macro_rules`, modules and
   crates. Each file is written in the Rust that the files before it translate.
4. `core` and `alloc`, then `std`, then the crates of rustc. Borrowing is not checked on the way, since rustc checks the same sources.
5. rustc translates itself, and the result is compared with the released one and with the way through mrustc.

Open: procedural macros, which rustc loads as programs while it translates, and the crates outside of rustc.

Rules that all languages share: [fortseed](https://github.com/lazy-fortran/fortseed#rules-for-all-of-them). MIT licence.

Rust is a trademark of the Rust Foundation. This project is independent of the owner and not endorsed by it.
