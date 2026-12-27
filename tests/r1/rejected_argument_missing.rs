mod host;
use host::*;
fn f(n: usize, m: usize) {
    put_byte(n + m);
}
fn main() {
    f(1);
}
