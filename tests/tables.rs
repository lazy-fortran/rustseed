// Global tables, texts, lists, numbers without sign: what R3 uses beyond R2
mod host;
use host::*;

pub static SQUARES: Table<LENGTH> = Table::new();
static LETTERS: Bytes<8> = Bytes::new();
static LARGE: Wide<2> = Wide::new();
static COUNT: Number = Number::new();
const LENGTH: usize = 5 + 5; // behind its use
const NAMES: &[u8] = b"zero \
    one ";

fn put_number(n: usize) {
    if n > 9 {
        put_number(n / 10);
    }
    put_byte(48 + n % 10);
}

fn show(n: usize) {
    put_number(n);
    put_byte(32);
}

fn end() -> ! {
    stop(0)
}

fn first_letter(s: &[u8]) -> u8 {
    if s.len() == 0 {
        end();
    }
    s[0]
}

fn main() {
    for i in 0..LENGTH {
        SQUARES.put(COUNT.next(), i * i);
    }
    show(SQUARES.at(9) + COUNT.get());
    SQUARES.put(0, 1 << 32 | 5);
    LARGE.put(1, 1 << 32 | 5);
    show(SQUARES.at(0));
    show(LARGE.at(1));
    LETTERS.put(7, b'c');
    show(LETTERS.at(7) as usize);
    let half: usize = 1 << 63;
    let values: [usize; 6] = [0, 7, half - 1, half, half + 5, !0];
    for i in 0..values.len() {
        for j in 0..values.len() {
            let x = values[i];
            let y = values[j];
            show((x < y) as usize | ((x <= y) as usize) << 1 | ((x > y) as usize) << 2 | ((x >= y) as usize) << 3);
            if x < y {
                put_byte(97);
            }
            if x <= y {
                put_byte(98);
            }
            if x > y {
                put_byte(99);
            }
            if x >= y {
                put_byte(100);
            }
            if y != 0 {
                show(x / y);
                show(x % y);
            }
        }
        put_byte(10);
    }
    let words: [&[u8]; 3] = [b"ab", NAMES, b"\\"];
    let mut word = words[1];
    for i in 0..word.len() {
        put_byte(word[i] as usize);
    }
    word = words[2];
    put_byte(word[0] as usize);
    put_byte(first_letter(words[0]) as usize);
    let small: u8 = 200;
    show((!small ^ 1) as usize);
    show(!small as usize & 0usize.wrapping_sub(2));
    let mut bits = 12;
    bits |= 3;
    bits %= 8;
    show(bits);
    show(BIG - 4_000_000_000 + (BIG + half) % 1000);
    put_byte(10);
    end();
}

const BIG: usize = 4200000000;
