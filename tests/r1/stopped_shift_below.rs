mod host;
use host::*;
fn main() {
    let n = get_byte();
    put_byte((1 >> n) as usize);
}
