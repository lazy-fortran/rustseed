// Input files, names, messages
use crate::*;

pub const MAX_SOURCE: usize = 400000000;
const MAX_FILES: usize = 20000;
const MAX_LINES: usize = 20000000;
const MAX_NAMES: usize = 2000000;
const MAX_NAME_BYTES: usize = 60000000;
const NAME_HASHES: usize = 4194304;

pub static SOURCE: Bytes<MAX_SOURCE> = Bytes::new();
pub static SOURCE_END: Number = Number::new();
pub static FILES: Number = Number::new();
pub static F_NAME: Table<MAX_FILES> = Table::new(); // an interned name
pub static F_START: Table<MAX_FILES> = Table::new();
pub static F_END: Table<MAX_FILES> = Table::new();
static FILE_OF: Table<MAX_NAMES> = Table::new();

pub static NAMES: Number = Number::new();
pub static NAME_START: Table<MAX_NAMES> = Table::new();
pub static NAME_LENGTH: Table<MAX_NAMES> = Table::new();
pub static NAME_BYTES: Bytes<MAX_NAME_BYTES> = Bytes::new();
static NAME_END: Number = Number::new();
static NAME_NEXT: Table<MAX_NAMES> = Table::new();
static NAME_HASH: Table<NAME_HASHES> = Table::new();

pub fn say(s: &[u8]) {
    for i in 0..s.len() {
        put_error_byte(s[i] as usize);
    }
}

pub fn say_number(n: usize) {
    if n > 9 {
        say_number(n / 10);
    }
    put_error_byte(48 + n % 10);
}

pub fn say_name(name: usize) {
    for i in 0..NAME_LENGTH.at(name) {
        put_error_byte(NAME_BYTES.at(NAME_START.at(name) + i) as usize);
    }
}

pub fn limit(n: usize, most: usize) {
    if n >= most {
        say(b"program too large\n");
        stop(1);
    }
}

// ------ Names. A new name is written behind the last one, then compared with the known ones

pub fn name_byte(c: u8) {
    NAME_BYTES.put(NAME_END.next(), c);
}

pub fn name_text(s: &[u8]) {
    for i in 0..s.len() {
        name_byte(s[i]);
    }
}

pub fn name_number(n: usize) {
    if n > 9 {
        name_number(n / 10);
    }
    name_byte((48 + n % 10) as u8);
}

pub fn name_name(name: usize) {
    for i in 0..NAME_LENGTH.at(name) {
        name_byte(NAME_BYTES.at(NAME_START.at(name) + i));
    }
}

fn same_bytes(a: usize, b: usize, length: usize) -> bool {
    for i in 0..length {
        if NAME_BYTES.at(a + i) != NAME_BYTES.at(b + i) {
            return false;
        }
    }
    true
}

// Of the bytes written since the last name
pub fn name_done() -> usize {
    if NAMES.get() == 0 {
        NAMES.set(1);
    }
    let last = NAMES.get() - 1;
    let start = NAME_START.at(last) + NAME_LENGTH.at(last);
    let length = NAME_END.get() - start;
    let mut h = 5381;
    for i in 0..length {
        h = (h * 33 + NAME_BYTES.at(start + i) as usize) & 4294967295;
    }
    h = (h + h / 65536) % NAME_HASHES;
    let mut name = NAME_HASH.at(h);
    while name != 0 {
        if NAME_LENGTH.at(name) == length && same_bytes(NAME_START.at(name), start, length) {
            NAME_END.set(start);
            return name;
        }
        name = NAME_NEXT.at(name);
    }
    name = NAMES.next();
    limit(name, MAX_NAMES);
    NAME_START.put(name, start);
    NAME_LENGTH.put(name, length);
    NAME_NEXT.put(name, NAME_HASH.at(h));
    NAME_HASH.put(h, name);
    name
}

pub fn intern(s: &[u8]) -> usize {
    name_text(s);
    name_done()
}

pub fn is_name(name: usize, s: &[u8]) -> bool {
    if NAME_LENGTH.at(name) != s.len() {
        return false;
    }
    for i in 0..s.len() {
        if NAME_BYTES.at(NAME_START.at(name) + i) != s[i] {
            return false;
        }
    }
    true
}

pub fn starts_with(name: usize, s: &[u8]) -> bool {
    if NAME_LENGTH.at(name) < s.len() {
        return false;
    }
    for i in 0..s.len() {
        if NAME_BYTES.at(NAME_START.at(name) + i) != s[i] {
            return false;
        }
    }
    true
}

// ------ Input: a tar archive

pub fn find_file(name: usize) -> usize {
    FILE_OF.at(name)
}

fn header_number(block: &[u8], first: usize, count: usize) -> usize {
    let mut n = 0;
    for i in first..first + count {
        if block[i] >= b'0' && block[i] <= b'7' {
            n = n * 8 + block[i] as usize - 48;
        }
    }
    n
}

fn header_name(block: &[u8], first: usize, most: usize) {
    let mut i = first;
    while i < first + most && block[i] != 0 {
        name_byte(block[i]);
        i += 1;
    }
}

fn read_block(block: &mut [u8]) -> bool {
    for i in 0..512 {
        let byte = get_byte();
        if byte < 0 {
            return false;
        }
        block[i] = byte as u8;
    }
    true
}

pub fn read_archive() {
    let mut block = [0u8; 512];
    let mut long = 0;
    while read_block(&mut block) && block[0] != 0 {
        let size = header_number(&block, 124, 12);
        let kind = block[156];
        let start = SOURCE_END.get();
        limit(start + size, MAX_SOURCE);
        if long == 0 {
            if block[345] != 0 {
                header_name(&block, 345, 155);
                name_byte(b'/');
            }
            header_name(&block, 0, 100);
            long = name_done();
        }
        for i in 0..(size + 511) / 512 * 512 {
            let byte = get_byte();
            if i < size {
                SOURCE.put(start + i, byte as u8);
            }
        }
        if kind == b'L' {
            // the name of the next file, ends with 0
            for i in 0..size - 1 {
                name_byte(SOURCE.at(start + i));
            }
            long = name_done();
        } else {
            if kind == b'0' {
                let file = FILES.next() + 1;
                limit(file, MAX_FILES);
                F_NAME.put(file, long);
                F_START.put(file, start);
                F_END.put(file, start + size);
                FILE_OF.put(long, file);
                SOURCE_END.set(start + size);
            }
            long = 0;
        }
    }
}

// ------ Output: a tar archive of C files, built in memory one file after the other

const MAX_OUTPUT: usize = 200000000;
static OUT: Bytes<MAX_OUTPUT> = Bytes::new();
pub static OUT_END: Number = Number::new();

pub fn out_byte(c: u8) {
    OUT.put(OUT_END.next(), c);
}

pub fn out(s: &[u8]) {
    for i in 0..s.len() {
        out_byte(s[i]);
    }
}

pub fn out_number(n: usize) {
    if n > 9 {
        out_number(n / 10);
    }
    out_byte((48 + n % 10) as u8);
}

pub fn out_name(name: usize) {
    for i in 0..NAME_LENGTH.at(name) {
        out_byte(NAME_BYTES.at(NAME_START.at(name) + i));
    }
}

fn put_octal(n: usize, digits: usize) {
    for i in 0..digits {
        put_byte(48 + (n >> (3 * (digits - 1 - i))) % 8);
    }
}

fn put_zeros(n: usize) {
    for i in 0..n {
        put_byte(0);
    }
}

fn octal_sum(n: usize) -> usize {
    let mut rest = n;
    let mut sum = 0;
    while rest > 0 {
        sum += rest % 8;
        rest = rest / 8;
    }
    sum
}

// Writes what was put out as a file with this name
pub fn out_file(name: usize) {
    let size = OUT_END.get();
    let mut sum = 0;
    for i in 0..NAME_LENGTH.at(name) {
        let c = NAME_BYTES.at(NAME_START.at(name) + i) as usize;
        sum += c;
        put_byte(c);
    }
    put_zeros(100 - NAME_LENGTH.at(name));
    // mode 644, no owner, size, time 0, sum of all bytes, kind 0: 7+7+7+11+11 digits 0 and 8 blanks for the sum
    sum += 43 * 48 + 14 + octal_sum(size) + 8 * 32 + 48;
    put_octal(420, 7);
    put_byte(0);
    put_octal(0, 7);
    put_byte(0);
    put_octal(0, 7);
    put_byte(0);
    put_octal(size, 11);
    put_byte(0);
    put_octal(0, 11);
    put_byte(0);
    put_octal(sum, 6);
    put_byte(0);
    put_byte(32);
    put_byte(48);
    put_zeros(355);
    for i in 0..size {
        put_byte(OUT.at(i) as usize);
    }
    put_zeros((512 - size % 512) % 512);
    OUT_END.set(0);
}
