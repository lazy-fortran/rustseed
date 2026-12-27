mod host;
use host::*;
fn f() -> usize {
    true
}
fn main() {
    put_byte(f());
}
