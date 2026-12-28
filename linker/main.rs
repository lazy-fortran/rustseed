// The linker: makes a program or a library that is loaded from object files, archives and other libraries, for Linux on x86-64.
// It understands the options that rustc gives to the C compiler for this. The C library is the crate system in the library
// of rustc
mod input;
mod link;
mod output;
use input::Inputs;
use std::path::{Path, PathBuf};

pub fn fail(message: &str) -> ! {
    eprintln!("linker: {}", message);
    std::process::exit(1)
}

pub struct Settings {
    pub output: PathBuf,
    pub shared: bool,
    pub own_name: String,
    pub folders: Vec<String>, // where a program looks for its libraries
    pub exports: Option<Vec<String>>,
    pub without_names: bool,
}

// What the C library and its companions are called on a command line. All of it is in the crate system
const SYSTEM: [&str; 12] = ["c", "m", "dl", "rt", "util", "pthread", "gcc", "gcc_s", "gcc_eh", "c_nonshared", "unwind", "psm_s"];

fn main() {
    let mut words: Vec<String> = Vec::new();
    for word in std::env::args().skip(1) {
        if let Some(path) = word.strip_prefix('@') {
            let text = std::fs::read_to_string(path).unwrap_or_else(|e| fail(&format!("{}: {}", path, e)));
            words.extend(split_words(&text));
        } else {
            words.push(word);
        }
    }
    // -Wl,a,b and -Xlinker a give a and b to the linker itself
    let mut own: Vec<String> = Vec::new();
    for word in words {
        if let Some(rest) = word.strip_prefix("-Wl,") {
            own.extend(rest.split(',').map(String::from));
        } else if word != "-Xlinker" {
            own.push(word);
        }
    }
    let mut settings = Settings { output: PathBuf::from("a.out"), shared: false, own_name: String::new(), folders: Vec::new(), exports: None, without_names: false };
    let mut inputs = Inputs::new();
    let mut search: Vec<PathBuf> = Vec::new();
    let mut libraries = Vec::new();
    let mut whole = false;
    let mut only_static = false;
    let mut words = own.into_iter();
    while let Some(word) = words.next() {
        let mut behind = |start: &str| -> Option<String> {
            // -oNAME, -o NAME, -soname=NAME, -soname NAME
            let rest = word.strip_prefix(start)?;
            if rest.is_empty() {
                return words.next();
            }
            Some(rest.strip_prefix('=').unwrap_or(rest).to_string())
        };
        if !word.starts_with('-') {
            libraries.push((word, whole, false, false));
        } else if let Some(name) = behind("-output").or_else(|| behind("-soname")).or_else(|| behind("--soname")) {
            settings.own_name = name;
        } else if let Some(folder) = behind("-rpath-link").or_else(|| behind("--dynamic-linker")).or_else(|| behind("-dynamic-linker")).or_else(|| behind("-z")) {
            let _ = folder;
        } else if let Some(folder) = behind("-rpath").or_else(|| behind("--rpath")) {
            settings.folders.push(folder);
        } else if let Some(path) = behind("--version-script") {
            settings.exports = Some(read_exports(&path));
        } else if let Some(path) = behind("-o") {
            settings.output = PathBuf::from(path);
        } else if let Some(folder) = behind("-L") {
            search.push(PathBuf::from(folder));
        } else if let Some(name) = behind("-l") {
            libraries.push((name, whole, only_static, true));
        } else {
            match word.as_str() {
                "-shared" | "--shared" => settings.shared = true,
                "-Bstatic" | "-static" => only_static = true,
                "-Bdynamic" => only_static = false,
                "--whole-archive" => whole = true,
                "--no-whole-archive" => whole = false,
                "-s" | "--strip-all" => settings.without_names = true,
                // what is always so, or makes no difference here
                "-m64" | "-pie" | "-no-pie" | "-static-pie" | "-nodefaultlibs" | "-nostartfiles" | "-nostdlib" | "--gc-sections" | "--no-gc-sections" | "--as-needed"
                | "--no-as-needed" | "--eh-frame-hdr" | "--strip-debug" | "-S" | "--start-group" | "--end-group" | "-g" | "-rdynamic" | "--export-dynamic"
                | "--no-undefined-version" | "-pthread" => {}
                _ if word.starts_with("-O") || word.starts_with("-f") || word.starts_with("--hash-style") || word.starts_with("-W") => {}
                _ => fail(&format!("unknown option {}", word)),
            }
        }
    }
    for (name, whole, only_static, by_name) in libraries {
        if !by_name {
            inputs.read(Path::new(&name), whole);
        } else if !SYSTEM.contains(&name.as_str()) {
            let path = find_library(&search, &name, only_static).unwrap_or_else(|| fail(&format!("cannot find the library {}", name)));
            inputs.read(&path, whole);
        }
    }
    if !settings.shared {
        read_system(&mut inputs);
    }
    let image = link::link(&settings, inputs);
    output::write(&settings, image);
}

// The crate system and the crate core that it uses are in the library of rustc
fn read_system(inputs: &mut Inputs) {
    let own = std::env::current_exe().unwrap_or_else(|e| fail(&e.to_string()));
    let folder = own.with_file_name("../lib/rustlib/x86_64-unknown-linux-gnu/lib");
    let files = std::fs::read_dir(&folder).unwrap_or_else(|e| fail(&format!("{}: {}", folder.display(), e)));
    let mut paths: Vec<PathBuf> = files.filter_map(|file| Some(file.ok()?.path())).collect();
    paths.sort();
    for start in ["libsystem-", "libcore-", "libcompiler_builtins-"].iter() {
        let is_it = |path: &&PathBuf| path.file_name().map_or(false, |name| name.to_string_lossy().starts_with(start));
        if let Some(path) = paths.iter().find(is_it) {
            inputs.read(path, false);
        }
    }
}

fn find_library(folders: &[PathBuf], name: &str, only_static: bool) -> Option<PathBuf> {
    let mut names = vec![format!("lib{}.a", name), format!("lib{}.rlib", name)];
    if let Some(exact) = name.strip_prefix(':') {
        names = vec![exact.to_string()];
    } else if !only_static {
        names.insert(0, format!("lib{}.so", name));
    }
    folders.iter().flat_map(|folder| names.iter().map(move |name| folder.join(name))).find(|path| path.exists())
}

// The words of a file: between blanks and lines, where \ keeps the next character
fn split_words(text: &str) -> Vec<String> {
    let mut words = Vec::new();
    let mut word = String::new();
    let mut quoted = false;
    let mut any = false;
    let mut characters = text.chars();
    while let Some(c) = characters.next() {
        if c == '\\' {
            word.extend(characters.next());
            any = true;
        } else if c == '"' {
            quoted = !quoted;
            any = true;
        } else if c.is_whitespace() && !quoted {
            if any {
                words.push(std::mem::replace(&mut word, String::new()));
            }
            any = false;
        } else {
            word.push(c);
            any = true;
        }
    }
    if any {
        words.push(word);
    }
    words
}

// The names behind global: in a file like  { global: a; b; local: *; };
fn read_exports(path: &str) -> Vec<String> {
    let text = std::fs::read_to_string(path).unwrap_or_else(|e| fail(&format!("{}: {}", path, e)));
    let mut names = Vec::new();
    let mut global = true;
    for word in text.split(|c: char| c.is_whitespace() || "{};".contains(c)) {
        match word {
            "global:" => global = true,
            "local:" => global = false,
            "" => {}
            _ if global => names.push(word.to_string()),
            _ => {}
        }
    }
    names
}
