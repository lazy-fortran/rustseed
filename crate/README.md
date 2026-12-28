# rustseed

rustc 1.100 and `cargo` from a few bytes that a person can read, in pure Rust.

```sh
cargo install rustseed
rustseed rust-from-the-seed          # builds in this new folder, about an hour
rust-from-the-seed/build/made/2/bin/rustc --version
```

This program only unpacks the sources and starts `make`. Your own rustc translates nothing of the result. The way:

    seed (107 bytes) → A1 → A2 → F0 → R1 → R2 → R3 → rustc 1.100 → its library, cargo and itself

The first four are assemblers and a small Fortran compiler, R1 to R3 are Rust compilers written for this project. The source of rustc is downloaded and compared with a hash.
At the end rustc translates itself to the same bytes. `rustseed FOLDER same` does this too.

Needed are Linux on x86-64, `make`, a shell with the usual tools, `curl`, `xz`, 8 GB of memory and 20 GB on the disk.

Sources, explanations and what is missing: [github.com/lazy-fortran/rustseed](https://github.com/lazy-fortran/rustseed). In the browser: [lazy-fortran.github.io/seed](https://lazy-fortran.github.io/seed/).

`MIT OR Apache-2.0`, without warranty and liability. Rust is a trademark of the Rust Foundation. This project is independent of it and not endorsed by it.
