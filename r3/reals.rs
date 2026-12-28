// Numbers of 128 bits and real numbers as bits, computed with whole numbers of 64 bits
use crate::*;

// ------ 128 bits: the high half of a result is in HIGH

pub static HIGH: Number = Number::new();

// How many binary digits a number has
fn digits_in(n: usize) -> usize {
    let mut count = 0;
    while count < 64 && n >> count != 0 {
        count += 1;
    }
    count
}

pub fn multiply(a: usize, b: usize) -> usize {
    let low = 4294967295;
    let p = (a & low) * (b & low);
    let q = (a >> 32) * (b & low);
    let r = (a & low) * (b >> 32);
    let middle = (p >> 32) + (q & low) + (r & low);
    HIGH.set((a >> 32) * (b >> 32) + (q >> 32) + (r >> 32) + (middle >> 32));
    (p & low) | (middle << 32)
}

pub fn shift_left(low: usize, high: usize, n: usize) -> usize {
    if n == 0 {
        HIGH.set(high);
        return low;
    }
    if n >= 64 {
        if n >= 128 {
            HIGH.set(0);
        } else {
            HIGH.set(low << (n - 64));
        }
        return 0;
    }
    HIGH.set(high << n | low >> (64 - n));
    low << n
}

pub fn shift_right(low: usize, high: usize, n: usize) -> usize {
    if n == 0 {
        HIGH.set(high);
        return low;
    }
    if n >= 64 {
        HIGH.set(0);
        if n >= 128 {
            return 0;
        }
        return high >> (n - 64);
    }
    HIGH.set(high >> n);
    low >> n | high << (64 - n)
}

pub fn less(low: usize, high: usize, other_low: usize, other_high: usize) -> bool {
    high < other_high || high == other_high && low < other_low
}

pub static REST_LOW: Number = Number::new();
pub static REST_HIGH: Number = Number::new();

// a / b, the rest is in REST
pub fn divide(low: usize, high: usize, by_low: usize, by_high: usize) -> usize {
    let mut rest_low = 0;
    let mut rest_high = 0;
    let mut result_low = 0;
    let mut result_high = 0;
    for i in 0..128 {
        let bit = 127 - i;
        let mut next = 0;
        if bit >= 64 {
            next = high >> (bit - 64) & 1;
        } else {
            next = low >> bit & 1;
        }
        let over = rest_high >> 63;
        rest_high = rest_high << 1 | rest_low >> 63;
        rest_low = rest_low << 1 | next;
        if over != 0 || !less(rest_low, rest_high, by_low, by_high) {
            let borrow = (rest_low < by_low) as usize;
            rest_low = rest_low.wrapping_sub(by_low);
            rest_high = rest_high.wrapping_sub(by_high).wrapping_sub(borrow);
            if bit >= 64 {
                result_high |= 1 << (bit - 64);
            } else {
                result_low |= 1 << bit;
            }
        }
    }
    REST_LOW.set(rest_low);
    REST_HIGH.set(rest_high);
    HIGH.set(result_high);
    result_low
}

// ------ Real numbers: sign, and m * 2^e with the top bit of m set

fn part_bits(t: usize) -> usize {
    // bits of the fraction
    if t == Y_F32 {
        return 23;
    }
    52
}

fn middle_of(t: usize) -> usize {
    if t == Y_F32 {
        return 127;
    }
    1023
}

fn sign_of(bits: usize, t: usize) -> usize {
    if t == Y_F32 {
        return bits >> 31 & 1;
    }
    bits >> 63
}

const BIAS: usize = 100000; // exponents are kept as whole numbers above 0

// The bits of the real number m * 2^(e - BIAS), rounded to the nearest one. more: there is something behind m
pub fn pack(sign: usize, m: usize, e: usize, more: bool, t: usize) -> usize {
    let fraction = part_bits(t);
    let middle = middle_of(t);
    let top = sign << (fraction + digits_in((middle + 1) & !middle));
    if m == 0 {
        return top;
    }
    let mut value = m;
    let mut at = e;
    while value >> 63 == 0 {
        value = value << 1;
        at -= 1;
    }
    // value * 2^(at - BIAS) with 64 bits: the exponent of the first bit is at + 63
    let mut exponent = at + 63 + middle;
    let mut cut = 63 - fraction;
    if exponent <= BIAS {
        // too small for a full number
        cut += BIAS + 1 - exponent;
        exponent = BIAS;
    }
    exponent -= BIAS;
    if exponent > 2 * middle {
        return top | (2 * middle + 1) << fraction;
    }
    if cut > 64 {
        return top;
    }
    let mut kept = 0;
    let mut rest = value;
    let mut half = 1 << 63;
    if cut < 64 {
        kept = value >> cut;
        rest = value & ((1 << cut) - 1);
        half = 1 << (cut - 1);
    }
    if rest > half || rest == half && (more || kept & 1 != 0) {
        kept += 1;
    }
    if exponent == 0 {
        return top | kept; // a carry gives the least full number by itself
    }
    // the first bit of kept adds one to the exponent
    (top | (exponent - 1) << fraction) + kept
}

static R_FRACTION: Number = Number::new();
static R_EXPONENT: Number = Number::new();
const IS_FINITE: usize = 0;
const IS_INFINITE: usize = 1;
const IS_NO_NUMBER: usize = 2;

fn unpack(bits: usize, t: usize) -> usize {
    let fraction = part_bits(t);
    let middle = middle_of(t);
    let e = bits >> fraction & (2 * middle + 1);
    let m = bits & ((1 << fraction) - 1);
    if e == 2 * middle + 1 {
        if m != 0 {
            return IS_NO_NUMBER;
        }
        return IS_INFINITE;
    }
    if e == 0 {
        R_FRACTION.set(m);
        R_EXPONENT.set(BIAS + 1 - middle - fraction);
    } else {
        R_FRACTION.set(m | 1 << fraction);
        R_EXPONENT.set(BIAS + e - middle - fraction);
    }
    IS_FINITE
}

fn no_number(t: usize) -> usize {
    if t == Y_F32 {
        return 2143289344;
    }
    9221120237041090560
}

fn infinite(sign: usize, t: usize) -> usize {
    pack(sign, 1, BIAS + 5000, false, t)
}

fn normal_fraction() {
    while R_FRACTION.get() != 0 && R_FRACTION.get() >> 63 == 0 {
        R_FRACTION.set(R_FRACTION.get() << 1);
        R_EXPONENT.set(R_EXPONENT.get() - 1);
    }
}

pub fn negate_real(a: usize, t: usize) -> usize {
    if t == Y_F32 {
        return a ^ 1 << 31;
    }
    a ^ 1 << 63
}

pub fn add_real(a: usize, b: usize, t: usize) -> usize {
    let k = unpack(a, t);
    let mut m = R_FRACTION.get();
    let mut e = R_EXPONENT.get();
    let l = unpack(b, t);
    let mut n = R_FRACTION.get();
    let mut g = R_EXPONENT.get();
    let mut s = sign_of(a, t);
    let mut r = sign_of(b, t);
    if k == IS_NO_NUMBER || l == IS_NO_NUMBER || k == IS_INFINITE && l == IS_INFINITE && s != r {
        return no_number(t);
    }
    if k == IS_INFINITE {
        return a;
    }
    if l == IS_INFINITE {
        return b;
    }
    if m == 0 && n == 0 {
        return pack(s & r, 0, BIAS, false, t);
    }
    if e < g || m == 0 {
        let x = m;
        m = n;
        n = x;
        let y = e;
        e = g;
        g = y;
        let z = s;
        s = r;
        r = z;
    }
    // m keeps ten bits below, then the smaller one moves to the same exponent
    m = m << 10;
    n = n << 10;
    let distance = e - g;
    let mut more = false;
    if n != 0 && distance > 0 {
        let mut shift = distance;
        // m may have room above
        while shift > 0 && m >> 62 == 0 && m != 0 {
            m = m << 1;
            e -= 1;
            shift -= 1;
        }
        if shift >= 64 {
            more = true;
            n = 0;
        } else if shift > 0 {
            more = n & ((1 << shift) - 1) != 0;
            n = n >> shift;
        }
    }
    if s == r {
        return pack(s, m + n, e - 10, more, t);
    }
    if more {
        n += 1;
    }
    if m == n && !more {
        return pack(0, 0, BIAS, false, t);
    }
    if m >= n {
        return pack(s, m - n, e - 10, more, t);
    }
    pack(r, n - m, e - 10, false, t)
}

pub fn multiply_real(a: usize, b: usize, t: usize) -> usize {
    let sign = sign_of(a, t) ^ sign_of(b, t);
    let k = unpack(a, t);
    let m = R_FRACTION.get();
    let e = R_EXPONENT.get();
    let l = unpack(b, t);
    let n = R_FRACTION.get();
    if k == IS_NO_NUMBER || l == IS_NO_NUMBER || k == IS_INFINITE && l == IS_FINITE && n == 0 || l == IS_INFINITE && k == IS_FINITE && m == 0 {
        return no_number(t);
    }
    if k == IS_INFINITE || l == IS_INFINITE {
        return infinite(sign, t);
    }
    let low = multiply(m, n);
    let high = HIGH.get();
    let exponent = e + R_EXPONENT.get() - BIAS;
    if high == 0 {
        return pack(sign, low, exponent, false, t);
    }
    let shift = digits_in(high);
    let more = low & (!0 >> (64 - shift)) != 0;
    pack(sign, shift_right(low, high, shift), exponent + shift, more, t)
}

pub fn divide_real(a: usize, b: usize, t: usize) -> usize {
    let sign = sign_of(a, t) ^ sign_of(b, t);
    let k = unpack(a, t);
    normal_fraction();
    let m = R_FRACTION.get();
    let e = R_EXPONENT.get();
    let l = unpack(b, t);
    normal_fraction();
    let n = R_FRACTION.get();
    if k == IS_NO_NUMBER || l == IS_NO_NUMBER || k == IS_INFINITE && l == IS_INFINITE || k == IS_FINITE && l == IS_FINITE && m == 0 && n == 0 {
        return no_number(t);
    }
    if k == IS_INFINITE || l == IS_FINITE && n == 0 {
        return infinite(sign, t);
    }
    if l == IS_INFINITE || m == 0 {
        return pack(sign, 0, BIAS, false, t);
    }
    // m * 2^63 / n lies between 2^62 and 2^64
    let low = shift_left(m, 0, 63);
    let q = divide(low, HIGH.get(), n, 0);
    let more = REST_LOW.get() | REST_HIGH.get() != 0;
    pack(sign, q, e + BIAS - R_EXPONENT.get() - 63, more, t)
}

// The remainder is exact: that of m * 2^i is found by doubling i times
pub fn rest_real(a: usize, b: usize, t: usize) -> usize {
    let sign = sign_of(a, t);
    let k = unpack(a, t);
    normal_fraction();
    let mut m = R_FRACTION.get();
    let e = R_EXPONENT.get();
    let l = unpack(b, t);
    normal_fraction();
    let n = R_FRACTION.get();
    if k != IS_FINITE || l == IS_NO_NUMBER || l == IS_FINITE && n == 0 {
        return no_number(t);
    }
    if l == IS_INFINITE || m == 0 || e < R_EXPONENT.get() {
        return a;
    }
    if m >= n {
        m = m - n;
    }
    for i in R_EXPONENT.get()..e {
        if m >= n - m {
            m = m - (n - m);
        } else {
            m = m + m;
        }
    }
    pack(sign, m, R_EXPONENT.get(), false, t)
}

// 0 less, 1 equal, 2 greater, 3 neither
pub fn compare_real(a: usize, b: usize, t: usize) -> usize {
    if unpack(a, t) == IS_NO_NUMBER || unpack(b, t) == IS_NO_NUMBER {
        return 3;
    }
    let s = sign_of(a, t);
    let r = sign_of(b, t);
    let x = a & !(s << (8 * size_of(t) - 1));
    let y = b & !(r << (8 * size_of(t) - 1));
    if x == y && (s == r || x == 0) {
        return 1;
    }
    if s != r {
        return 2 * r;
    }
    if (x < y) == (s == 0) {
        return 0;
    }
    2
}

// A whole number as real number
pub fn real_from(low: usize, high: usize, sign: usize, t: usize) -> usize {
    if high == 0 {
        return pack(sign, low, BIAS, false, t);
    }
    let shift = digits_in(high);
    let more = low & (!0 >> (64 - shift)) != 0;
    pack(sign, shift_right(low, high, shift), BIAS + shift, more, t)
}

pub fn other_real(a: usize, from: usize, t: usize) -> usize {
    let k = unpack(a, from);
    if k == IS_NO_NUMBER {
        return no_number(t);
    }
    if k == IS_INFINITE {
        return infinite(sign_of(a, from), t);
    }
    pack(sign_of(a, from), R_FRACTION.get(), R_EXPONENT.get(), false, t)
}

// The whole part of a real number, at most the given bits. Too large ones give the greatest number
pub fn whole_from(a: usize, from: usize, bits: usize, signed: bool) -> usize {
    HIGH.set(0);
    let k = unpack(a, from);
    let sign = sign_of(a, from);
    if k == IS_NO_NUMBER {
        return 0;
    }
    let mut own = bits;
    if signed {
        own -= 1;
    }
    if sign == 1 && !signed {
        return 0;
    }
    let mut low = R_FRACTION.get();
    let mut high = 0;
    let e = R_EXPONENT.get();
    let mut large = k == IS_INFINITE;
    if !large && low != 0 {
        let length = digits_in(low);
        if e + length > BIAS + own {
            large = true;
        } else if e >= BIAS {
            low = shift_left(low, 0, e - BIAS);
            high = HIGH.get();
        } else if BIAS - e >= 64 {
            low = 0;
        } else {
            low = low >> (BIAS - e);
        }
    }
    if large {
        if own >= 64 {
            low = !0;
            high = 0;
            if own > 64 {
                high = !0 >> (128 - own);
            }
        } else {
            low = (1 << own) - 1;
            high = 0;
        }
        if sign == 1 {
            // one more on this side
            high = high + (low == !0) as usize;
            low = low.wrapping_add(1);
        }
    }
    if sign == 1 {
        let borrow = (low != 0) as usize;
        low = 0usize.wrapping_sub(low);
        high = 0usize.wrapping_sub(high).wrapping_sub(borrow);
    }
    HIGH.set(high);
    low
}

// ------ Real numbers from text

const MAX_PARTS: usize = 4000;
static PART: Wide<MAX_PARTS> = Wide::new(); // 32 bits each, the lowest first
static PART_COUNT: Number = Number::new();

fn times_plus(by: usize, plus: usize) {
    let mut carry = plus;
    for i in 0..PART_COUNT.get() {
        let n = PART.at(i) * by + carry;
        PART.put(i, n & 4294967295);
        carry = n >> 32;
    }
    if carry != 0 {
        limit(PART_COUNT.get(), MAX_PARTS);
        PART.put(PART_COUNT.next(), carry);
    }
}

fn part_divided(by: usize) -> usize {
    let mut rest = 0;
    let mut i = PART_COUNT.get();
    while i > 0 {
        i -= 1;
        let n = rest << 32 | PART.at(i);
        PART.put(i, n / by);
        rest = n % by;
    }
    while PART_COUNT.get() > 0 && PART.at(PART_COUNT.get() - 1) == 0 {
        PART_COUNT.set(PART_COUNT.get() - 1);
    }
    rest
}

pub fn real_bits(name: usize, t: usize) -> usize {
    PART_COUNT.set(0);
    let start = NAME_START.at(name);
    let end = start + NAME_LENGTH.at(name);
    let mut at = start;
    let mut behind = 0; // digits behind the point
    let mut point = false;
    while at < end {
        let c = NAME_BYTES.at(at);
        if c >= b'0' && c <= b'9' {
            times_plus(10, (c - b'0') as usize);
            if point {
                behind += 1;
            }
        } else if c == b'.' {
            point = true;
        } else if c != b'_' {
            break;
        }
        at += 1;
    }
    let mut ten = 0;
    let mut minus = false;
    if at < end && (NAME_BYTES.at(at) == b'e' || NAME_BYTES.at(at) == b'E') {
        at += 1;
        while at < end {
            let c = NAME_BYTES.at(at);
            if c == b'-' {
                minus = true;
            } else if c >= b'0' && c <= b'9' {
                ten = ten * 10 + (c - b'0') as usize;
            } else if c != b'+' && c != b'_' {
                break;
            }
            at += 1;
        }
    }
    let mut up = 0;
    let mut down = behind;
    if minus {
        down += ten;
    } else {
        up = ten;
    }
    if up > down {
        up -= down;
        down = 0;
    } else {
        down -= up;
        up = 0;
    }
    for _i in 0..up {
        times_plus(10, 0);
    }
    let mut e = BIAS;
    let mut more = false;
    if down > 0 {
        let shift = (4 * down + 95) / 32;
        for _i in 0..shift {
            let n = PART_COUNT.get();
            limit(n, MAX_PARTS);
            let mut i = n;
            while i > 0 {
                PART.put(i, PART.at(i - 1));
                i -= 1;
            }
            PART.put(0, 0);
            if n > 0 {
                PART_COUNT.set(n + 1);
            }
        }
        e -= 32 * shift;
        for _i in 0..down {
            if part_divided(10) != 0 {
                more = true;
            }
        }
    }
    let n = PART_COUNT.get();
    if n == 0 {
        return 0;
    }
    // the highest 64 bits
    let mut low = PART.at(n - 1);
    let mut i = n - 1;
    if i > 0 {
        i -= 1;
        low = low << 32 | PART.at(i);
        while i > 0 && low >> 63 == 0 {
            // bit by bit from the next part
            let next = PART.at(i - 1);
            let room = 64 - digits_in(low);
            low = low << room | next >> (32 - room);
            more = more || next & ((1 << (32 - room)) - 1) != 0;
            e += 32 * (i - 1) + 32 - room;
            i -= 1;
            while i > 0 {
                i -= 1;
                more = more || PART.at(i) != 0;
            }
            return pack(0, low, e, more, t);
        }
    }
    e += 32 * i;
    while i > 0 {
        i -= 1;
        more = more || PART.at(i) != 0;
    }
    pack(0, low, e, more, t)
}
