#![feature(iter_macro, yield_expr, coroutines)]
use std::fmt::Debug;
enum K<'a> {
    One(u8),
    Many(&'a [T<'a>]),
}
struct T<'a> {
    p: Option<u8>,
    k: K<'a>,
}
impl T<'_> {
    fn all(&self) -> impl Iterator<Item = Option<u8>> {
        Box::new(std::iter::iter!(|| {
            match self.k {
                K::One(n) => {
                    yield self.p;
                    yield Some(n);
                }
                K::Many(l) => {
                    for i in l {
                        for r in i.all() {
                            yield r;
                        }
                    }
                }
            }
        })()) as Box<dyn Iterator<Item = Option<u8>>>
    }
}
pub trait Int: Sized {
    type Ty: Ty<Self>;
    type Arg: Debug;
    type Id: TryFrom<u32, Error: Debug> + Debug;
    type Id2: Debug + From<Self::Ty>;
}
mod inh {
    pub use super::Ty;
}
pub trait Ty<I: Int<Ty = Self>>: Copy + Into<I::Arg> {
    fn mk(i: &I, n: u32) -> Self;
}
#[derive(Clone, Copy)]
struct MyTy(u32);
#[derive(Debug)]
struct Arg(#[allow(dead_code)] u32);
impl From<MyTy> for Arg {
    fn from(t: MyTy) -> Arg {
        Arg(t.0)
    }
}
struct Cx;
#[derive(Debug)]
struct Id(#[allow(dead_code)] u32);
impl TryFrom<u32> for Id {
    type Error = String;
    fn try_from(n: u32) -> Result<Id, String> {
        if n > 5 { Err("big".into()) } else { Ok(Id(n)) }
    }
}
impl Int for Cx {
    type Ty = MyTy;
    type Arg = Arg;
    type Id = Id;
    type Id2 = Arg;
}
impl Ty<Cx> for MyTy {
    fn mk(_: &Cx, n: u32) -> MyTy {
        MyTy(n)
    }
}
fn f<I: Int>(cx: &I, n: u32) -> (I::Arg, I::Id) {
    use inh::*;
    (Ty::mk(cx, n).into(), n.try_into().unwrap())
}
trait Has<C> {
    fn get(self, c: &C) -> usize;
}
struct Tcx(usize);
struct At {
    t: Tcx,
}
impl std::ops::Deref for At {
    type Target = Tcx;
    fn deref(&self) -> &Tcx {
        &self.t
    }
}
struct Def(usize);
impl<D: Into<Def>> Has<Tcx> for D {
    fn get(self, c: &Tcx) -> usize {
        c.0 + self.into().0
    }
}
struct Li<X>(Vec<X>);
impl<X> std::ops::Deref for Li<X> {
    type Target = [X];
    fn deref(&self) -> &[X] {
        &self.0
    }
}
impl<'a, X: Copy> IntoIterator for &'a Li<X> {
    type Item = X;
    type IntoIter = std::iter::Copied<std::slice::Iter<'a, X>>;
    fn into_iter(self) -> Self::IntoIter {
        self.0.iter().copied()
    }
}
impl<X> Li<X> {
    fn iter(&self) -> <&'_ Li<X> as IntoIterator>::IntoIter
    where
        X: Copy,
    {
        self.into_iter()
    }
}
trait Sh {
    fn sh(&self) -> String;
}
impl Sh for u8 {
    fn sh(&self) -> String {
        self.to_string()
    }
}
impl<X: Sh> Sh for &Li<X> {
    fn sh(&self) -> String {
        let mut s = String::new();
        for x in self.iter() {
            s += &x.sh();
        }
        s
    }
}
fn main() {
    let a = [T { p: Some(1), k: K::One(2) }, T { p: None, k: K::One(3) }];
    let t = T {
        p: Some(9),
        k: K::Many(&a),
    };
    println!("{:?}", t.all().collect::<Vec<_>>());
    println!("{:?}", f(&Cx, 4));
    let at = At { t: Tcx(5) };
    println!("{}", Has::get(Def(3), &at));
    println!("{} {}", (&Li(vec![1u8, 2])).sh(), Li(vec![1, 2]).iter().sum::<i32>());
}
