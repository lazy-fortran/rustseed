// builder WHAT RUSTC SOURCE MADE TO JOBS PLAN... -- OPTION...: translates the crates of plans with rustc, as many at a time as JOBS says.
// SOURCE is the folder of the source of rustc, MADE has the files that were written by programs, TO takes the results. The format of a plan is
// explained in r3/main.rs. There are also the words macros, for a crate of procedural macros, and links, for crates that no other calls by name. WHAT is library for the crates of rustc itself, which use nothing else, and program for all others
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::{exit, Command};
use std::sync::{Condvar, Mutex};
use std::time::Instant;

#[derive(Default)]
struct Crate {
    name: String,
    edition: String,
    path: PathBuf,
    options: Vec<String>,
    variables: Vec<(String, String)>,
    macros: bool,
    uses: Vec<(String, String, Option<usize>)>, // name here, ID, place in the list of crates
}

struct Settings {
    library: bool,
    rustc: String,
    source: PathBuf,
    made: String,
    to: PathBuf,
    plans: Vec<String>,
    options: Vec<String>,
}

fn fail(message: &str) -> ! {
    eprintln!("builder: {}", message);
    exit(1)
}

fn halves(word: &str) -> (&str, &str) {
    let middle = word.find('=').unwrap_or(word.len());
    (&word[..middle], word.get(middle + 1..).unwrap_or(&word[..middle]))
}

// vendor/NAME-VERSION/src/lib.rs
fn package(path: &str) -> (&str, &str) {
    let folder = path.split('/').nth(1).unwrap_or("");
    let version = folder.match_indices('-').find(|(i, _)| folder[i + 1..].starts_with(|c: char| c.is_ascii_digit()));
    version.map_or((folder, "0.0.0"), |(i, _)| (&folder[..i], &folder[i + 1..]))
}

fn describe(own: &mut Crate, version: &str) {
    let numbers: Vec<&str> = version.split(|c| c == '.' || c == '-' || c == '+').collect();
    own.variables.push(("CARGO_PKG_VERSION".to_string(), version.to_string()));
    for (part, number) in ["MAJOR", "MINOR", "PATCH"].iter().zip(numbers) {
        own.variables.push((format!("CARGO_PKG_VERSION_{}", part), number.to_string()));
    }
}

fn read(plans: &[String], settings: &Settings) -> Vec<Crate> {
    let mut all: Vec<Crate> = Vec::new();
    let mut known: HashMap<String, usize> = HashMap::new(); // a later crate replaces an earlier one with the same ID
    let mut common = Crate::default();
    let mut left_out = false;
    for plan in plans {
        let text = std::fs::read_to_string(plan).unwrap_or_else(|e| fail(&format!("{}: {}", plan, e)));
        for line in text.lines() {
            let mut words = line.split(' ');
            let word = words.next().unwrap_or("");
            if word == "crate" {
                let (name, id) = halves(words.next().unwrap_or(""));
                let edition = words.next().unwrap_or("").to_string();
                let path = words.next().unwrap_or("");
                left_out = name == "proc_macro" && !settings.library;
                if left_out {
                    continue;
                }
                if path.is_empty() {
                    // procedural macros as R3 needs them. Here their crate itself came before
                    let real = all.iter().rposition(|c| c.name == name).unwrap_or_else(|| fail(&format!("the crate {} is missing", name)));
                    known.insert(id.to_string(), real);
                    left_out = true;
                    continue;
                }
                let file = if path.ends_with(".rs") { path.to_string() } else { format!("{}/src/lib.rs", path) };
                let folder = path.split("/src/").next().unwrap_or("").trim_end_matches("/lib.rs");
                let mut own = Crate { name: name.to_string(), edition, options: common.options.clone(), variables: common.variables.clone(), ..Crate::default() };
                let here = Path::new(&file).exists();
                own.path = if here { PathBuf::from(&file) } else { settings.source.join(&file) };
                let (of_package, version) = package(path);
                own.variables.push(("CARGO_PKG_NAME".to_string(), of_package.to_string()));
                own.variables.push(("CARGO_CRATE_NAME".to_string(), name.to_string()));
                own.variables.push(("CARGO_MANIFEST_DIR".to_string(), settings.source.join(folder).display().to_string()));
                describe(&mut own, version);
                if settings.library && known.contains_key("std") {
                    own.uses = ["core", "alloc", "std"].iter().map(|used| (used.to_string(), used.to_string(), known.get(*used).copied())).collect();
                }
                known.insert(id.to_string(), all.len());
                all.push(own);
                continue;
            }
            if left_out {
                continue;
            }
            let own = all.last_mut().unwrap_or(&mut common);
            match word {
                "with" => own.options.extend(words.map(|w| format!("feature=\"{}\"", w))),
                "cfg" => own.options.extend(words.map(|w| w.find('=').map_or(w.to_string(), |i| format!("{}=\"{}\"", &w[..i], &w[i + 1..])))),
                "uses" => {
                    for (name, id) in words.map(halves) {
                        own.uses.push((name.to_string(), id.to_string(), known.get(id).copied()));
                    }
                }
                "links" => words.for_each(|id| own.uses.push((format!("force:{}", id), id.to_string(), known.get(id).copied()))),
                "env" => {
                    let name = words.next().unwrap_or("");
                    let value = words.collect::<Vec<_>>().join(" ");
                    if name == "CARGO_PKG_VERSION" {
                        describe(own, &value);
                    }
                    let value = value.strip_prefix("/out/").map_or(value.clone(), |rest| format!("{}/{}", settings.made, rest));
                    own.variables.push((name.to_string(), value));
                }
                "macros" => own.macros = true,
                "" | "#" => {}
                _ => fail(&format!("unknown word in {}: {}", plan, word)),
            }
        }
    }
    all
}

fn translate(all: &[Crate], n: usize, settings: &Settings) -> bool {
    let own = &all[n];
    // The name of a file has the number of its crate, since some packages are there in several versions
    let file = |i: usize| settings.to.join(format!("lib{}-{}.{}", all[i].name, i, if all[i].macros { "so" } else { "rlib" }));
    let program = own.name == "main";
    let output = if program { settings.to.join("program") } else { file(n) };
    // As make does it: what is younger than all that it was made of stays
    let time = |path: &Path| std::fs::metadata(path).and_then(|data| data.modified()).ok();
    let mut parts: Vec<PathBuf> = own.uses.iter().filter_map(|used| used.2).map(file).collect();
    parts.extend(settings.plans.iter().map(PathBuf::from));
    parts.extend([PathBuf::from(&settings.rustc), own.path.clone()]);
    if parts.iter().all(|part| time(&output) > time(part)) {
        return true;
    }
    let mut command = Command::new(&settings.rustc);
    command.arg(&own.path).args(&["--crate-name", &own.name, "--edition", &own.edition, "--cap-lints", "allow", "-o"]).arg(&output);
    command.args(&["--crate-type", if program { "bin" } else if own.macros { "proc-macro" } else { "rlib" }]);
    command.arg(format!("-Cmetadata={}", n)).arg("-L").arg(&settings.to).args(&settings.options);
    // The last one that fits counts. So the results are the same in every folder
    let here = std::env::current_dir().unwrap_or_else(|e| fail(&format!("the folder: {}", e)));
    command.arg(format!("--remap-path-prefix={}=.", here.display())).arg(format!("--remap-path-prefix={}=.", settings.source.display())).arg(format!("--remap-path-prefix={}=out", settings.made));
    if !program {
        command.arg(format!("-Cextra-filename=-{}", n));
    }
    for option in &own.options {
        command.arg("--cfg").arg(option);
    }
    for (name, id, place) in &own.uses {
        match place {
            Some(i) => command.arg("-Zunstable-options").arg("--extern").arg(format!("{}={}", name, file(*i).display())),
            None if settings.library => fail(&format!("{} uses {}, which is missing", own.name, id)),
            None => command.arg("--extern").arg(name),
        };
    }
    command.envs(own.variables.iter().map(|(a, b)| (a, b))).env("RUSTC_BOOTSTRAP", "1");
    let start = Instant::now();
    let done = command.output().unwrap_or_else(|e| fail(&format!("{}: {}", settings.rustc, e)));
    if done.status.success() {
        println!("{} {:.0} s", own.name, start.elapsed().as_secs_f64());
    } else {
        println!("{} failed: {}\n{}", own.name, done.status, String::from_utf8_lossy(&done.stderr));
    }
    done.status.success()
}

#[derive(Clone, Copy, PartialEq)]
enum State {
    Waiting,
    AtWork,
    Done,
}

fn main() {
    let words: Vec<String> = std::env::args().skip(1).collect();
    let end = words.iter().position(|w| w == "--").unwrap_or(words.len());
    if end < 7 {
        fail("library|program RUSTC SOURCE MADE TO JOBS PLAN... -- OPTION...");
    }
    let options = words.get(end + 1..).unwrap_or(&[]).to_vec();
    let settings = Settings { library: words[0] == "library", rustc: words[1].clone(), source: PathBuf::from(&words[2]), made: words[3].clone(), to: PathBuf::from(&words[4]), plans: words[6..end].to_vec(), options };
    let jobs: usize = words[5].parse().unwrap_or(1);
    let all = read(&words[6..end], &settings);
    let states = Mutex::new((vec![State::Waiting; all.len()], false)); // and whether one failed
    let change = Condvar::new();
    std::fs::create_dir_all(&settings.to).unwrap_or_else(|e| fail(&format!("{}: {}", words[4], e)));
    let work = || loop {
        let mut now = states.lock().unwrap();
        let next = loop {
            if now.1 || !now.0.contains(&State::Waiting) {
                return;
            }
            let ready = |c: &Crate| c.uses.iter().all(|u| u.2.map_or(true, |i| now.0[i] == State::Done));
            match (0..all.len()).find(|i| now.0[*i] == State::Waiting && ready(&all[*i])) {
                Some(i) => break i,
                None => now = change.wait(now).unwrap(),
            }
        };
        now.0[next] = State::AtWork;
        drop(now);
        let done = translate(&all, next, &settings);
        let mut now = states.lock().unwrap();
        now.0[next] = State::Done;
        now.1 |= !done;
        drop(now);
        change.notify_all();
    };
    std::thread::scope(|scope| (0..jobs).for_each(|_| drop(scope.spawn(&work))));
    exit(states.into_inner().unwrap().1 as i32)
}
