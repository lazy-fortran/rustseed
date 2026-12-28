#![feature(trait_alias)]
use std::ops::Deref;
trait Types {
    type Value: Copy + PartialEq + std::fmt::Debug;
    type Type;
}
trait Const: Types {
    fn num(&self, n: u32) -> Self::Value;
}
trait Misc<'t>: Types {
    fn ty(&self) -> Self::Type;
}
trait Cg<'t> = Const + Misc<'t>;
trait Dbg<'t>: Types {
    fn d(&self, v: Self::Value);
}
trait Bm<'a, 't>: Sized + Deref<Target = Self::Cx> + Dbg<'t> {
    type Cx: Cg<'t, Value = Self::Value, Type = Self::Type>;
    fn cx(&self) -> &Self::Cx;
    fn add(&mut self, a: Self::Value, b: Self::Value) -> Self::Value;
    fn twice(&mut self, a: Self::Value) -> Self::Value {
        let z = self.num(0);
        let b = self.add(a, z);
        self.add(b, a)
    }
}
#[derive(Clone, Copy)]
struct Op<V> {
    v: V,
}
impl<'a, 't, V: Copy> Op<V> {
    fn new<Bx: Bm<'a, 't, Value = V>>(bx: &mut Bx, n: u32) -> Self {
        let v = bx.cx().num(n);
        Op { v }
    }
    fn imm(self) -> V {
        self.v
    }
}
fn run<'a, 't, Bx: Bm<'a, 't>>(bx: &mut Bx) -> Bx::Value {
    let one = bx.cx().num(1);
    let o = Op::new(bx, 5);
    let s = bx.add(o.imm(), one);
    let mut l = vec![s];
    l.push(bx.num(7));
    bx.d(l[1]);
    bx.twice(s)
}
struct C;
struct B<'a>(&'a C);
impl Types for C {
    type Value = u64;
    type Type = u8;
}
impl Const for C {
    fn num(&self, n: u32) -> u64 {
        n as u64
    }
}
impl<'t> Misc<'t> for C {
    fn ty(&self) -> u8 {
        1
    }
}
impl<'a> Types for B<'a> {
    type Value = <C as Types>::Value;
    type Type = <C as Types>::Type;
}
impl<'a> Deref for B<'a> {
    type Target = C;
    fn deref(&self) -> &C {
        self.0
    }
}
impl<'a, 't> Dbg<'t> for B<'a> {
    fn d(&self, v: u64) {
        println!("d{v}");
    }
}
impl<'a, 't> Bm<'a, 't> for B<'a> {
    type Cx = C;
    fn cx(&self) -> &C {
        self.0
    }
    fn add(&mut self, a: u64, b: u64) -> u64 {
        a + b
    }
}
fn main() {
    let c = C;
    println!("{:?}", run(&mut B(&c)));
    println!("{}", c.ty());
}
