#![feature(deref_patterns)]
#![allow(incomplete_features)]
use std::rc::Rc;
enum E {
    Num(i32),
    Neg(Box<E>),
    Add(Box<E>, Rc<E>),
    Unit,
    S { b: Box<(i32, E)> },
}
fn show(e: &E) -> String {
    match e {
        E::Num(n) if *n > 100 => "big".into(),
        E::Num(n) => n.to_string(),
        E::Neg(E::Num(n)) => format!("-{n}"),
        E::Neg(E::Neg(x)) => format!("--{}", show(x)),
        E::Neg(x) => format!("-({})", show(x)),
        E::Add(E::Unit, E::Num(3)) => "u+3".into(),
        E::Add(a, E::Unit) => format!("{}+u", show(a)),
        E::Add(a, b) => format!("{}+{}", show(a), show(b)),
        E::S { b: (1 | 2, E::Unit) } => "S12".into(),
        E::S { b: (n, x) } => format!("S{n}{}", show(x)),
        E::Unit => "u".into(),
    }
}
fn bump(e: &mut E) {
    match e {
        E::Neg(E::Num(n)) => *n += 1,
        E::S { b: (n, E::Unit) } => {
            *n = 9;
        }
        _ => {}
    }
}
fn n(x: i32) -> Box<E> {
    Box::new(E::Num(x))
}
fn main() {
    let mut l = vec![
        E::Num(5),
        E::Num(500),
        E::Neg(n(4)),
        E::Neg(Box::new(E::Neg(n(7)))),
        E::Neg(Box::new(E::Unit)),
        E::Add(Box::new(E::Unit), Rc::new(E::Num(3))),
        E::Add(n(1), Rc::new(E::Unit)),
        E::Add(n(1), Rc::new(E::Num(2))),
        E::S { b: Box::new((2, E::Unit)) },
        E::S { b: Box::new((3, E::Unit)) },
    ];
    for e in &l {
        println!("{}", show(e));
    }
    for e in &mut l {
        bump(e);
    }
    for e in &l {
        println!("{}", show(e));
    }
}
