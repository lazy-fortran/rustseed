mod host;
use host::*;
fn f(n: usize) {
    put_byte(n);
}
fn main() {
    f(1, 2);
}
