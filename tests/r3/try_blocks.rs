#![feature(yeet_expr, try_blocks, try_blocks_heterogeneous)]
#[derive(Debug)]
struct D(i32);
impl Drop for D {
    fn drop(&mut self) {
        println!("drop {}", self.0)
    }
}
#[derive(Debug)]
enum E {
    A(i32),
    B,
}
impl From<std::num::ParseIntError> for E {
    fn from(_: std::num::ParseIntError) -> E {
        E::B
    }
}
fn f(x: i32) -> Result<i32, E> {
    let _d = D(x);
    if x > 2 {
        do yeet E::A(x)
    }
    Ok(x)
}
fn o(x: i32) -> Option<i32> {
    if x > 2 {
        do yeet
    }
    Some(x)
}
fn g(s: &str) -> i32 {
    let r = try {
        let d = D(9);
        let v = s.parse::<i32>()?;
        println!("{:?}", d);
        v + 1
    };
    match r {
        Ok(x) => x,
        Err(_) => -1,
    }
}
fn h(s: &str) -> Result<i32, E> {
    let r: Result<_, E> = try {
        let v = f(1)?;
        if s.len() > 2 {
            do yeet E::A(v)
        }
        v * 2
    };
    println!("{:?}", r);
    let _ = try {
        f(7)?;
    };
    let w = [Some(1), None].map(|x| try { x? + 1 });
    println!("{:?}", w);
    Ok(s.parse::<i32>()?)
}
fn main() {
    println!("{:?} {:?} {:?} {:?}", f(1), f(3), o(2), o(3));
    println!("{} {}", g("41"), g("x"));
    println!("{:?} {:?}", h("12"), h("abc"));
}
