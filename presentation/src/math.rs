//! Arithmetic the spec pins down: the correctly rounded square root, sine and cosine of a double, the angle tables of the game
//! (`ScaleSin`, `ScaleCos`) and the turns of a point (`Turn2`, `Turn3`). No part of `core` gives a square root without the
//! standard library, so it is made here from integers.

use crate::mem::*;

/// The integer square root (the floor) of an `n` below 2^120 (`sqrt`'s are below 2^115): a double's estimate, made exact with
/// integers.
fn isqrt128(n: u128) -> u128 {
    if n == 0 {
        return 0;
    }
    let to_f = |v: u128| ((v >> 64) as u64 as f64) * 18446744073709551616.0 + (v as u64 as f64);
    let sq = |r: u64| (r as u128) * (r as u128);
    // Newton's steps from half the exponent: then y is within a few units of the root
    let nf = to_f(n);
    let mut y = f64::from_bits((nf.to_bits() >> 1) + (1023u64 << 51));
    for _ in 0..6 {
        y = 0.5 * (y + nf / y);
    }
    let mut r = y as u64;
    // a step by the remainder, then exact: r * r <= n < (r + 1) * (r + 1)
    let d = if sq(r) <= n { (to_f(n - sq(r)) / (2.0 * y)) as u64 } else { 0 };
    r += d;
    while sq(r) > n {
        r -= 1;
    }
    while sq(r + 1) <= n {
        r += 1;
    }
    r as u128
}

/// The square root of a double, correctly rounded (to nearest, ties to even) as IEEE 754 asks; NaN for a negative one.
#[allow(clippy::eq_op)] pub fn sqrt(x: f64) -> f64 {
    let bits = x.to_bits();
    if x != x || x < 0.0 {
        return f64::from_bits(0x7ff8_0000_0000_0000);
    }
    if x == 0.0 || bits == 0x7ff0_0000_0000_0000 {
        return x;
    }
    let mut e = ((bits >> 52) & 0x7ff) as i32;
    let mut m = bits & 0x000f_ffff_ffff_ffff;
    if e == 0 {
        // subnormal: normalise
        e = 1;
        while m & (1u64 << 52) == 0 {
            m <<= 1;
            e -= 1;
        }
    } else {
        m |= 1u64 << 52;
    }
    // x = m * 2^(e - 1075)
    let mut ex = e - 1075;
    let mut mm = m as u128;
    if ex & 1 != 0 {
        mm <<= 1;
        ex -= 1;
    }
    // sqrt(x) = sqrt(mm << 60) * 2^((ex - 60) / 2)
    let big = mm << 60;
    let r = isqrt128(big);
    let exact = r * r == big;
    // r has 56 or 57 bits (mm has 53..54 bits, so big 113..114 bits, r 57 bits): round to 53 bits
    let nbits = 128 - r.leading_zeros() as i32;
    let drop = nbits - 53;
    let mut q = (r >> drop) as u64;
    let rem_mask = (1u128 << drop) - 1;
    let rem = r & rem_mask;
    let half = 1u128 << (drop - 1);
    let up = if rem > half || (rem == half && !exact) {
        true
    } else if rem == half && exact {
        q & 1 == 1
    } else {
        false
    };
    if up {
        q += 1;
    }
    let mut qe = (ex - 60) / 2 + drop;
    if q == (1u64 << 53) {
        q >>= 1;
        qe += 1;
    }
    // value = q * 2^qe, q has 53 bits
    let be = qe + 52 + 1023;
    f64::from_bits(((be as u64) << 52) | (q & 0x000f_ffff_ffff_ffff))
}

#[allow(clippy::approx_constant)] const PI: f64 = 3.141592653589793;
#[allow(clippy::approx_constant)] const PIO2_HI: f64 = 1.5707963267948966;
const PIO2_LO: f64 = 6.123233995736766e-17;

/// `rint`: to the nearest integer, ties to even.
pub fn rint(x: f64) -> f64 {
    if x.abs() >= 4503599627370496.0 {
        return x;
    }
    let big = 4503599627370496.0;
    if x >= 0.0 {
        (x + big) - big
    } else {
        (x - big) + big
    }
}

fn sin_kernel(x: f64) -> f64 {
    // |x| <= pi/4
    let x2 = x * x;
    let mut term = x;
    let mut sum = x;
    let mut k = 1.0;
    while k < 14.0 {
        term = -term * x2 / ((2.0 * k) * (2.0 * k + 1.0));
        sum += term;
        k += 1.0;
    }
    sum
}

fn cos_kernel(x: f64) -> f64 {
    let x2 = x * x;
    let mut term = 1.0;
    let mut sum = 1.0;
    let mut k = 1.0;
    while k < 14.0 {
        term = -term * x2 / ((2.0 * k - 1.0) * (2.0 * k));
        sum += term;
        k += 1.0;
    }
    sum
}

/// (sin, cos) of x, for |x| well below 1e6.
pub fn sincos(x: f64) -> (f64, f64) {
    let n = rint(x / PIO2_HI);
    let r = (x - n * PIO2_HI) - n * PIO2_LO;
    let s = sin_kernel(r);
    let c = cos_kernel(r);
    match (n as i64).rem_euclid(4) {
        0 => (s, c),
        1 => (c, -s),
        2 => (-s, -c),
        _ => (-c, s),
    }
}

pub fn sin(x: f64) -> f64 {
    sincos(x).0
}
pub fn s16(v: i32) -> i32 {
    v as i16 as i32
}

/// The whole part of a 16.16 value: its high 16 bits as a signed number.
#[inline(always)]
pub fn whole(v: i32) -> i32 {
    (v >> 16) as i16 as i32
}

/// The table of the game's angle functions: `round(8192 sin(2 pi i / 512))` for i in 0..511, 512 signed 16-bit values.
const TSIN: usize = R_G + 0x2000;

pub unsafe fn init_tables() {
    for i in 0..512usize {
        let v = rint(8192.0 * sin(2.0 * PI * (i as f64) / 512.0));
        w16(TSIN + i * 2, v as i32 as u32);
    }
}

#[inline]
unsafe fn tsin(i: i32) -> i64 {
    ri16(TSIN + ((i & 511) as usize) * 2) as i64
}

/// `ScaleSin(a, s)`.
pub unsafe fn scale_sin(a: i32, s: i32) -> i32 {
    let idx = ((a as i16 as i32) + 32) >> 7;
    ((tsin(idx) * s as i64 + 4096) >> 13) as i32
}

/// `ScaleCos(a, s)`.
pub unsafe fn scale_cos(a: i32, s: i32) -> i32 {
    let idx = ((a as u16 as i32) + 0x4020) >> 7;
    ((tsin(idx) * s as i64 + 4096) >> 13) as i32
}

/// `Turn2(a, (x, y))`.
pub fn turn2(a: i32, x: i32, y: i32) -> (i32, i32) {
    let a = a as i16 as i32;
    if a == 0 {
        return (x, y);
    }
    let (s, c) = turn_sincos(a);
    let (xf, yf) = (x as f64, y as f64);
    let nx = xf * c - yf * s;
    let ny = yf * c + xf * s;
    (rint(nx) as i32, rint(ny) as i32)
}

/// The sines and cosines `turn_sincos` has found, by angle: a direct-mapped cache of `TRIG_N` entries in the globals' region, each the
/// angle (a word, then 4 bytes unused) and the bits of the sine and of the cosine. The angle 0 never comes here, so a zero word marks
/// an empty entry. A model's pieces turn every vertex by the same few angles, and `sincos` is costly.
const TRIG: usize = R_G + 0x4000;
const TRIG_N: usize = 1024;
const _: () = assert!(TRIG >= TSIN + 1024 && TRIG + TRIG_N * 24 <= R_G + 0xc000);

/// `sincos` of the angle `a` (a signed 16-bit angle, not 0) of `Turn2`.
fn turn_sincos(a: i32) -> (f64, f64) {
    let e = TRIG + (a as usize & (TRIG_N - 1)) * 24;
    unsafe {
        if ri32(e) == a {
            return (f64::from_bits(*((e + 8) as *const u64)), f64::from_bits(*((e + 16) as *const u64)));
        }
        let (s, c) = sincos((a as f64) * 9.587379924285e-05);
        wi32(e, a);
        *((e + 8) as *mut u64) = s.to_bits();
        *((e + 16) as *mut u64) = c.to_bits();
        (s, c)
    }
}

/// `Turn3(p, (bank, heading, pitch))`.
pub fn turn3(p: (i32, i32, i32), bank: i32, heading: i32, pitch: i32) -> (i32, i32, i32) {
    let (x1, y1) = turn2(bank, p.0, p.1);
    let (y2, z2) = turn2(pitch, y1, p.2);
    let (x3, z3) = turn2(heading, x1, z2);
    (x3, y2, z3)
}

/// atan in double precision (range reduction, then the series).
pub fn atan(x: f64) -> f64 {
    let neg = x < 0.0;
    let mut a = if neg { -x } else { x };
    let mut add = 0.0;
    let mut mul = 1.0;
    if a > 1.0 {
        a = 1.0 / a;
        add = core::f64::consts::FRAC_PI_2;
        mul = -1.0;
    }
    // atan(a) = 2 atan(a / (1 + sqrt(1 + a^2))), twice
    let mut r = a;
    let mut f = 1.0;
    for _ in 0..3 {
        r = r / (1.0 + sqrt(1.0 + r * r));
        f *= 2.0;
    }
    let r2 = r * r;
    let mut term = r;
    let mut sum = r;
    let mut k = 1.0;
    for _ in 0..12 {
        term = -term * r2;
        k += 2.0;
        sum += term / k;
    }
    let v = add + mul * (sum * f);
    if neg { -v } else { v }
}

/// acos for |x| <= 1.
pub fn acos(x: f64) -> f64 {
    if x >= 1.0 {
        return 0.0;
    }
    if x <= -1.0 {
        return core::f64::consts::PI;
    }
    let s = sqrt(1.0 - x * x);
    if x > 0.0 {
        atan(s / x)
    } else if x < 0.0 {
        core::f64::consts::PI + atan(s / x)
    } else {
        core::f64::consts::FRAC_PI_2
    }
}
