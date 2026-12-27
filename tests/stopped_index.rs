mod host;
use host::*;

fn main() {
    let a: [usize; 4] = [1; 4];
    put_byte(a[(get_byte() + 5) as usize]);
}
