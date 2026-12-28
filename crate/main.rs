//! Unpacks the sources of rustseed and starts their Makefile. Nothing of the compiler that translates this program gets into the result.
use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio, exit};

static SOURCES: &[u8] = include_bytes!("rustseed.tar");
const TOOLS: [&str; 13] = ["make", "sh", "sed", "grep", "tar", "xz", "curl", "sha256sum", "cmp", "find", "sort", "od", "gzip"];

fn fail(text: &str) -> ! {
    eprintln!("rustseed: {text}");
    exit(1)
}

fn main() {
    let mut words: Vec<String> = std::env::args().skip(1).collect();
    if words.is_empty() || words[0].starts_with('-') {
        println!("rustseed FOLDER [r3 | rustc | cargo | same]...");
        println!("Builds rustc and cargo below FOLDER, from the seed on. This takes half an hour with 16 threads, 10 GB of free memory and 20 GB on the disk.");
        return;
    }
    if !cfg!(all(target_os = "linux", target_arch = "x86_64")) {
        fail("rustc is built on Linux with x86-64 only");
    }
    let folder = words.remove(0);
    if words.is_empty() {
        words = vec!["rustc".into(), "cargo".into()];
    }
    let paths = std::env::var_os("PATH").unwrap_or_default();
    let missing: Vec<&str> = TOOLS.into_iter().filter(|tool| !std::env::split_paths(&paths).any(|path| path.join(tool).exists())).collect();
    if !missing.is_empty() {
        fail(&format!("please install {}", missing.join(", ")));
    }
    if !Path::new(&folder).join("Makefile").exists() {
        std::fs::create_dir_all(&folder).unwrap_or_else(|e| fail(&format!("{folder}: {e}")));
        let mut tar = Command::new("tar").args(["-x", "--strip-components=1", "-C", &folder]).stdin(Stdio::piped()).spawn().unwrap_or_else(|e| fail(&format!("tar: {e}")));
        let written = tar.stdin.take().unwrap().write_all(SOURCES);
        if written.is_err() || !tar.wait().is_ok_and(|status| status.success()) {
            fail("the sources could not be unpacked");
        }
    }
    let jobs = std::thread::available_parallelism().map_or(1, |n| n.get());
    let status = Command::new("make").arg("-C").arg(&folder).arg(format!("-j{jobs}")).arg(format!("JOBS={jobs}")).args(&words).status();
    exit(status.unwrap_or_else(|e| fail(&format!("make: {e}"))).code().unwrap_or(1))
}
