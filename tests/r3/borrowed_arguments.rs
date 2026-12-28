use std::path::{Path, PathBuf};
struct A {
    name: String,
    macros: bool,
}
fn main() {
    let to = PathBuf::from("/tmp/some/long/folder/for/this/test");
    let all = vec![
        A {
            name: "one".into(),
            macros: false,
        },
        A {
            name: "two_with_a_longer_name".into(),
            macros: true,
        },
    ];
    let file = |i: usize| to.join(format!("lib{}-{}.{}", all[i].name, i, if all[i].macros { "so" } else { "rlib" }));
    println!("{}={}", "name", file(1).display());
    let s = format!("{}={}", "name", file(1).display());
    println!("{s}");
    let mut v: Vec<String> = Vec::new();
    for p in [Some(0usize), None, Some(1)] {
        match p {
            Some(i) => v.push(format!("{}={}", "name", file(i).display())),
            None => v.push("none".into()),
        };
    }
    println!("{v:?}");
    let q: &Path = &file(0);
    println!("{}", q.display());
    for p in &[Some(0usize), None, Some(1)] {
        let mut c = std::process::Command::new("/bin/echo");
        match p {
            Some(i) => c.arg("--extern").arg(format!("{}={}", "name", file(*i).display())),
            None => c.arg("--extern").arg("x"),
        };
        println!("{c:?}");
    }
}
