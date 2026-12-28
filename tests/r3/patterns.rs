struct Data {
    k: u8,
    v: Option<u32>,
}
impl Data {
    fn id(&self) -> Option<u32> {
        if self.k == 0 {
            None
        } else {
            self.v
        }
    }
}
struct Var {
    name: u64,
    data: Data,
}
#[derive(Clone, Copy)]
enum Node<'a> {
    A(&'a u8),
    Ctor(&'a Data),
    Variant(&'a Var),
    B,
}
use Node::*;
fn f(n: Node<'_>) -> u32 {
    match n {
        A(x) => *x as u32,
        Ctor(data) | Variant(Var { data, .. }) if data.id().is_some() => 100 + data.id().unwrap(),
        Ctor(d) => 1000 + d.k as u32,
        Variant(v) => v.name as u32,
        B => 7,
    }
}
fn main() {
    let d = Data { k: 1, v: Some(3) };
    let e = Data { k: 0, v: Some(3) };
    let v = Var {
        name: 55,
        data: Data { k: 1, v: Some(4) },
    };
    let w = Var {
        name: 56,
        data: Data { k: 0, v: Some(4) },
    };
    for n in [A(&9), Ctor(&d), Ctor(&e), Variant(&v), Variant(&w), B].iter() {
        println!("{}", f(*n));
    }
}
