# rustseed

A Rust compiler that builds itself from a few bytes, on the way to rustc.

| Step | Written in | Translates | State |
|---|---|---|---|
| [fortseed](https://github.com/lazy-fortran/fortseed): seed, A1, A2, F0 | bytes, assembly | the Fortran of F0 | runs on three processors |
| R1, [r1.f90](r1.f90) | Fortran of F0, 3,400 tokens and the common 5,200 | the Rust of `r2.rs` | runs, builds R2 |
| R2, [r2.rs](r2.rs) | Rust, 16,600 tokens | a subset of Rust, itself, R3 | runs, translates itself |
| R3, [r3/](r3) | the Rust of R2, 25,800 lines | Rust 1.54, itself | translates itself on x86-64 and ARM64, and on x86-64 rustc 1.54 and cargo |
| rustc 1.54, downloaded | Rust | Rust | translates itself to the same bytes |
| rustc 1.55 … 1.100 | Rust | Rust | each one is built by the one before, at work |

No compiler, assembler, linker or library in C or C++ takes part. What rustc usually takes from them is Rust here too:

| Usually | Here |
|---|---|
| LLVM | [Cranelift](https://github.com/rust-lang/rustc_codegen_cranelift), Rust, part of the source of rustc |
| the C library | [system/](system), 4,300 lines of Rust on the calls of the Linux kernel, with its loader for libraries |
| linker | [linker/](linker), 1,200 lines of Rust |
| assembler | [assembler/](assembler), 900 lines of Rust, for the instructions that packages of rustc contain |
| curl and OpenSSL for `cargo` | [network/](network), 1,600 lines of Rust with the package rustls |
| libgit2, SQLite for `cargo` | left out, [network/absent.rs](network/absent.rs): no packages from repositories of git, no record of the last use of files |
| zlib | the package miniz_oxide, Rust |

What no such language can express, for example the instruction that calls the kernel, is assembly in [r3/x86_64.a2](r3/x86_64.a2), [r3/aarch64.a2](r3/aarch64.a2) and [r3/common.a2](r3/common.a2) or a few bytes in [system/processor.rs](system/processor.rs).

## R1

It knows only what `r2.rs` uses: `usize`, `i64`, `u8` and `bool`, constants, functions, `let`, `if`, `while`, `for` over a range, `match` with numbers. There is one struct and one variable of it, so
its fields are the global variables of the program and references to it need no address. Every index, division and shift is checked while the program runs, and the arguments of a call are compared
with the function. That `usize`, `i64` and `u8` agree and that references are used by the rules is left to rustc, which translates the same `r2.rs` in every test.

## R2

It knows `usize`, `i64`, `bool`, `i32` and `u8` as elements, arrays, `struct`, functions, constants, `if`, `while`, `loop`, `for` over a range and `match` with numbers. References exist only as arguments, so none
can outlive its value. Every index and division is checked. It accepts the use of a variable without a value, which rustc rejects.

R3 also uses global tables, `static NAME: Table<LENGTH>`, with `NAME.at(i)` and `NAME.put(i, value)`. For R2 they are a part of the language, for rustc [r3/host.rs](r3/host.rs) describes them.

## R3

It translates a whole program at once: all crates from `core` on, with type inference, traits, generics, closures, patterns, `macro_rules`, constant functions and layouts by the rules of rustc.
Borrowing is not checked, since rustc checks the same sources later. A panic ends the program without unwinding. All 12.8 million tokens of rustc take 20 seconds.

- Input is a `tar` archive. Its first file, the plan, lists the crates with their settings, as in [rustc/](rustc). Output is assembly for A2 of [fortseed](https://github.com/lazy-fortran/fortseed).
- Functions are put into each other, constants and values are passed on, and variables that are used often are in registers. `extern "C"` has the convention of C.
- Procedural macros are programs that rustc loads while it translates. R3 instead stops with a list of their uses. The program [rustc/macros.rs](rustc/macros.rs), which R3 has translated before, holds the unchanged macros of rustc and its
  packages and writes the results, and R3 starts again with them.
- Four packages write a part of their source when they are built. R3 translates these programs too, and they run before.
- The instructions of a processor for vectors are left out.
- Of the 2,576 programs among the tests of rustc 1.54 that should run, 2,460 do. 100 are refused, mostly for features that are not stable or because they have no `main`. 16 run wrongly, for example those with
  enums numbered by 16 bytes or with destructors in packed structs. The sources of rustc and `cargo` do not depend on these.

[rustc/main.rs](rustc/main.rs) is the main program, with Cranelift built in. [rustc/crypto_hash.rs](rustc/crypto_hash.rs) and [network/none.rs](network/none.rs) stand for packages of `cargo` that need C. All other source of rustc and
`cargo` is unchanged.

## rustc 1.54

`make rustc` translates rustc 1.54, `cargo` and the linker with R3. This rustc then translates its library and `system/`, and the linker makes programs from them.

That rustc has also built rustc 1.54 again, and the result once more. The programs of the second and the third generation are the same bytes, and so are 180 of their 181 packages. In the first of
these builds a part of the metadata of `rustc_typeck` had another order. Nine more runs of these compilers on that package agreed with each other, so the cause is open.

## Network

[network/](network) has the functions of curl that `cargo` calls, for HTTP/1.1 over TLS 1.3. rustls does the protocol and checks the certificates. The mathematics comes from packages in pure Rust:
the cipher ChaCha20-Poly1305, the key exchange X25519, and signatures by RSA and by the curves P-256 and P-384. `cargo` 1.100, linked with it by an existing rustc, fetches packages from crates.io.
The `cargo` 1.54 of `make rustc` still has [network/none.rs](network/none.rs) and builds from downloaded files.

- The test checks signatures made by OpenSSL, and answers of a server on the same computer: chunks, redirects, closed connections, wrong lengths.
- TLS 1.2, AES, HTTP/2, proxies and compressed answers are missing.

## Run it

```sh
make -j4 test                 # for this computer: x86-64, ARM64 (aarch64) or RISC-V (riscv64)
make -j4 test ARCH=riscv64    # for another processor, with qemu-user
make -j8 r3                   # R3 and its tests, on x86-64 or with ARCH=aarch64
make -j8 rustc                # rustc 1.54, cargo and linker below build/made/1.54.0
make -j8 network              # the library for cargo's network and its test, by an existing cargo
```

The Makefile downloads [fortseed](https://github.com/lazy-fortran/fortseed) at a fixed commit. It builds R1, R2 and R2 with itself. The test also builds R2 with rustc. That one has to write the same
bytes, so a hidden error in one of the two ways would show. `tests/` holds programs, in `tests/r1/` those for R1, whose output comes from rustc (`NAME.expected`), and programs that must be rejected or stopped.

Open: R3 on RISC-V, rustc on ARM64 and RISC-V, and the comparison with [mrustc](https://github.com/thepowersgang/mrustc), a Rust compiler in C++ that builds rustc 1.90.

Rules that all languages share: [fortseed](https://github.com/lazy-fortran/fortseed#rules-for-all-of-them). Plan for the first release: [docs/plan.md](docs/plan.md).

Licensed under [MIT](LICENSE-MIT) or [Apache 2.0](LICENSE-APACHE), the licences of Rust, as you like (`MIT OR Apache-2.0`). MIT applies unless you choose the other one.

Rust is a trademark of the Rust Foundation. This project is independent of the owner and not endorsed by it.

## Origin

Everything here was written for this project, by Christopher Albert with the help of AI programs. No code was copied or translated from another compiler. [Origin, prior art and licences](https://github.com/lazy-fortran/fortseed/blob/main/docs/origin.md) names the projects that built compilers from a few bytes before, above all [stage0](https://github.com/oriansj/stage0-posix), [GNU Mes](https://www.gnu.org/software/mes/) and [live-bootstrap](https://github.com/fosslinux/live-bootstrap), and the ideas that come from them. rustc, `cargo`, Cranelift and the packages from crates.io are downloaded and keep their licences, mostly MIT or Apache-2.0, also in the programs built from them. [rustc/proc_macro.rs](rustc/proc_macro.rs) has the public declarations of the library `proc_macro`, © The Rust Project Contributors, with our own code behind them. [mrustc](https://github.com/thepowersgang/mrustc) by John Hodge is another way to rustc, through C++. Cranelift in rustc is the work of [bjorn3](https://github.com/rust-lang/rustc_codegen_cranelift) and others.

## No warranty, no liability

This applies whichever licence you choose, and in addition to its own terms:

- Everything here is provided free of charge and as it is, without warranty of any kind, whether express or implied. That includes fitness for a purpose, freedom from errors, security and the rights of others.
- As far as the law permits, the authors and contributors are not liable for any damage, direct or indirect, that arises from this software, from its use, from programs made with it, or from the fact that it
  cannot be used. That includes lost data, lost profit, interrupted work, damaged devices and gaps in security.
- Nobody is obliged to give support, corrections or updates.
- You use it at your own risk and check yourself whether it suits your purpose. It is not made for uses where an error could endanger people, property or the environment.
