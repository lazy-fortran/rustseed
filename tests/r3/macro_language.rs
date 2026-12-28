#![feature(decl_macro, rustc_attrs, macro_metavar_expr)]
#![allow(internal_features)]
#[rustc_macro_transparency = "transparent"]
macro gate($f:ident) {{
    if !cx.$f {
        return args + 1;
    }
}}
struct Cx {
    a: bool,
}
fn t(cx: Cx, args: u32) -> u32 {
    gate!(a);
    args
}
mod hir {
    #[derive(Debug, Clone, Copy)]
    pub enum K {
        A,
        B { x: bool },
    }
}
macro_rules! en { ($ty:ty { $(($($p:tt)*))* }) => { impl N for $ty { fn n(self) -> usize { use $ty::*; match self { $($($p)* => ${index()},)* } } } } }
trait N {
    fn n(self) -> usize;
}
impl N for u8 {
    fn n(self) -> usize {
        0
    }
}
en! { hir::K { (A) (B { x: true }) (B { x: false }) } }
macro_rules! sh { ($t:ty, $e:expr) => { (1 as $t << $e, (3 as $t) < $e, 1 as $t + 1) } }
fn main() {
    println!("{} {}", t(Cx { a: true }, 3), t(Cx { a: false }, 3));
    println!("{} {}", hir::K::A.n(), hir::K::B { x: false }.n());
    println!("{:?}", sh!(u32, 5));
}
