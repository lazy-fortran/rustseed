// Everything that R1 knows. The expected output comes from rustc.
mod host;
use host::*;

const ROWS: usize = 3;
const COLUMNS: usize = 4;
const SAME: usize = ROWS;
const LETTER: usize = 97;

struct All {
    table: [i64; 12],
    letters: [u8; ROWS],
    marks: [bool; 2],
    count: usize,
    last: i64,
    ready: bool,
}

fn out(s: &[u8]) {
    for i in 0..s.len() {
        put_byte(s[i] as usize);
    }
}

fn out_number(n: i64) {
    if n < 0 {
        out(b"-");
        out_number(-n);
        return;
    }
    if n > 9 {
        out_number(n / 10);
    }
    put_byte((48 + n % 10) as usize);
}

fn show(what: &[u8], n: i64) {
    out(what);
    out(b" ");
    out_number(n);
    put_byte(10);
}

fn down(mut n: i64) -> i64 {
    while n > 9 {
        n -= 9;
    }
    n
}

fn truth(b: bool) {
    if b {
        out(b"true\n");
    } else {
        out(b"false\n");
    }
}

fn is_even(n: usize) -> bool { // used by is_odd before it
    if n == 0 {
        return true;
    }
    is_odd(n - 1)
}

fn is_odd(n: usize) -> bool {
    if n == 0 {
        return false;
    }
    is_even(n - 1)
}

fn note(all: &mut All, result: bool) -> bool {
    all.count += 1;
    result
}

fn mixed(a: usize, s: &[u8], yes: bool, all: &All, t: &[u8], b: usize) -> usize {
    if yes {
        return a * 1000 + s.len() * 100 + t[1] as usize - LETTER + b + all.count;
    } else if s.len() > t.len() {
        1
    } else {
        2
    }
}

fn find(s: &[u8], c: u8) -> i64 {
    for i in 0..s.len() {
        if s[i] == c {
            return i as i64;
        }
    }
    -1
}

fn pass(s: &[u8], c: u8) -> i64 {
    find(s, c)
}

fn chosen(n: usize) -> i64 {
    match n {
        0 => 10,
        ROWS | COLUMNS => {
            if n == ROWS {
                return 30;
            }
            40
        }
        5 => return 50,
        _ => -1,
    }
}

fn operators(a: i64, b: i64) {
    show(b"sum", a + b);
    show(b"difference", a - b);
    show(b"product", a * b);
    show(b"quotient", a / b);
    show(b"remainder", a % b);
    show(b"and", a & b);
    show(b"left", a << 3);
    show(b"right", a >> 1);
    truth(a == b);
    truth(a != b);
    truth(a < b);
    truth(a <= b);
    truth(a > b);
    truth(a >= b);
}

fn loops(all: &mut All) {
    let mut n = 0;
    while n < 20 {
        n += 1;
        if n == 3 {
            continue;
        }
        for k in n..20 {
            if k == n + 2 {
                break;
            }
            if k == 7 {
                continue;
            }
            all.last += k as i64;
        }
        if n == 9 {
            break;
        }
    }
    for i in 0..3 {
        for k in 0..2 {
            all.last += k;
        }
        if i == 1 {
            continue; // of the outer loop
        }
        all.last += 10;
    }
    show(b"loops", all.last * 100 + n as i64);
    for i in 5..5 {
        show(b"wrong", i);
    }
    let mut high = 3;
    for i in high - 1..high + 1 { // both bounds are read once
        high += 5;
        show(b"bounds", i * 100 + high);
    }
}

fn fields(all: &mut All) {
    for r in 0..ROWS {
        for c in 0..COLUMNS {
            all.table[r * COLUMNS + c] = (r * c) as i64;
        }
    }
    let mut sum = 0;
    for i in 0..12 {
        sum += all.table[i];
    }
    show(b"sum of the table", sum);
    all.table[all.table[5] as usize + 1] = 7;
    show(b"index in an index", all.table[all.table[9] as usize + 1]);
    all.table[2] += 5;
    all.table[2] -= -1;
    show(b"changed element", all.table[2]);
    all.letters[1] = (all.count + 456) as u8;
    show(b"letter", all.letters[1] as i64);
    truth(all.ready);
    all.ready = !all.ready;
    truth(all.ready);
    all.marks[1] = 3 < 4;
    truth(all.marks[1] && !all.marks[0]);
    for i in 0..9 {
        match i {
            2 => show(b"two", 2),
            7 | 8 => {}
            4 => {
                all.last = 4;
                show(b"four", all.last);
            }
            _ => all.last = 0,
        }
    }
}

fn main() {
    let mut all = All {
        table: [0; 12],
        letters: [0; ROWS],
        marks: [false; 2],
        count: 0,
        last: 0,
        ready: false,
    };
    operators(17, 5);
    operators(-17, 5);
    operators(5, 5);
    show(b"precedence", 2 + 3 * 4 - 20 / 3 % 4 << 1 + 1);
    show(b"parentheses", (2 + 3) * (4 - 20) / 3);
    show(b"left to right", 100 - 10 - 1);
    show(b"and before comparison", 7 - -3 & 12);
    truth(6 & 3 == 2);
    truth(1 + 1 == 2 && 3 < 2 || !(4 > 5) && 1 << 2 > 3);
    show(b"constants", (SAME * COLUMNS) as i64);
    loops(&mut all);
    fields(&mut all);
    let big = 1 << 40;
    show(b"large", big + 1);
    let same = big;
    show(b"copy", same);
    show(b"byte", (all.count + 300) as u8 as i64);
    let small = 300 + all.count;
    show(b"byte", small as u8 as i64);
    show(b"changed argument", down(30));
    truth(note(&mut all, false) && note(&mut all, true));
    truth(note(&mut all, true) || note(&mut all, false));
    show(b"calls", all.count as i64);
    truth(is_even(10));
    truth(is_odd(10));
    show(b"arguments", mixed(3, b"four", true, &all, b"xyz", 9) as i64);
    show(b"arguments", mixed(3, b"four", false, &all, b"xyz", 9) as i64);
    show(b"arguments", mixed(3, b"", false, &all, b"xyz", 9) as i64);
    show(b"place", pass(b"where is it", b'i'));
    show(b"no place", pass(b"", b'i'));
    for i in 0..7 {
        show(b"match", chosen(i));
    }
    out(b"\"quotes\" and \\ // no comment\n");
    put_byte(b'\'' as usize);
    put_byte(b'\\' as usize);
    put_byte(b'\n' as usize);
    let mut byte = get_byte();
    while byte >= 0 {
        put_byte(byte as usize);
        byte = get_byte();
    }
    stop(0);
}
