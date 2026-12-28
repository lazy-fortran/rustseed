# Plan for the first release

Goal: from a few bytes to the current Rust compiler, in few steps that everyone can repeat, with nothing written in C or C++ among the compilers, assemblers, linkers and libraries.

    seed → A1 → A2 → F0 → R1 → R2 → R3 → rustc 1.100 → itself

R3 translates rustc 1.54 today. Every rustc is made to be built by the version before it, which would mean 46 more steps of about 45 minutes. R3 therefore learns the Rust of 1.100.

| | Step | Finished when |
|---|---|---|
| 1 | R3 translates `core`, `alloc`, `std`, rustc with Cranelift, and `cargo` of version 1.100 | rustc and `cargo` run and pass the test programs, R2 still translates R3, R3 translates itself on x86-64 and ARM64 |
| 2 | Proof | rustc 1.100 translates itself to the same bytes, and the same source built by an installed rustc leads to these bytes too |
| 3 | `cargo` with [network/](../network) | it fetches packages from crates.io |
| 4 | One list of steps with program, input, output and hash, and a program that runs and checks it | one command does everything on a fresh Linux, a second computer gets the same hashes, and time, memory and disk space are measured |
| 5 | [Website](https://lazy-fortran.github.io/seed/) with the steps, their sources and hashes, the commands and the downloads | done up to R2: an emulator in the browser runs the real seed with the same hashes. The steps behind R2 follow with the release |
| 6 | Release: tag, source archive, hashes, notes | the archive builds without this repository |
| 7 | Crate | `cargo package` works, and people from outside have tried it. Its publication is a decision of its own |

After the release: R3 on RISC-V and in the browser, rustc on ARM64, and the start on a computer without an operating system.

## Work in R3 for step 1

About 80 language features are used by rustc 1.100 and not by 1.54. Those that matter:

- traits in constant functions
- generic associated types, `impl Trait` in more places, constants as arguments of types
- `let … else`, conditions with several `let`, `const { … }`, `c"…"`, `offset_of!`
- functions that pause: `gen` and `async`
- the edition 2024, with its rules for the end of temporary values

## Limits

- The official rustc contains LLVM, so its bytes are different. The comparison is with the same source built by it.
- The kernel of Linux and programs such as `make` and `tar` take part, though none of them translates anything.
- The browser shows the steps. It is no proof, because browser and emulator come from other compilers.
