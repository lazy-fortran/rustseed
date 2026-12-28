#![feature(associated_type_defaults)]
use std::marker::PhantomData;
trait QC {
    type Key;
    type Value: Copy;
    fn get(&self) -> Self::Value;
}
struct DC<K, V>(PhantomData<K>, V);
impl<K, V: Copy> QC for DC<K, V> {
    type Key = K;
    type Value = V;
    fn get(&self) -> V {
        self.1
    }
}
struct VC<V>(V);
impl<V: Copy> QC for VC<V> {
    type Key = u8;
    type Value = V;
    fn get(&self) -> V {
        self.0
    }
}
trait QK: Sized {
    type Cache<V> = DC<Self, V>;
}
impl QK for i32 {}
impl QK for (i32, i32) {}
impl QK for u8 {
    type Cache<V> = VC<V>;
}
trait Into2<K> {
    fn into2(self) -> K;
}
impl<K> Into2<K> for K {
    fn into2(self) -> K {
        self
    }
}
struct Q<'t, C: QC>(C, &'t ());
fn at<'t, C>(q: &'t Q<'t, C>, _k: C::Key) -> C::Value
where
    C: QC,
{
    q.0.get()
}
type S<'t> = Q<'t, <i32 as QK>::Cache<u64>>;
struct All<'t> {
    a: S<'t>,
    b: Q<'t, <(i32, i32) as QK>::Cache<&'static str>>,
    c: Q<'t, <u8 as QK>::Cache<char>>,
}
fn a(s: &All, k: impl Into2<i32>) -> u64 {
    at(&s.a, Into2::into2(k))
}
fn main() {
    let u = ();
    let s = All {
        a: Q(DC(PhantomData, 5), &u),
        b: Q(DC(PhantomData, "x"), &u),
        c: Q(VC('c'), &u),
    };
    println!("{} {} {}", a(&s, 3), at(&s.b, Into2::into2((1, 2))), at(&s.c, 1));
}
