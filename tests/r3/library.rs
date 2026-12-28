use std::collections::{BTreeMap, HashMap};
use std::fmt;
#[derive(Debug, Clone, PartialEq)]
enum Shape {
    Circle(f64),
    Rect { w: f64, h: f64 },
    Named(String, Box<Shape>),
    Nothing,
}
impl Shape {
    fn area(&self) -> f64 {
        match self {
            Shape::Circle(r) => 3.14159 * r * r,
            Shape::Rect { w, h } => w * h,
            Shape::Named(_, s) => s.area(),
            Shape::Nothing => 0.0,
        }
    }
}
impl fmt::Display for Shape {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "<{:.3}>", self.area())
    }
}
trait Speak {
    fn say(&self) -> String;
    fn twice(&self) -> String {
        format!("{0} {0}", self.say())
    }
}
struct Dog(u8);
struct Cat {
    name: &'static str,
}
impl Speak for Dog {
    fn say(&self) -> String {
        format!("wuff{}", self.0)
    }
}
impl Speak for Cat {
    fn say(&self) -> String {
        self.name.to_uppercase()
    }
}
impl Drop for Cat {
    fn drop(&mut self) {
        println!("bye {}", self.name);
    }
}
fn fib(n: u64) -> u64 {
    if n < 2 {
        n
    } else {
        fib(n - 1) + fib(n - 2)
    }
}
fn parse(s: &str) -> Result<i32, std::num::ParseIntError> {
    let n: i32 = s.trim().parse()?;
    Ok(n * 2)
}
fn main() {
    let v: Vec<i32> = (1..10).filter(|x| x % 2 == 1).map(|x| x * x).collect();
    println!("{:?} sum {}", v, v.iter().sum::<i32>());
    let shapes = vec![
        Shape::Circle(1.5),
        Shape::Rect { w: 2.0, h: 3.5 },
        Shape::Named("x".to_string(), Box::new(Shape::Circle(0.1))),
        Shape::Nothing,
    ];
    for s in &shapes {
        println!("{} {:?}", s, s);
    }
    println!("{:#?}", shapes[2]);
    let a: Vec<Box<dyn Speak>> = vec![Box::new(Dog(3)), Box::new(Cat { name: "minka" })];
    for x in a.iter() {
        println!("{}", x.twice());
    }
    drop(a);
    let mut m = HashMap::new();
    for w in "the quick brown fox jumps over the lazy dog the end".split(' ') {
        *m.entry(w).or_insert(0) += 1;
    }
    let b: BTreeMap<_, _> = m.into_iter().collect();
    println!("{:?}", b);
    println!("{} {:?} {:?}", fib(20), parse(" 21 "), parse("x1"));
    println!("{:>8}|{:<8}|{:^8}|{:08.3}|{:+}|{:#x}|{:#010b}", "a", "b", "c", 3.14159, 5, 255, 5);
    println!("{} {} {} {}", f64::MAX, 1e-7, 0.1 + 0.2, 1.0f32 / 3.0);
    println!("{} {} {}", i128::MIN, u128::MAX / 7, (-7i32).rem_euclid(3));
    let mut s = String::from("grüße");
    s.push('!');
    println!("{} {} {:?}", s, s.len(), s.chars().rev().collect::<String>());
    let mut w = vec![5, 3, 9, 1, 7, 2];
    w.sort();
    println!("{:?} {:?}", w, w.binary_search(&7));
    let c = std::cell::RefCell::new(5);
    *c.borrow_mut() += 1;
    println!("{:?}", c);
}
