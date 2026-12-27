mod host;
use host::*;

const SIZE: usize = 100;

struct Pair {
    number: i64,
    letters: [u8; 4],
}

fn put_number(n: i64) {
    let mut m = n;
    if m < 0 {
        put_byte(45);
        m = -m;
    }
    if m > 9 {
        put_number(m / 10);
    }
    put_byte((48 + m % 10) as usize);
}

fn sum(a: &[i64]) -> i64 {
    let mut s = 0;
    for i in 0..a.len() {
        s += a[i];
    }
    s
}

fn change(p: &mut Pair, letter: u8) {
    p.number += 12;
    p.letters[2] = letter;
}

fn main() {
    let mut line: [u8; 20] = [0; 20];
    let mut numbers: [i64; SIZE] = [0; SIZE];
    let mut pair = Pair { number: 1, letters: [7; 4] };
    let mut length = 0;
    loop {
        let b = get_byte();
        if b < 0 || b == 10 {
            break;
        }
        line[length] = b as u8;
        length += 1;
    }
    for i in 0..length {
        for j in i + 1..length {
            if line[j] < line[i] {
                let before = line[i];
                line[i] = line[j];
                line[j] = before;
            }
        }
    }
    for i in 0..length {
        put_byte(line[i] as usize);
    }
    for i in 0..SIZE {
        numbers[i] = (i * i) as i64 - 50;
    }
    put_byte(32);
    put_number(sum(&numbers));
    put_byte(32);
    put_number(-7 / 2);
    put_number(-7 % 3);
    change(&mut pair, 122);
    put_number(pair.number);
    put_byte(pair.letters[2] as usize);
    match length {
        0 => put_byte(48),
        7 => put_byte(55),
        _ => put_byte(33),
    }
    put_number(3000000000 * 3);
    put_byte(10);
    let small: i64 = -17;
    let mut shift: usize = 0;
    while shift < 7 {
        put_number(small >> shift);
        put_number(small << shift);
        put_number(1000 >> shift);
        shift += 3;
    }
    put_number(small >> 1);
    put_byte(10);
    stop(0);
}
