#![feature(type_alias_impl_trait)]
mod h {
    use super::tw;
    pub type G = impl Iterator<Item = u32>;
    pub struct F<O> {
        pub g: G,
        pub v: Vec<O>,
    }
    impl<O: Clone> F<O> {
        #[define_opaque(G)]
        pub fn new() -> F<O> {
            F {
                v: vec![],
                g: (3..).map(tw),
            }
        }
    }
}
fn tw(x: u32) -> u32 {
    x * 2
}
struct U;
trait Di<T> {
    fn s(&self, n: u32) -> T;
}
impl Di<u32> for U {
    fn s(&self, n: u32) -> u32 {
        n
    }
}
impl Di<u64> for U {
    fn s(&self, n: u32) -> u64 {
        n as u64 + 1
    }
}
impl Di<char> for U {
    fn s(&self, _: u32) -> char {
        'x'
    }
}
macro_rules! tu { ($($n:ident)*) => { impl<$($n),*> Di<($($n,)*)> for U where $(U: Di<$n>),* { fn s(&self, n: u32) -> ($($n,)*) { ($(<U as Di<$n>>::s(self, n),)*) } } } }
tu!(A);
tu!(A B);
tu!(A B C);
tu!(A B C D);
tu!(A B C D E);
tu!(A B C D E F);
tu!(A B C D E F G);
tu!(A B C D E F G H);
tu!(A B C D E F G H I);
tu!(A B C D E F G H I J);
fn r<T>(n: u32) -> T
where
    U: Di<T>,
{
    U.s(n)
}
fn main() {
    let mut f = h::F::<u8>::new();
    f.v.push(1);
    println!("{:?} {:?}", f.g.next(), f.g.next());
    let a: u64 = r(3);
    let (b, c): (u32, char) = r(4);
    println!("{a}{b}{c}");
    let z = r::<u64>(1) * 2;
    let q = r(7);
    let w: u32 = q;
    println!("{z}{w}");
}
