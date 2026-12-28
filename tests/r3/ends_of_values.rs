struct D(String);
impl Drop for D {
    fn drop(&mut self) {
        println!("drop {}", self.0);
    }
}
fn d(s: &str) -> D {
    D(s.to_string())
}
struct S<'a>(&'a str);
impl<'a> std::fmt::Display for S<'a> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.0)
    }
}
impl D {
    fn show(&self) -> S<'_> {
        S(&self.0)
    }
}
struct K {
    d: String,
}
fn main() {
    let _l = Last;
    println!("{}", d("one").show());
    println!("{}={}", "name", d("two").show());
    let f = |i: usize| d(["a", "b"][i]);
    println!("{}", f(0).show());
    println!("{}={}", "name", f(1).show());
    let k = K { d: "x".into() };
    let g = |i: usize| D(format!("{}-{}", k.d, i));
    println!("{}={}", "name", g(1).show());
    let to = std::path::PathBuf::from("/tmp/some/long");
    println!("{}={}", "name", to.join("x").display());
    println!("{}", to.join("x").display());
    let h = |i: usize| to.join(format!("lib{}-{}", k.d, i));
    println!("{}={}", "name", h(1).display());
}
fn more() -> String {
    for i in 0..2 {
        if i == 1 {
            println!("{} {}", d("in if").show(), d("second").show())
        } else {
            println!("{}", format!("{}{}", d("inner").show(), d("inner2").show()))
        }
    }
    let s = match 3 {
        3 => format!("{}", d("arm").show()),
        _ => String::new(),
    };
    let a = format_args!("{}", 5).to_string();
    println!("{a} {}", d(&s).show());
    {
        println!("{}", d("block").show());
    }
    let r: Result<u8, String> = (|| {
        let _x = d("early");
        Err(format!("{} {}", d("e").show(), 1))?
    })();
    println!("{r:?}");
    format!("{}", d("tail").show())
}
struct Last;
impl Drop for Last {
    fn drop(&mut self) {
        println!("{}", more());
    }
}
