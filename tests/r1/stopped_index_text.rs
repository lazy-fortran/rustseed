mod host;
use host::*;
fn f(s: &[u8]) {
    put_byte(s[s.len()] as usize);
}
fn main() {
    f(b"abc");
}
