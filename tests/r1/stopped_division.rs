mod host;
use host::*;
fn main() {
    let n = get_byte() + 1;
    put_byte((5 / n) as usize);
}
