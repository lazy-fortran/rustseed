mod host;
use host::*;
struct S {
    n: usize,
    a: [usize; 3],
}
struct T {
}
fn main() {
    let mut t = T { n: 0, a: [0; 3] };
}
