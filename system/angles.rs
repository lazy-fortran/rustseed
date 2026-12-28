// Real numbers: angles, roots, functions made of e to the x, the gamma function, and product plus sum with one rounding
use crate::numbers::*;
use crate::processor::sqrt;
use crate::short;

const HALF_PI: Double = Double(1.5707963267948966, 6.123233995736766e-17);
const PI: Double = Double(3.141592653589793, 1.2246467991473532e-16);

fn just(x: f64) -> Double {
    Double(x, 0.0)
}
fn minus(x: Double) -> Double {
    Double(-x.0, -x.1)
}
fn root(x: Double) -> Double {
    if x.0 <= 0.0 {
        return just(0.0);
    }
    let r = unsafe { sqrt(x.0) };
    let rest = x.plus(minus(product(r, r)));
    sum(r, rest.0 / (2.0 * r))
}
fn is_finite(x: f64) -> bool {
    x - x == 0.0
}

// ------ Sine and cosine

// The binary digits of 2/pi behind the point, after 64 zeros
#[rustfmt::skip]
static TWO_BY_PI: [u64; 21] = [
    0,
    0xa2f9836e4e441529, 0xfc2757d1f534ddc0, 0xdb6295993c439041, 0xfe5163abdebbc561, 0xb7246e3a424dd2e0,
    0x06492eea09d1921c, 0xfe1deb1cb129a73e, 0xe88235f52ebb4484, 0xe99c7026b45f7e41, 0x3991d639835339f4,
    0x9c845f8bbdf9283b, 0x1ff897ffde05980f, 0xef2f118b5a0a6d1f, 0x6d367ecf27cb09b7, 0x4f463f669e5fea2d,
    0x7527bac7ebe5f17b, 0x3d0739f78a5292ea, 0x6bfb5fb11f8d5d08, 0x56033046fc7b6bab, 0xf0cfbc209af4361d,
];

// x = n pi/2 + rest with a rest of at most pi/4. Gives the last two bits of n, and the rest
fn quarters(x: f64) -> (usize, Double) {
    let size = fabs(x);
    if size <= 0.785 {
        return (0, just(x));
    }
    // x = digits times 2 to the power, with a power of at least -53
    let digits = size.to_bits() & (POINT - 1) | POINT;
    let power = (size.to_bits() >> 52) as i64 - 1075;
    // 256 digits of 2/pi: those before them give multiples of 4 with this power
    let first = (power + 62) as usize;
    let mut words = [0u64; 4];
    for i in 0..4 {
        let (at, by) = (first / 64 + i, first % 64);
        words[i] = TWO_BY_PI[at] << by;
        if by > 0 && at < 20 {
            words[i] |= TWO_BY_PI[at + 1] >> (64 - by);
        }
    }
    let mut carry = 0u128;
    for i in (0..4).rev() {
        carry += words[i] as u128 * digits as u128;
        words[i] = carry as u64;
        carry >>= 64;
    }
    // n is in the first two bits, the part behind the point in the others
    let mut n = (words[0] >> 62) as usize;
    let mut part = [words[0] << 2 | words[1] >> 62, words[1] << 2 | words[2] >> 62, words[2] << 2 | words[3] >> 62];
    let over = part[0] >> 63 == 1;
    if over {
        n += 1;
        for word in part.iter_mut() {
            *word = !*word;
        }
    }
    let mut rest = just(0.0);
    let mut unit = 1.0 / 4294967296.0;
    for word in part.iter() {
        rest = rest.plus(just((word >> 32) as f64 * unit)).plus(just((word & 0xffffffff) as f64 * unit / 4294967296.0));
        unit /= 18446744073709551616.0;
    }
    let rest = rest.times(HALF_PI);
    if over != (x < 0.0) {
        return (if x < 0.0 { 4 - n & 3 } else { n & 3 }, minus(rest));
    }
    (if x < 0.0 { 4 - n & 3 } else { n & 3 }, rest)
}

// x - x^3/3! + x^5/5! - ... from the first n, or 1 - x^2/2! + x^4/4! - ...
fn series(x: Double, first: f64) -> Double {
    let square = minus(x.times(x));
    let mut result = just(1.0);
    let mut n = first + 26.0;
    while n > first {
        result = result.times(square).over(just(n * (n - 1.0))).plus(just(1.0));
        n -= 2.0;
    }
    result
}

// Sine and cosine
fn both(x: f64) -> (Double, Double) {
    if !is_finite(x) {
        return (just(f64::NAN), just(f64::NAN));
    }
    let (n, rest) = quarters(x);
    let (s, c) = (series(rest, 1.0).times(rest), series(rest, 0.0));
    match n {
        0 => (s, c),
        1 => (c, minus(s)),
        2 => (minus(s), minus(c)),
        _ => (minus(c), s),
    }
}
// Below this size the first term is the result
const TINY: f64 = 1e-9;

#[no_mangle]
pub extern "C" fn sin(x: f64) -> f64 {
    if fabs(x) < TINY { x } else { both(x).0 .0 }
}
#[no_mangle]
pub extern "C" fn cos(x: f64) -> f64 {
    both(x).1 .0
}
#[no_mangle]
pub extern "C" fn tan(x: f64) -> f64 {
    if fabs(x) < TINY {
        return x;
    }
    let (s, c) = both(x);
    s.over(c).0
}

// The angle of the point (x, y), both at least 0 and not both 0. A first value with two right digits is improved by the angle between it
// and the point
fn angle(y: Double, x: Double) -> Double {
    let near = |t: f64| t / (1.0 + 0.28 * t * t);
    let first = if y.0 <= x.0 { near(y.0 / x.0) } else { HALF_PI.0 - near(x.0 / y.0) };
    let (s, c) = both(first);
    let d = y.times(c).plus(minus(x.times(s))).over(x.times(c).plus(y.times(s)));
    let square = d.0 * d.0;
    let less = d.0 * square * (1.0 / 3.0 - square * (1.0 / 5.0 - square * (1.0 / 7.0 - square / 9.0)));
    just(first).plus(d).plus(just(-less))
}

#[no_mangle]
pub extern "C" fn atan(x: f64) -> f64 {
    if fabs(x) < TINY || x != x {
        return x;
    }
    let size = fabs(x);
    with_sign(if size > 1e18 { HALF_PI.0 } else { angle(just(size), just(1.0)).0 }, x)
}
#[no_mangle]
pub extern "C" fn atan2(y: f64, x: f64) -> f64 {
    if x != x || y != y {
        return x + y;
    }
    let (mut a, mut b) = (fabs(y), fabs(x));
    let left = with_sign(1.0, x) < 0.0;
    if a > f64::MAX && b > f64::MAX {
        a = 1.0;
        b = 1.0;
    }
    let result = if a == 0.0 || b > f64::MAX {
        just(0.0)
    } else if b == 0.0 || a > f64::MAX || a / b > 1e40 {
        HALF_PI
    } else if a / b < TINY {
        // the first terms of the series, whole, because the result may be below all normal numbers
        if !left {
            return with_sign(a / b, y);
        }
        just(a / b)
    } else {
        // the angle depends on the quotient only
        let by = f64::from_bits(0x7fe0000000000000 - (if a > b { a } else { b }.to_bits() & 0x7ff << 52));
        angle(just(a * by), just(b * by))
    };
    with_sign(if left { PI.plus(minus(result)).0 } else { result.0 }, y)
}
#[no_mangle]
pub extern "C" fn asin(x: f64) -> f64 {
    let size = fabs(x);
    if size < TINY {
        return x;
    }
    if !(size <= 1.0) {
        return f64::NAN;
    }
    with_sign(angle(just(size), root(sum(1.0, -size).times(sum(1.0, size)))).0, x)
}
#[no_mangle]
pub extern "C" fn acos(x: f64) -> f64 {
    let size = fabs(x);
    if !(size <= 1.0) {
        return f64::NAN;
    }
    let result = angle(root(sum(1.0, -size).times(sum(1.0, size))), just(size));
    if x < 0.0 { PI.plus(minus(result)).0 } else { result.0 }
}

// ------ Functions made of e to the x

// e to the x - 1, for sizes below 700
fn power_less_one(x: f64) -> Double {
    if fabs(x) < 1e-5 {
        let square = product(x, x);
        let third = square.times(just(x)).over(just(6.0));
        return just(x).plus(Double(square.0 / 2.0, square.1 / 2.0)).plus(third).plus(just(square.0 * square.0 / 24.0));
    }
    let (series, power) = power_of_e(just(x));
    let two = f64::from_bits(((power + 1023) as u64) << 52);
    Double(series.0 * two, series.1 * two).plus(just(-1.0))
}

#[no_mangle]
pub extern "C" fn expm1(x: f64) -> f64 {
    if x != x || fabs(x) < 1e-300 {
        x
    } else if x < -100.0 {
        -1.0
    } else if x > 700.0 {
        exponential(just(x))
    } else {
        power_less_one(x).0
    }
}
// With p = e to the x - 1: e to the x = p + 1, and e to the -x = 1 - p / (p + 1)
#[no_mangle]
pub extern "C" fn sinh(x: f64) -> f64 {
    let size = fabs(x);
    if x != x || size < TINY {
        return x;
    }
    if size > 720.0 {
        return with_sign(f64::INFINITY, x);
    }
    if size > 700.0 {
        return with_sign(exponential(just(size).plus(minus(LOG_2))), x);
    }
    let p = power_less_one(size);
    let two = p.plus(p.over(p.plus(just(1.0))));
    with_sign(two.0 / 2.0, x)
}
#[no_mangle]
pub extern "C" fn cosh(x: f64) -> f64 {
    let size = fabs(x);
    if x != x {
        return x;
    }
    if size > 720.0 {
        return f64::INFINITY;
    }
    if size > 700.0 {
        return exponential(just(size).plus(minus(LOG_2)));
    }
    let e = power_less_one(size).plus(just(1.0));
    e.plus(just(1.0).over(e)).0 / 2.0
}
#[no_mangle]
pub extern "C" fn tanh(x: f64) -> f64 {
    let size = fabs(x);
    if x != x || size < TINY {
        return x;
    }
    if size > 30.0 {
        return with_sign(1.0, x);
    }
    let p = power_less_one(2.0 * size);
    with_sign(p.over(p.plus(just(2.0))).0, x)
}
#[no_mangle]
pub extern "C" fn log1p(x: f64) -> f64 {
    if fabs(x) < 1e-8 {
        return x - x * x / 2.0;
    }
    if x > 1e300 || !(x > -1.0) {
        return log(x + 1.0);
    }
    let whole = sum(1.0, x);
    logarithm(whole.0).plus(just(whole.1 / whole.0)).0
}

// ------ Roots

#[no_mangle]
pub extern "C" fn cbrt(x: f64) -> f64 {
    if x == 0.0 || !is_finite(x) {
        return x;
    }
    with_sign(exponential(logarithm(fabs(x)).over(just(3.0))), x)
}
#[no_mangle]
pub extern "C" fn hypot(x: f64, y: f64) -> f64 {
    let (x, y) = (fabs(x), fabs(y));
    if x > f64::MAX || y > f64::MAX {
        return f64::INFINITY;
    }
    if x != x || y != y {
        return x + y;
    }
    let (more, less) = if x > y { (x, y) } else { (y, x) };
    if less == 0.0 || more / less > 1e17 {
        return more + less;
    }
    // squares of numbers near 1
    let (by, back) = if more > 1e150 {
        (1.0 / 1.3407807929942597e154, 1.3407807929942597e154)
    } else if more < 1e-140 {
        (1.3407807929942597e154, 1.0 / 1.3407807929942597e154)
    } else {
        (1.0, 1.0)
    };
    let (more, less) = (more * by, less * by);
    root(product(more, more).plus(product(less, less))).0 * back
}

#[no_mangle]
pub extern "C" fn fdim(x: f64, y: f64) -> f64 {
    if x <= y { 0.0 } else { x - y }
}

// ------ The gamma function

// The logarithm of gamma(x) for x > 0 by the series of Stirling, after steps up to 30: gamma(x) = gamma(x + 1) / x
fn log_gamma(x: f64) -> Double {
    let mut at = just(x);
    let mut steps = just(1.0);
    let mut less = just(0.0);
    while at.0 < 30.0 {
        steps = steps.times(at);
        at = at.plus(just(1.0));
        if steps.0 > 1e200 || steps.0 < 1e-200 {
            less = less.plus(log_of(steps));
            steps = just(1.0);
        }
    }
    less = less.plus(log_of(steps));
    let mut result = at.plus(just(-0.5)).times(log_of(at)).plus(minus(at)).plus(Double(0.9189385332046728, -3.8782941580672414e-17));
    let square = at.times(at);
    let mut power = at;
    let parts = [12.0, -360.0, 1260.0, -1680.0, 1188.0, -360360.0 / 691.0, 156.0, -122400.0 / 3617.0, 244188.0 / 43867.0];
    for part in parts.iter() {
        result = result.plus(just(1.0).over(power.times(just(*part))));
        power = power.times(square);
    }
    result.plus(minus(less))
}
fn log_of(x: Double) -> Double {
    logarithm(x.0).plus(just(x.1 / x.0))
}

#[no_mangle]
pub unsafe extern "C" fn lgamma_r(x: f64, sign: *mut i32) -> f64 {
    *sign = if with_sign(1.0, x) < 0.0 && x == 0.0 { -1 } else { 1 };
    if x != x {
        return x;
    }
    if !is_finite(x) || x <= 0.0 && floor(x) == x {
        return f64::INFINITY;
    }
    if x > 1e30 {
        return x * (log(x) - 1.0);
    }
    if x > 0.0 {
        return if x == 1.0 || x == 2.0 { 0.0 } else { log_gamma(x).0 };
    }
    // gamma(x) gamma(-x) = -pi / (x sin(pi x))
    if fmod(floor(x), 2.0) != 0.0 {
        *sign = -1;
    }
    if x > -1e-30 {
        return -log(-x);
    }
    let part = fmod(x, 2.0);
    let s = sine_of_half_turns(part);
    let below = Double(fabs(s.0), if s.0 < 0.0 { -s.1 } else { s.1 }).times(just(-x));
    log_of(PI).plus(minus(log_of(below))).plus(minus(log_gamma(-x))).0
}
// sin(pi x) for sizes below 2
fn sine_of_half_turns(x: f64) -> Double {
    let near = rint(2.0 * x);
    let rest = PI.times(just(x - near / 2.0));
    let (s, c) = (series(rest, 1.0).times(rest), series(rest, 0.0));
    match near as i64 & 3 {
        0 => s,
        1 => c,
        2 => minus(s),
        _ => minus(c),
    }
}
#[no_mangle]
pub extern "C" fn tgamma(x: f64) -> f64 {
    if x == 0.0 {
        return 1.0 / x;
    }
    if x != x || x == f64::INFINITY {
        return x;
    }
    if x < 0.0 && floor(x) == x {
        return f64::NAN;
    }
    if x > 172.0 {
        return f64::INFINITY;
    }
    // products of whole numbers without rounding up to 22
    if x > 0.0 && x < 24.0 && floor(x) == x {
        let mut result = 1.0;
        let mut n = 2.0;
        while n < x {
            result *= n;
            n += 1.0;
        }
        return result;
    }
    if x > 0.0 {
        return exponential(log_gamma(x));
    }
    if x < -200.0 {
        return if fmod(floor(x), 2.0) != 0.0 { -0.0 } else { 0.0 };
    }
    if x > -1e-30 {
        return 1.0 / x;
    }
    let below = sine_of_half_turns(fmod(x, 2.0)).times(just(x));
    let sign = if below.0 > 0.0 { -1.0 } else { 1.0 };
    let below = Double(fabs(below.0), below.1 * -sign);
    sign * exponential(log_of(PI).plus(minus(log_of(below))).plus(minus(log_gamma(-x))))
}
#[no_mangle]
pub unsafe extern "C" fn lgammaf_r(x: f32, sign: *mut i32) -> f32 {
    lgamma_r(x as f64, sign) as f32
}

// ------ x * y + z with one rounding, in whole numbers

#[no_mangle]
pub extern "C" fn fma(x: f64, y: f64, z: f64) -> f64 {
    if !is_finite(x) || !is_finite(y) || !is_finite(z) || x == 0.0 || y == 0.0 || z == 0.0 {
        // a product of its own that is too small for its digits counts only with z = 0
        if x == 0.0 || y == 0.0 || z != 0.0 || !is_finite(x * y) {
            return if is_finite(x) && is_finite(y) { if x == 0.0 || y == 0.0 { x * y + z } else { z } } else { x * y + z };
        }
    }
    // a number is digits times 2 to the power
    let parts = |x: f64| {
        let (power, digits) = ((x.to_bits() >> 52 & 0x7ff) as i64, x.to_bits() & (POINT - 1));
        if power == 0 { (digits, -1074) } else { (digits | POINT, power - 1075) }
    };
    let ((a, p), (b, q), (c, r)) = (parts(x), parts(y), parts(z));
    let negative = |x: f64| x.to_bits() >> 63 == 1;
    // both with the first digit in bit 125, the larger one first
    let high = |n: u128, power: i64| {
        let by = n.leading_zeros() as i64 - 2;
        if n == 0 { (0, -9999) } else { (n << by, power - by) }
    };
    let mut more = (high(a as u128 * b as u128, p + q), negative(x) != negative(y));
    let mut less = (high(c as u128, r), negative(z));
    if (less.0).1 > (more.0).1 || (less.0).1 == (more.0).1 && (less.0).0 > (more.0).0 {
        core::mem::swap(&mut more, &mut less);
    }
    // digits that get lost leave a 1 at the end
    let shorter = |n: u128, by: i64| {
        if by > 127 { (n != 0) as u128 } else { n >> by | (n & (1 << by) - 1 != 0) as u128 }
    };
    let ((n, power), sign) = more;
    let other = shorter((less.0).0, power - (less.0).1);
    let n = if sign == less.1 { n + other } else { n - other };
    if n == 0 {
        return if sign && less.1 { -0.0 } else { 0.0 };
    }
    let (n, power) = high(n, power);
    // 53 digits, or fewer below the normal numbers
    let by = if power + 73 < -1074 { -1074 - power } else { 73 };
    let four = shorter(n, by - 2) as u64;
    let up = four & 3 == 3 || four & 7 == 6;
    let digits = (four >> 2) + up as u64;
    let power = power + by;
    let result = if power > 971 {
        f64::INFINITY
    } else if digits < POINT {
        f64::from_bits(digits)
    } else {
        // a carry into bit 53 raises the exponent
        let bits = ((power + 1074) as u64) * POINT + digits;
        f64::from_bits(if bits > 0x7ff << 52 { 0x7ff << 52 } else { bits })
    };
    with_sign(result, if sign { -1.0 } else { 1.0 })
}
// The product is exact with 8 bytes. The sum gets an odd last digit where it is not exact, so the second rounding is right
#[no_mangle]
pub extern "C" fn fmaf(x: f32, y: f32, z: f32) -> f32 {
    let s = sum(x as f64 * y as f64, z as f64);
    if !is_finite(s.0) || s.1 == 0.0 || s.0.to_bits() & 1 == 1 {
        return s.0 as f32;
    }
    let away = (s.1 > 0.0) == (s.0 > 0.0);
    f64::from_bits(if away { s.0.to_bits() + 1 } else { s.0.to_bits() - 1 }) as f32
}

short! {
    sinf sin;
    cosf cos;
    tanf tan;
    asinf asin;
    acosf acos;
    atanf atan;
    sinhf sinh;
    coshf cosh;
    tanhf tanh;
    expm1f expm1;
    log1pf log1p;
    cbrtf cbrt;
    tgammaf tgamma;
}
short! {
    atan2f atan2 two;
    hypotf hypot two;
    fdimf fdim two;
}
