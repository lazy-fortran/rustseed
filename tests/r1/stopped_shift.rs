mod host;
use host::*;
fn main() {
    let n = 64;
    put_byte(1 << n);
}
