# rustseed

rustc 1.100, the current Rust compiler, and `cargo`, built from a few bytes and in pure Rust. No other Rust compiler and no C are needed.

```sh
sh bootstrap.sh cargo    # rustc and cargo for Linux on x86-64, about half an hour with 16 threads
```

The way starts with a program of 107 bytes that a person can check, the seed. Under Linux a second one of 463 bytes starts it. A1 and A2 are assemblers, each written in the language of the one before.
F0 is a compiler for a small part of Fortran, the first language above assembly and the common start for [compilers of several languages](https://github.com/lazy-fortran/fortseed). R1, R2 and R3 are compilers for growing parts of Rust.

| Step | Written in | Translates | State |
|---|---|---|---|
| [fortseed](https://github.com/lazy-fortran/fortseed): seed, A1, A2, F0 | bytes, assembly | the Fortran of F0 | runs on three processors |
| R1, [r1.f90](r1.f90) | Fortran of F0, 3,400 tokens and the common 5,200 | the Rust of `r2.rs` | runs, builds R2 |
| R2, [r2.rs](r2.rs) | Rust, 16,600 tokens | a subset of Rust, itself, R3 | runs, translates itself |
| R3, [r3/](r3) | the Rust of R2, 28,600 lines | the Rust of rustc 1.100, itself | translates itself on x86-64 and ARM64, and on x86-64 rustc |
| rustc 1.100, downloaded | Rust | Rust | builds its library, `cargo` and itself |

No compiler, assembler, linker or library in C or C++ takes part. The kernel, the shell and tools such as `tar` do, but they translate nothing. Some packages in the archive of rustc hold translated files, no step reads them. What rustc usually takes from C and C++ is Rust here too:

| Usually | Here |
|---|---|
| LLVM | [Cranelift](https://github.com/rust-lang/rustc_codegen_cranelift), Rust, part of the source of rustc |
| the C library | [system/](system), 4,500 lines of Rust on the calls of the Linux kernel, with its loader for libraries |
| linker | [linker/](linker), 1,200 lines of Rust |
| assembler | [assembler/](assembler), 1,000 lines of Rust, for the instructions that packages of rustc contain |
| curl and OpenSSL for `cargo` | [network/](network), 1,700 lines of Rust with the package rustls |
| libgit2, SQLite for `cargo` | left out, [network/absent.rs](network/absent.rs): no packages from repositories of git, no record of the last use of files |
| zlib | the package miniz_oxide, Rust |
| `cargo`, which builds rustc | [builder/](builder), 200 lines of Rust. The `cargo` that it builds can build other programs |

What no such language can express, for example the instruction that calls the kernel, is assembly in [r3/x86_64.a2](r3/x86_64.a2), [r3/aarch64.a2](r3/aarch64.a2) and [r3/common.a2](r3/common.a2) or a few bytes in [system/processor.rs](system/processor.rs).

## Run it

These three steps lead to the compiler, on x86-64. Each one builds what it needs and is missing.

```sh
sh bootstrap.sh rustc    # rustc 1.100 with its library, in build/made/2: 25 minutes with 16 threads
sh bootstrap.sh cargo    # cargo, in build/made/2/bin: 6 minutes
sh bootstrap.sh same     # the proof: rustc once more, and everything compared with rustc/hashes: 10 minutes
```

Linux, a shell with its usual tools, `curl`, `xz` and `git` are needed, 20 GB on the disk and 10 GB of free memory. `JOBS=4 sh bootstrap.sh rustc` starts at most 4 translations at the same time instead of one for each thread. The peak of the memory is R3 and stays. Then

```sh
export PATH=$PWD/build/made/2/bin:$PATH
cargo new --vcs none /tmp/hello
cargo run --manifest-path /tmp/hello/Cargo.toml
```

With `rustup` it can stand beside other versions of Rust, for every project:

```sh
rustup toolchain link seed $PWD/build/made/2
cargo +seed run
```

The tests are for work on this project. They are written in Fortran, run with [fo](https://github.com/lazy-fortran/fo) or fpm, and compare with an existing rustc.

```sh
fo test                       # R1 and R2, on this processor and all others that qemu-user runs here
fo test --all stage_3_slow    # R3, on x86-64 and ARM64
fo test --all rustc_slow      # rustc and cargo from the seed
fo test --all network_slow    # the network of cargo, with cargo and openssl
```

## R1

It knows only what `r2.rs` uses: `usize`, `i64`, `u8` and `bool`, constants, functions, `let`, `if`, `while`, `for` over a range, `match` with numbers. There is one struct and one variable of it, so
its fields are the global variables of the program and references to it need no address. Every index, division and shift is checked while the program runs, and the arguments of a call are compared
with the function. That `usize`, `i64` and `u8` agree and that references are used by the rules is left to rustc, which translates the same `r2.rs` in every test.

## R2

It knows `usize`, `i64`, `bool`, `i32` and `u8` as elements, arrays, `struct`, functions, constants, `if`, `while`, `loop`, `for` over a range and `match` with numbers. References exist only as arguments, so none
can outlive its value. Every index and division is checked. It accepts the use of a variable without a value, which rustc rejects.

R3 also uses global tables, `static NAME: Table<LENGTH>`, with `NAME.at(i)` and `NAME.put(i, value)`. For R2 they are a part of the language, for rustc [r3/host.rs](r3/host.rs) describes them.

## R3

It translates a whole program at once: all crates from `core` on, with type inference, traits, generics, closures, patterns, `macro_rules`, constant functions, `gen` blocks and layouts by the rules of rustc.
Borrowing is not checked, since rustc checks the same sources later. A panic ends the program without unwinding. The 29 million tokens of rustc and its packages take 5 minutes and 9.3 GB of memory.

- Input is a `tar` archive. Its first file, the plan, lists the crates with their settings, as in [rustc/](rustc). Output is assembly for A2 of [fortseed](https://github.com/lazy-fortran/fortseed).
- Functions are put into each other, constants and values are passed on, and variables that are used often are in registers. `extern "C"` has the convention of C.
- Procedural macros are programs that rustc loads while it translates. R3 instead stops with a list of their uses. The program [rustc/macros.rs](rustc/macros.rs), which R3 has translated before, holds the unchanged macros of rustc and its
  packages and writes the results, and R3 starts again with them.
- Four packages write a part of their source when they are built. R3 translates these programs too, and they run before.
- The instructions of a processor for vectors and `async` are left out.

## rustc 1.100

[rustc/](rustc) holds one list of crates for each program, with their settings and files, and [rustc/main.rs](rustc/main.rs), the main program with Cranelift built in. All source of rustc, its library, its packages and `cargo` is
unchanged. A line `# ...` in a list is a remark.

    crate NAME=ID EDITION PLACE     NAME for the program, ID in the lists where two crates have the same name
    uses ID...                      the crates it needs
    with FEATURE...                 and cfg NAME...: its settings
    macro KIND NAME...              its procedural macros

R3 makes the first rustc, the linker, the assembler and the builder. The builder calls rustc for one crate after the other, several at a time. So rustc builds its library, and then itself, `cargo` with the same library, and itself again.

R3 and Cranelift share no code. The first rustc is the work of R3, the second that of Cranelift in the first, the third that of Cranelift in the second. The second and the third are the same bytes.
On 28 December 2026 we also started from the official rustc, which contains LLVM. The rustc that it makes from the same source built the same library and the same rustc, byte for byte. No script here repeats this. So neither R3 nor the official rustc adds anything.

This rustc differs from the official one:

- A panic ends the program, and `catch_unwind` catches nothing. `cargo test` runs every test as a program of its own and works.
- Programs contain `system/` instead of loading the C library. Packages with parts in C need a C compiler and are not tested.
- Cranelift makes slower programs than LLVM and does not know all vector instructions.
- `rustdoc`, `rustfmt` and `clippy` are not built.

## Network

[network/](network) has the functions of curl that `cargo` calls, for HTTP/1.1 over TLS 1.3. rustls does the protocol and checks the certificates. The mathematics comes from packages in pure Rust:
the cipher ChaCha20-Poly1305, the key exchange X25519, and signatures by RSA and by the curves P-256 and P-384. With it `cargo` fetches packages from crates.io.

- The test checks signatures made by OpenSSL, and answers of a server on the same computer: chunks, redirects, closed connections, wrong lengths.
- TLS 1.2, AES, HTTP/2, proxies and compressed answers are missing.
- git is missing, so `cargo new` needs `--vcs none`.

## Tests

`bootstrap.sh` downloads [fortseed](https://github.com/lazy-fortran/fortseed) at the commit in `fpm.toml`. It builds R1, R2 and R2 with itself. The test also builds R2 with rustc. That one has to write the same
bytes, so a hidden error in one of the two ways would show. `tests/` holds programs, in `tests/r1/` those for R1, whose output comes from rustc (`NAME.expected`), and programs that must be rejected or stopped. The 32 programs in `tests/r3/` are translated by R3
and later by the rustc that it leads to.

Open: R3 on RISC-V, rustc on ARM64 and RISC-V.

Rules that all languages share: [fortseed](https://github.com/lazy-fortran/fortseed#rules-for-all-of-them). State and plan: [docs/plan.md](docs/plan.md).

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
