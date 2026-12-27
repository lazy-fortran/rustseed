// aince and ai, ab and bC have the same hash value in first_stage.f90. 9 is the number of the word for
mod host;
use host::*;

const NINE: usize = 9;

fn main() {
    let aince = 97;
    let ai = 98;
    let ab = 99;
    let bC = 100;
    let b = 101;
    put_byte(aince);
    put_byte(ai);
    put_byte(ab);
    put_byte(bC);
    put_byte(b);
    put_byte(48 + NINE);
    put_byte(10);
    stop(0);
}
