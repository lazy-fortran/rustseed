use std::collections::HashMap;
fn halves(word: &str) -> (&str, &str) {
    let middle = word.find('=').unwrap_or(word.len());
    (&word[..middle], word.get(middle + 1..).unwrap_or(&word[..middle]))
}
fn package(path: &str) -> (&str, &str) {
    let folder = path.split('/').nth(1).unwrap_or("");
    let version = folder
        .match_indices('-')
        .find(|(i, _)| folder[i + 1..].starts_with(|c: char| c.is_ascii_digit()));
    version.map_or((folder, "0.0.0"), |(i, _)| (&folder[..i], &folder[i + 1..]))
}
fn describe(own: &mut Vec<(String, String)>, version: &str) {
    let numbers: Vec<&str> = version.split(|c| c == '.' || c == '-' || c == '+').collect();
    own.push(("CARGO_PKG_VERSION".to_string(), version.to_string()));
    for (part, number) in ["MAJOR", "MINOR", "PATCH"].iter().zip(numbers) {
        own.push((format!("CARGO_PKG_VERSION_{}", part), number.to_string()));
    }
}
fn main() {
    let made = "/x/y".to_string();
    for value in ["/out/thiserror", "abc", "0.1.0-preview"] {
        let value = value.to_string();
        let value = value
            .strip_prefix("/out/")
            .map_or(value.clone(), |rest| format!("{}/{}", made, rest));
        println!("{value:?}");
    }
    for p in [
        "vendor/a-b-1.2.3+x",
        "compiler/rustc_x",
        "vendor/self_cell-1.2.1",
        "vendor/fnv-1.0.7/lib.rs",
        "rustc/stop.rs",
        "x",
    ] {
        let mut v = vec![];
        let (a, b) = package(p);
        describe(&mut v, b);
        println!("{a} {b} {v:?} {:?}", halves(p));
    }
    for w in ["a=b", "a", "a=b=c", "="] {
        println!(
            "{:?} {:?}",
            halves(w),
            w.find('=').map_or(w.to_string(), |i| format!("{}=\"{}\"", &w[..i], &w[i + 1..]))
        );
    }
    let mut h: HashMap<String, usize> = HashMap::new();
    for (i, w) in "a b c a".split(' ').enumerate() {
        h.insert(w.to_string(), i);
    }
    let mut k: Vec<_> = h.into_iter().collect();
    k.sort();
    println!("{k:?}");
}
