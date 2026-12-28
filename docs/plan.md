# State and plan

Goal: from a few bytes to the current Rust compiler, in few steps that everyone can repeat, with nothing written in C or C++ among the compilers, assemblers, linkers and libraries.

    seed → A1 → A2 → F0 → R1 → R2 → R3 → rustc 1.100 → itself

Every rustc is made to be built by the version before it. R3 instead knows the Rust of 1.100 and translates that rustc directly.

| | Step | State |
|---|---|---|
| 1 | R3 translates `core`, `alloc`, `std` and rustc with Cranelift, and rustc builds `cargo` | done on x86-64. On ARM64 R3 translates itself |
| 2 | Proof: rustc 1.100 translates itself to the same bytes, and the same source built by the official rustc leads to these bytes too | done |
| 3 | `cargo` with [network/](../network) fetches packages from crates.io and builds them | done |
| 4 | `make rustc cargo same` does everything on a fresh Linux, and a second computer gets the same hashes | done on one computer. The workflow [rustc](../.github/workflows/rustc.yml) repeats it on one of GitHub |
| 5 | [Website](https://lazy-fortran.github.io/seed/) with the steps, their sources and hashes, the commands and the downloads | done. In the browser an emulator runs the real seed up to R2, with the same hashes |
| 6 | Release with tag, source archive and hashes. The archive builds without this repository | done, 1.0.0 |
| 7 | [Crate](../crate) that contains the sources and starts the build | `cargo package` works. It is not published |

Next: R3 on RISC-V and in the browser, rustc on ARM64, and the start on a computer without an operating system.

## Limits

- The official rustc contains LLVM, so its bytes are different. The comparison is with the same source built by it.
- The kernel of Linux and programs such as `make` and `tar` take part, though none of them translates anything.
- The browser shows the steps. It is no proof, because browser and emulator come from other compilers.
