use std::ops::{Deref, DerefMut};
pub unsafe trait Array {
    type Item;
    fn size() -> usize;
}
unsafe impl<T> Array for [T; 1] {
    type Item = T;
    fn size() -> usize {
        1
    }
}
unsafe impl<T> Array for [T; 2] {
    type Item = T;
    fn size() -> usize {
        2
    }
}
pub struct Small<A: Array> {
    v: Vec<A::Item>,
}
impl<A: Array> Small<A> {
    fn new() -> Self {
        Small { v: Vec::new() }
    }
    fn push(&mut self, x: A::Item) {
        self.v.push(x)
    }
    fn resize(&mut self, n: usize, x: A::Item)
    where
        A::Item: Clone,
    {
        self.v.resize(n, x)
    }
    fn pop(&mut self) -> Option<A::Item> {
        self.v.pop()
    }
}
impl<A: Array> Deref for Small<A> {
    type Target = [A::Item];
    fn deref(&self) -> &[A::Item] {
        &self.v
    }
}
impl<A: Array> DerefMut for Small<A> {
    fn deref_mut(&mut self) -> &mut [A::Item] {
        &mut self.v
    }
}
fn mul(dst: &mut [u128], a: &[u128]) {
    for i in 0..a.len() {
        dst[i] = a[i] * 3;
    }
}
fn main() {
    let mut s = Small::new();
    let mut p: Small<[u128; 1]> = Small::new();
    p.push(4);
    s.resize(p.len() * 2, 0);
    mul(&mut s, &p);
    while s.last() == Some(&0) {
        s.pop();
    }
    std::mem::swap(&mut p, &mut s);
    println!("{:?} {:?}", &p[..], &s[..]);
}
