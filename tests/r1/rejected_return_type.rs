mod host;
use host::*;
fn f() -> usize {
    return true;
}
fn main() {
    put_byte(f());
}
