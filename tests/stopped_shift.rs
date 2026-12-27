mod host;
use host::*;

fn main() {
    let a: i64 = get_byte() + 65;
    put_byte((1000 >> a) as usize);
}
