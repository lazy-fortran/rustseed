// Functions in the convention of C, called through their addresses and by Linux
#![allow(non_camel_case_types)]
use std::sync::atomic::{AtomicU64, Ordering};

// The compiler does not see what comes back, so it calls through the address
fn hidden<T: Copy>(value: T) -> T {
    unsafe { std::ptr::read_volatile(&value) }
}

#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
struct Large {
    a: u64,
    b: i32,
    c: u8,
    d: [u16; 9],
}
#[repr(C)]
#[derive(Clone, Copy, Debug)]
struct Small {
    a: u32,
    b: u8,
    c: i64,
}

extern "C" fn many(a: i8, b: u16, c: i32, d: u64, e: bool, f: char, g: i16, h: u8, i: i64) -> i32 {
    a as i32 + b as i32 + c + d as i32 + e as i32 + f as i32 + g as i32 - h as i32 + i as i32
}
extern "C" fn mixed(a: f64, b: i32, c: f32, d: u8, e: f64) -> f64 {
    a - b as f64 * c as f64 + d as f64 / e
}
extern "C" fn reals(a: f32, b: f32, c: f32, d: f32, e: f32, f: f32, g: f32, h: f32, i: f32, j: f32) -> f32 {
    a - b + c - d + e - f + g - h + i * 100.0 - j
}
extern "C" fn change(mut by_value: Large, small: Small, n: usize) -> Large {
    by_value.a += small.c as u64;
    by_value.b -= small.a as i32;
    by_value.c = small.b;
    by_value.d[n] = 77;
    by_value
}
extern "C" fn small(n: i64, of: &Small) -> Small {
    Small { a: of.a + 1, b: of.b - 1, c: of.c * n }
}
// five whole arguments, then a struct of two words: it finds only one register, so all of it is on the stack
extern "C" fn behind(a: u64, b: u64, c: u64, d: u64, e: u64, s: Small, f: u64) -> u64 {
    a + 10 * b + 100 * c + 1000 * d + 10000 * e + 100000 * s.c as u64 + 1000000 * f
}
extern "C" fn negative(n: i32) -> i32 {
    -n
}
extern "C" fn through(f: extern "C" fn(i32) -> i32, n: i32) -> i32 {
    f(f(n) - 1)
}

type mixed_type = extern "C" fn(f64, i32, f32, u8, f64) -> f64;
type reals_type = extern "C" fn(f32, f32, f32, f32, f32, f32, f32, f32, f32, f32) -> f32;
type small_type = extern "C" fn(i64, &Small) -> Small;
type behind_type = extern "C" fn(u64, u64, u64, u64, u64, Small, u64) -> u64;
type through_type = extern "C" fn(extern "C" fn(i32) -> i32, i32) -> i32;

struct Table {
    many: extern "C" fn(i8, u16, i32, u64, bool, char, i16, u8, i64) -> i32,
    change: Option<extern "C" fn(Large, Small, usize) -> Large>,
}
static TABLE: Table = Table { many, change: Some(change) };

static SEEN: AtomicU64 = AtomicU64::new(0);
extern "C" fn arrived(signal: i32) {
    SEEN.fetch_add(100 + signal as u64, Ordering::SeqCst);
}
unsafe extern "C" {
    fn signal(number: i32, function: extern "C" fn(i32)) -> usize;
    fn raise(number: i32) -> i32;
    fn atexit(function: extern "C" fn()) -> i32;
}
extern "C" fn last() {
    println!("last");
}

fn main() {
    println!("{}", (hidden(&TABLE).many)(-3, 65535, -100000, 7, true, 'z', -300, 255, -1));
    println!("{}", hidden(mixed as mixed_type)(2.5, -4, 0.125, 200, 16.0));
    println!("{}", hidden(reals as reals_type)(1.0, 2.0, 4.0, 8.0, 16.0, 32.0, 64.0, 128.0, 2.5, 0.25));
    let large = Large { a: 5, b: -6, c: 7, d: [1, 2, 3, 4, 5, 6, 7, 8, 9] };
    let of = Small { a: 4000000000, b: 200, c: -2 };
    let changed = hidden(&TABLE).change.unwrap()(large, Small { a: 40, ..of }, 8);
    println!("{:?} {:?} {}", changed, large, changed == large);
    println!("{:?}", hidden(small as small_type)(-9, &of));
    println!("{}", hidden(behind as behind_type)(1, 2, 3, 4, 5, Small { a: 0, b: 0, c: 6 }, 7));
    println!("{}", hidden(through as through_type)(negative, 41));
    unsafe {
        signal(10, arrived);
        raise(10);
        atexit(last);
    }
    println!("{}", SEEN.load(Ordering::SeqCst));
}
