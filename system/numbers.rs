// Real numbers: rounding to whole ones, rests, powers and logarithms

pub const POINT: u64 = 1 << 52; // numbers from here on have no part behind the point

fn has_no_part(x: f64) -> bool {
    let size = f64::from_bits(x.to_bits() & !(1 << 63));
    !(size < POINT as f64)
}

pub fn with_sign(x: f64, sign: f64) -> f64 {
    f64::from_bits(x.to_bits() & !(1 << 63) | sign.to_bits() & 1 << 63)
}

#[no_mangle]
pub extern "C" fn trunc(x: f64) -> f64 {
    if has_no_part(x) { x } else { with_sign(x as i64 as f64, x) }
}
#[no_mangle]
pub extern "C" fn floor(x: f64) -> f64 {
    let whole = trunc(x);
    if whole > x { whole - 1.0 } else { whole }
}
#[no_mangle]
pub extern "C" fn ceil(x: f64) -> f64 {
    let whole = trunc(x);
    if whole < x { with_sign(whole + 1.0, x) } else { whole }
}
#[no_mangle]
pub extern "C" fn round(x: f64) -> f64 {
    let whole = trunc(x);
    let rest = with_sign(x - whole, 1.0);
    if rest >= 0.5 { whole + with_sign(1.0, x) } else { whole }
}
// To the nearest one, from the middle to the even one
#[no_mangle]
pub extern "C" fn rint(x: f64) -> f64 {
    if has_no_part(x) {
        return x;
    }
    let far = with_sign(POINT as f64, x);
    with_sign(x + far - far, x)
}
#[no_mangle]
pub extern "C" fn nearbyint(x: f64) -> f64 {
    rint(x)
}

#[no_mangle]
pub extern "C" fn fabs(x: f64) -> f64 {
    with_sign(x, 1.0)
}
#[no_mangle]
pub extern "C" fn copysign(x: f64, y: f64) -> f64 {
    with_sign(x, y)
}

// Bit by bit as in a division by hand, so the result is exact
#[no_mangle]
pub extern "C" fn fmod(x: f64, y: f64) -> f64 {
    let size = |x: f64| x.to_bits() & !(1 << 63);
    let (a, b) = (size(x), size(y));
    let most = 0x7ff << 52;
    if a >= most || b > most || b == 0 {
        return (x * y) / (x * y);
    }
    if a < b {
        return x;
    }
    // the exponent, at least 1, and the digits with the first one
    let parts = |n: u64| if n >> 52 == 0 { (1, n) } else { (n >> 52, n & (POINT - 1) | POINT) };
    let (mut power, mut rest) = parts(a);
    let (least, by) = parts(b);
    loop {
        if rest >= by {
            rest -= by;
        }
        if power == least {
            break;
        }
        rest <<= 1;
        power -= 1;
    }
    if rest == 0 {
        return with_sign(0.0, x);
    }
    while rest < POINT && power > 1 {
        rest <<= 1;
        power -= 1;
    }
    let bits = if rest < POINT { rest } else { power << 52 | rest & (POINT - 1) };
    with_sign(f64::from_bits(bits), x)
}

#[no_mangle]
pub extern "C" fn fmin(x: f64, y: f64) -> f64 {
    if x < y || y != y { x } else { y }
}
#[no_mangle]
pub extern "C" fn fmax(x: f64, y: f64) -> f64 {
    if x > y || y != y { x } else { y }
}

// ------ Sums of two numbers, the second one much smaller, give about 100 digits of two

#[derive(Clone, Copy)]
pub struct Double(pub f64, pub f64);

pub fn sum(a: f64, b: f64) -> Double {
    let s = a + b;
    let t = s - a;
    Double(s, (a - (s - t)) + (b - t))
}

pub fn product(a: f64, b: f64) -> Double {
    let halves = |x: f64| {
        let high = f64::from_bits(x.to_bits() & !((1 << 27) - 1));
        (high, x - high)
    };
    let p = a * b;
    let ((a, c), (b, d)) = (halves(a), halves(b));
    Double(p, ((a * b - p) + a * d + c * b) + c * d)
}

impl Double {
    pub fn plus(self, other: Double) -> Double {
        let s = sum(self.0, other.0);
        sum(s.0, s.1 + self.1 + other.1)
    }
    pub fn times(self, other: Double) -> Double {
        let p = product(self.0, other.0);
        sum(p.0, p.1 + self.0 * other.1 + self.1 * other.0)
    }
    pub fn over(self, other: Double) -> Double {
        let q = self.0 / other.0;
        let p = other.times(Double(q, 0.0));
        let rest = ((self.0 - p.0) - p.1) + self.1;
        sum(q, rest / other.0)
    }
}

pub const LOG_2: Double = Double(0.6931471805599453, 2.3190468138462996e-17);
const LOG_10: Double = Double(2.302585092994046, -2.1707562233822494e-16);

// The natural logarithm of a number above 0
pub fn logarithm(x: f64) -> Double {
    let mut x = x;
    let mut power = 0i64;
    if x < f64::MIN_POSITIVE {
        x *= 18014398509481984.0; // 2 to the 54
        power = -54;
    }
    let bits = x.to_bits();
    power += (bits >> 52) as i64 - 1023;
    let mut m = f64::from_bits(bits & (POINT - 1) | 1023 << 52);
    if m > 1.4142135623730951 {
        m *= 0.5;
        power += 1;
    }
    // log m = 2 (s + s^3/3 + s^5/5 + ...) with s = (m - 1) / (m + 1), below 0.172
    let s = Double(m - 1.0, 0.0).over(sum(m, 1.0));
    let square = s.times(s);
    let mut series = Double(0.0, 0.0);
    let mut n = 43.0;
    while n > 0.0 {
        series = series.times(square).plus(Double(1.0, 0.0).over(Double(n, 0.0)));
        n -= 2.0;
    }
    let log = series.times(s);
    let two = Double(2.0 * log.0, 2.0 * log.1);
    LOG_2.times(Double(power as f64, 0.0)).plus(two)
}

// e to the x is the first result times 2 to the second one
pub fn power_of_e(x: Double) -> (Double, i64) {
    let power = rint(x.0 / LOG_2.0);
    let whole = LOG_2.times(Double(power, 0.0));
    // a part of the rest, whose power is taken eight times
    let rest = x.plus(Double(-whole.0, -whole.1));
    let part = Double(rest.0 / 256.0, rest.1 / 256.0);
    let mut series = Double(1.0, 0.0);
    let mut n = 11.0;
    while n > 0.0 {
        series = series.times(part).over(Double(n, 0.0)).plus(Double(1.0, 0.0));
        n -= 1.0;
    }
    for _i in 0..8 {
        series = series.times(series);
    }
    (series, power as i64)
}

pub fn exponential(x: Double) -> f64 {
    if x.0 > 709.79 {
        return f64::INFINITY;
    }
    if x.0 < -745.2 {
        return 0.0;
    }
    let (series, power) = power_of_e(x);
    // in two steps, because the power may be below or above all numbers
    let half = power / 2;
    let two_to = |n: i64| f64::from_bits(((n + 1023) as u64) << 52);
    (series.0 * two_to(half) + series.1 * two_to(half)) * two_to(power - half)
}

fn log_with(x: f64, by: Double) -> f64 {
    if x != x || x == f64::INFINITY {
        return x;
    }
    if x == 0.0 {
        return -f64::INFINITY;
    }
    if x < 0.0 {
        return f64::NAN;
    }
    logarithm(x).over(by).0
}

#[no_mangle]
pub extern "C" fn log(x: f64) -> f64 {
    log_with(x, Double(1.0, 0.0))
}
#[no_mangle]
pub extern "C" fn log2(x: f64) -> f64 {
    log_with(x, LOG_2)
}
#[no_mangle]
pub extern "C" fn log10(x: f64) -> f64 {
    log_with(x, LOG_10)
}
#[no_mangle]
pub extern "C" fn exp(x: f64) -> f64 {
    if x != x { x } else { exponential(Double(x, 0.0)) }
}
#[no_mangle]
pub extern "C" fn exp2(x: f64) -> f64 {
    if x != x { x } else if x > 1100.0 { f64::INFINITY } else if x < -1100.0 { 0.0 } else { exponential(LOG_2.times(Double(x, 0.0))) }
}

#[no_mangle]
pub extern "C" fn pow(x: f64, y: f64) -> f64 {
    if y == 0.0 || x == 1.0 {
        return 1.0;
    }
    if x != x || y != y {
        return x + y;
    }
    let whole = trunc(y) == y;
    let odd = whole && fmod(y, 2.0) != 0.0;
    let size = with_sign(x, 1.0);
    if size == 1.0 {
        return if odd || !whole && y.to_bits() << 1 != 0x7ff << 53 { x * if whole { 1.0 } else { f64::NAN } } else { 1.0 };
    }
    let sign = if odd { x } else { 1.0 };
    if y.to_bits() << 1 == 0x7ff << 53 || x == 0.0 || size == f64::INFINITY {
        return if (size < 1.0) == (y < 0.0) { with_sign(f64::INFINITY, sign) } else { with_sign(0.0, sign) };
    }
    if x < 0.0 && !whole {
        return f64::NAN;
    }
    // small whole powers without rounding on the way
    if whole && with_sign(y, 1.0) <= 64.0 {
        let mut n = with_sign(y, 1.0) as u64;
        let mut result = Double(1.0, 0.0);
        let mut square = Double(size, 0.0);
        while n > 0 {
            if n & 1 == 1 {
                result = result.times(square);
            }
            square = square.times(square);
            n >>= 1;
        }
        if result.0 > 1e-290 && result.0 < 1e290 {
            let result = if y < 0.0 { Double(1.0, 0.0).over(result).0 } else { result.0 };
            return with_sign(result, sign);
        }
    }
    let log = logarithm(size);
    if log.0 * y > 800.0 {
        return with_sign(f64::INFINITY, sign);
    }
    if log.0 * y < -800.0 {
        return with_sign(0.0, sign);
    }
    with_sign(exponential(log.times(Double(y, 0.0))), sign)
}

// ------ The same with 4 bytes. The longer number has enough digits for them

#[macro_export]
macro_rules! short {
    ($($name:ident $long:ident;)*) => {$(
        #[no_mangle]
        pub extern "C" fn $name(x: f32) -> f32 {
            $long(x as f64) as f32
        }
    )*};
    ($($name:ident $long:ident two;)*) => {$(
        #[no_mangle]
        pub extern "C" fn $name(x: f32, y: f32) -> f32 {
            $long(x as f64, y as f64) as f32
        }
    )*};
}
short! {
    fabsf fabs;
    truncf trunc;
    floorf floor;
    ceilf ceil;
    roundf round;
    rintf rint;
    nearbyintf rint;
    logf log;
    log2f log2;
    log10f log10;
    expf exp;
    exp2f exp2;
}
short! {
    copysignf copysign two;
    fmodf fmod two;
    powf pow two;
    fminf fmin two;
    fmaxf fmax two;
}
