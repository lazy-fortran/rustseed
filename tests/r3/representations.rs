#![allow(dead_code)]
use std::mem::{align_of, size_of};
use std::num::NonZero;
use std::rc::Rc;
enum A {
    X(u32, bool, u64),
    Y(u8),
    Z(u16),
    W,
}
enum B {
    X(Box<i32>, u64),
    Y(u64),
    Z,
}
enum C {
    X(u64, u8, Option<bool>, u32),
    Y(u32),
    Z(u16, u8),
}
enum D {
    L(A),
    M(B),
    N(C),
    O(u64),
    P([u8; 3]),
}
struct S1(u8, [u8; 16], bool, u16);
struct S2(u8, u32, char, u16, [u8; 6]);
struct S3 {
    a: Option<u32>,
    b: Vec<u8>,
    c: u8,
    d: Option<NonZero<u32>>,
}
enum E {
    A(S1),
    B(S2, u8),
    C(S3),
    D(D),
    E(u8, u16, u32),
}
enum F {
    A(Vec<u8>),
    B(String, u8),
    C(u64),
    D(u32, u32),
}
enum G {
    A(F, u32),
    B(E),
    C(Rc<G>),
    D((u8, u16, u8)),
}
enum H {
    A { x: u32, k: K, y: [u16; 3] },
    B { z: u64 },
    C(K, K),
}
#[derive(Clone, Copy)]
enum K {
    P,
    Q,
    R,
}
enum I {
    A(u8, (u8, bool, u8), [u8; 2]),
    B(u8),
    C(u8, u8),
}
enum J {
    A(&'static str, K),
    B(u64, u8),
    C(u16),
}
#[repr(align(16))]
struct Al(u8);
enum M {
    A(Al, K),
    B(u32),
}
enum N {
    A(std::cell::Cell<Option<bool>>, u64),
    B(u32, u8),
}
type U = (u8, bool, [u32; 2], K, u16);
type V = Option<Option<Option<G>>>;
macro_rules! s { ($($t:ty),*) => { $(println!("{} {} {}", stringify!($t), size_of::<$t>(), align_of::<$t>());
    println!(" {} {}", size_of::<Option<$t>>(), size_of::<Option<Option<Result<$t, u8>>>>()); )* } }
fn mk() -> Vec<E> {
    vec![
        E::A(S1(1, [2; 16], true, 3)),
        E::B(S2(4, 5, 'c', 6, [7; 6]), 8),
        E::C(S3 {
            a: Some(9),
            b: vec![1, 2],
            c: 3,
            d: NonZero::new(4),
        }),
        E::D(D::L(A::X(10, false, 11))),
        E::D(D::L(A::Y(12))),
        E::D(D::L(A::Z(13))),
        E::D(D::L(A::W)),
        E::D(D::M(B::X(Box::new(14), 15))),
        E::D(D::M(B::Y(16))),
        E::D(D::M(B::Z)),
        E::D(D::N(C::X(17, 18, Some(true), 19))),
        E::D(D::N(C::X(17, 18, None, 19))),
        E::D(D::N(C::Y(20))),
        E::D(D::N(C::Z(21, 22))),
        E::D(D::O(23)),
        E::D(D::P([24; 3])),
        E::E(25, 26, 27),
    ]
}
fn sum(e: &E) -> u64 {
    match e {
        E::A(S1(a, b, c, d)) => *a as u64 + b[15] as u64 + *c as u64 + *d as u64,
        E::B(S2(a, b, c, d, f), g) => *a as u64 + *b as u64 + *c as u64 + *d as u64 + f[5] as u64 + *g as u64,
        E::C(S3 { a, b, c, d }) => a.unwrap() as u64 + b.len() as u64 + *c as u64 + d.unwrap().get() as u64,
        E::D(d) => match d {
            D::L(A::X(a, b, c)) => *a as u64 + *b as u64 + c,
            D::L(A::Y(a)) => *a as u64,
            D::L(A::Z(a)) => *a as u64,
            D::L(A::W) => 1000,
            D::M(B::X(a, b)) => **a as u64 + b,
            D::M(B::Y(a)) => *a,
            D::M(B::Z) => 2000,
            D::N(C::X(a, b, c, d)) => a + *b as u64 + c.map_or(500, |x| x as u64) + *d as u64,
            D::N(C::Y(a)) => *a as u64,
            D::N(C::Z(a, b)) => *a as u64 + *b as u64,
            D::O(a) => *a,
            D::P(a) => a[2] as u64,
        },
        E::E(a, b, c) => *a as u64 + *b as u64 + *c as u64,
    }
}
fn main() {
    s!(A, B, C, D, S1, S2, S3, E, F, G, H, K, I, J, Al, M, N, U, V);
    for e in &mk() {
        println!("{}", sum(e));
    }
    let mut o: Vec<Option<E>> = mk().into_iter().map(Some).collect();
    o.push(None);
    for e in &o {
        println!("{:?}", e.as_ref().map(sum));
    }
}
