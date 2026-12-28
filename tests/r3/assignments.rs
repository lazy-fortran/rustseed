#![feature(destructuring_assignment)]
struct D(u8);
impl Drop for D {
    fn drop(&mut self) {
        println!("d{}", self.0);
    }
}
struct S {
    a: D,
    b: D,
    c: D,
}
fn two(a: D, b: D) -> (D, D) {
    (D(a.0 + 10), D(b.0 + 10))
}
fn main() {
    t();
    let mut a = D(1);
    let mut b = D(2);
    (a, b) = two(a, b);
    println!("{} {}", a.0, b.0);
    (a, _) = two(D(5), D(6));
    println!("-- {}", a.0);
    S { a, b, .. } = S {
        a: D(20),
        b: D(21),
        c: D(22),
    };
    println!("-- {} {}", a.0, b.0);
    [a, .., b] = [D(30), D(31), D(32)];
    println!("-- {} {}", a.0, b.0);
    let n;
    let m;
    (n, (m, _)) = (D(40), (D(41), D(42)));
    println!("-- {} {}", n.0, m.0);
}
struct T3(u8, u8);
fn t() {
    let (mut a, mut b, mut v) = (1, 2, vec![1, 2, 3]);
    T3(a, v[1]) = T3(7, 8);
    ((a, _), ..) = ((a + 1, 2), 3, 4);
    (b, v[0]) = (v[0], b);
    println!("{} {} {:?}", a, b, v);
}
