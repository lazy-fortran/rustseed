# rustseed

rustc 1.100 and `cargo` from a few bytes that a person can read, in pure Rust.

```sh
cargo install rustseed               # or, from the repository: make crate && cargo install --path build/crate
rustseed rust-from-the-seed          # builds in this new folder, about half an hour with 16 threads
rust-from-the-seed/build/made/2/bin/rustc --version
```

This program only unpacks the sources and starts `make`. Your own rustc translates nothing of the result. The way:

    seed (107 bytes) → A1 → A2 → F0 → R1 → R2 → R3 → rustc 1.100 → its library, cargo and itself

The seed is a program of 107 bytes, and under Linux a second one of 463 bytes starts it. A1 and A2 are assemblers, F0 is a small Fortran compiler, R1 to R3 are Rust compilers written for this project. The source of rustc is downloaded and compared with a hash.
`rustseed FOLDER same` adds the proof: this rustc translates itself to the same bytes, and all results have the published hashes.

Needed are Linux on x86-64, `make`, a shell with the usual tools, `curl`, `xz`, 10 GB of free memory and 20 GB on the disk.

Sources, explanations and what is missing: [github.com/lazy-fortran/rustseed](https://github.com/lazy-fortran/rustseed). In the browser: [lazy-fortran.github.io/seed](https://lazy-fortran.github.io/seed/).

`MIT OR Apache-2.0`, without warranty and liability. Rust is a trademark of the Rust Foundation. This project is independent of it and not endorsed by it.
