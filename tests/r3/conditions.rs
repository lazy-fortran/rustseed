struct D(&'static str);
impl Drop for D {
    fn drop(&mut self) {
        println!("drop {}", self.0);
    }
}
struct P {
    a: D,
    b: D,
    n: (u32, D),
    k: u64,
}
struct Q {
    d: D,
    k: u32,
}
impl Drop for Q {
    fn drop(&mut self) {
        println!("drop Q");
    }
}
fn make(s: [&'static str; 3]) -> P {
    P {
        a: D(s[0]),
        b: D(s[1]),
        n: (3, D(s[2])),
        k: 9,
    }
}
fn main() {
    let p = make(["a", "b", "c"]);
    let f = move || println!("in f {}", p.a.0);
    f();
    println!("outside {} {}", p.b.0, p.n.1.0);
    drop(f);
    let g = || {
        let x = p.n.1;
        println!("in g {}", x.0)
    };
    g();
    println!("still {} {}", p.b.0, p.n.0);
    let mut q = make(["d", "e", "f"]);
    {
        let mut h = || {
            q.k += 1;
            q.n.0 += 2;
            let y = || q.a.0;
            println!("{} {}", y(), q.b.0)
        };
        h();
        h();
    }
    println!("{} {}", q.k, q.n.0);
    let r = Q { d: D("r"), k: 5 };
    let i = move || r.k + r.d.0.len() as u32;
    println!("{}", i());
    drop(i);
    let s = make(["g", "h", "i"]);
    let j = move || {
        let k = move || println!("{} {}", s.a.0, s.n.0);
        k();
    };
    j();
    println!("end {}", s.b.0);
    if let P { a: D(n), k: 9, .. } = &s_like()
        && n.len() == 1
        && let Some(c) = n.chars().next()
    {
        println!("chain {c}");
    } else {
        println!("no");
    }
    let Some(v) = maybe(3) else { panic!() };
    let Some(w) = maybe(v.k + 100) else {
        println!("else");
        return;
    };
    println!("never {}", w.k);
}
fn maybe(k: u32) -> Option<Q> {
    println!("maybe {k}");
    if k < 50 { Some(Q { d: D("m"), k }) } else { None }
}
fn s_like() -> P {
    make(["x", "y", "z"])
}
