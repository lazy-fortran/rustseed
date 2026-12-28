use std::fmt::Write as _;
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
struct P {
    x: i32,
    y: u8,
}
#[derive(Debug, Clone, PartialEq, PartialOrd, Hash, Eq, Ord)]
enum E {
    A,
    B(i64),
    C { a: Option<Box<E>>, b: (u8, String) },
}
trait Shape {
    const SIDES: u32;
    fn new() -> Self
    where
        Self: Sized;
    fn sides(&self) -> u32 {
        Self::SIDES
    }
}
struct Tri;
struct Sq;
impl Shape for Tri {
    const SIDES: u32 = 3;
    fn new() -> Self {
        Tri
    }
}
impl Shape for Sq {
    const SIDES: u32 = 4;
    fn new() -> Self {
        Sq
    }
    fn sides(&self) -> u32 {
        40
    }
}
fn total<A: Shape, B: Shape>() -> u32 {
    A::new().sides() * 100 + B::new().sides()
}
const TABLE: [u32; 8] = {
    let mut t = [0; 8];
    let mut i = 0;
    while i < 8 {
        t[i] = (i * i) as u32;
        i += 1;
    }
    t
};
static mut COUNT: usize = 0;
static NAMES: &[&str] = &["one", "two", "three"];
fn apply<F: FnMut(i32) -> i32>(mut f: F, n: i32) -> i32 {
    f(n) + f(n + 1)
}
fn boxed(n: i32) -> Box<dyn Fn(i32) -> i32> {
    Box::new(move |x| x + n)
}
fn compose(f: impl Fn(i32) -> i32, g: impl Fn(i32) -> i32) -> impl Fn(i32) -> i32 {
    move |x| g(f(x))
}
struct Countdown(u32);
impl Iterator for Countdown {
    type Item = u32;
    fn next(&mut self) -> Option<u32> {
        if self.0 == 0 {
            None
        } else {
            self.0 -= 1;
            Some(self.0)
        }
    }
}
impl std::ops::Add for P {
    type Output = P;
    fn add(self, o: P) -> P {
        P {
            x: self.x + o.x,
            y: self.y.wrapping_add(o.y),
        }
    }
}
impl std::ops::Index<usize> for P {
    type Output = i32;
    fn index(&self, i: usize) -> &i32 {
        assert!(i == 0, "bad index {}", i);
        &self.x
    }
}
union U {
    a: u32,
    b: f32,
}
#[repr(u8)]
#[derive(Clone, Copy)]
enum K {
    A = 5,
    B,
    C = 200,
}
macro_rules! maxi { ($x:expr) => ($x); ($x:expr, $($r:expr),+) => {{ let a = $x; let b = maxi!($($r),+); if a > b { a } else { b } }} }
fn slices(s: &[i32]) -> String {
    match s {
        [] => "none".into(),
        [a] => format!("one {}", a),
        [a, .., b] if a == b => format!("same {}", a),
        [a, rest @ ..] => format!("{} and {} more", a, rest.len()),
    }
}
fn main() {
    let p = P { x: 3, y: 250 };
    let q = P { y: 9, ..p };
    println!("{:?} {:?} {} {:?}", p + q, P::default(), p < q, p.cmp(&q));
    let e = E::C {
        a: Some(Box::new(E::B(-7))),
        b: (3, "hi".into()),
    };
    let f = e.clone();
    println!("{:?} {} {}", f, e == f, E::A < E::B(0));
    println!("{} {:?} {}", total::<Tri, Sq>(), TABLE, NAMES.join("-"));
    unsafe {
        COUNT += 3;
        println!("{}", { COUNT });
    }
    let mut sum = 0;
    println!(
        "{} {}",
        apply(
            |x| {
                sum += x;
                sum * 2
            },
            10
        ),
        sum
    );
    println!("{} {}", boxed(5)(6), compose(|x| x * 2, boxed(1))(10));
    println!("{:?}", Countdown(5).zip(Countdown(9).skip(1)).step_by(2).collect::<Vec<_>>());
    let u = U { b: 1.0 };
    println!("{:#x} {}", unsafe { u.a }, p[0]);
    println!("{} {} {}", K::A as u8, K::B as i32, K::C as i8);
    println!("{}", maxi!(3, 9, 4, 7));
    for s in [&[][..], &[1], &[1, 2, 1], &[1, 2, 3]].iter() {
        println!("{}", slices(s));
    }
    let mut s = String::new();
    write!(s, "{:>5}|{:<5}|{:^5}|{:e}|{:?}", 1, 'x', true, 1234.5, "q\"\n\u{1f600}").unwrap();
    println!("{}", s);
    let mut words: Vec<&str> = "pear apple fig banana".split_whitespace().collect();
    words.sort_by_key(|w| (w.len(), *w));
    println!("{:?}", words);
    let t: (i32, (f32, [u8; 3])) = (1, (2.5, [7; 3]));
    let (a, (b, [c, _, d])) = t;
    println!("{} {} {} {}", a, b, c, d);
    let r = 'outer: loop {
        for i in 0.. {
            if i * i > 200 {
                break 'outer i;
            }
            if i % 2 == 0 {
                continue;
            }
        }
    };
    println!("{}", r);
    let o: Option<Option<i32>> = Some(None);
    println!("{:?} {:?}", o, o.flatten().map_or(-1, |x| x));
    println!("{} {} {} {}", -7 / 2, -7 % 2, (-7i32) >> 1, 7u32.pow(3));
    println!("{} {} {}", 300i32 as u8, -1i8 as u32, 3.99f64 as i32);
    println!(
        "{:?} {:?} {:?}",
        250u8.checked_add(10),
        250u8.saturating_add(10),
        250u8.overflowing_add(10)
    );
    println!("{} {}", f64::NAN as i32, 1e20 as i32);
    println!("{}", "a,b,,c".split(',').map(|x| x.len().to_string()).collect::<Vec<_>>().join("+"));
    println!(
        "{:?}",
        "x=1;y=2".split(';').map(|kv| kv.split_once('=').unwrap()).collect::<Vec<_>>()
    );
    println!("{:?}", std::mem::size_of::<Option<Box<i32>>>());
    println!("{:?}", (1..=5).rev().fold(String::new(), |a, x| a + &x.to_string()));
    let res: Result<Vec<i32>, _> = "1 2 x".split(' ').map(str::parse::<i32>).collect();
    println!("{:?}", res.map_err(|e| e.to_string()));
    let v = vec![1, 2, 3];
    let z = v.iter().position(|&x| x == 9).expect("not there");
    println!("{}", z);
}
