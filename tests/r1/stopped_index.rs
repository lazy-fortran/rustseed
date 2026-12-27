mod host;
use host::*;
struct S {
    n: usize,
    a: [usize; 3],
}
fn main() {
    let mut s = S { n: 0, a: [0; 3] };
    s.n = 3;
    put_byte(s.a[s.n]);
}
