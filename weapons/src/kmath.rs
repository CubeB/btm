//! The kit's `hypot` and `acos` rules (`runtime/vectors`, "Rules"): steps rounded to a 64-bit mantissa.
use crate::{atan2, sqrt};

/// A positive value `m × 2^e` with `m` of 64 bits (top bit set), or zero.
#[derive(Clone, Copy)]
struct Ext {
    m: u64,
    e: i32,
}

fn dec(x: f64) -> Ext {
    let b = x.to_bits();
    let ex = ((b >> 52) & 0x7ff) as i32;
    let fr = b & ((1u64 << 52) - 1);
    let (m, e) = if ex == 0 { (fr, -1074) } else { (fr | (1u64 << 52), ex - 1075) };
    if m == 0 {
        return Ext { m: 0, e: 0 };
    }
    let lz = m.leading_zeros();
    Ext { m: m << lz, e: e - lz as i32 }
}

/// `m × 2^e` (and a sticky bit for anything below it) rounded to nearest even at 64 bits.
fn round64(m: u128, e: i32, sticky: bool) -> Ext {
    if m == 0 {
        return Ext { m: 0, e: 0 };
    }
    let l = 128 - m.leading_zeros() as i32;
    if l <= 64 {
        return Ext { m: (m << (64 - l)) as u64, e: e - (64 - l) };
    }
    let sh = (l - 64) as u32;
    let mut kept = m >> sh;
    let rem = m & ((1u128 << sh) - 1);
    let half = 1u128 << (sh - 1);
    if rem > half || (rem == half && (sticky || kept & 1 == 1)) {
        kept += 1;
    }
    if kept >> 64 != 0 {
        return Ext { m: 1u64 << 63, e: e + sh as i32 + 1 };
    }
    Ext { m: kept as u64, e: e + sh as i32 }
}

fn pow2(e: i32) -> f64 {
    if e >= -1022 && e <= 1023 {
        f64::from_bits(((e + 1023) as u64) << 52)
    } else {
        let h = e / 2;
        pow2(h) * pow2(e - h)
    }
}

/// Rounded to a double (the conversion rounds to nearest even).
fn to_f64(a: Ext) -> f64 {
    if a.m == 0 {
        return 0.0;
    }
    (a.m as f64) * pow2(a.e)
}

fn div(a: Ext, b: Ext) -> Ext {
    if a.m == 0 {
        return a;
    }
    // (a.m << 64) / b.m by 65 restoring steps: b.m has its top bit set, a.m is below 2^64
    let bm = b.m;
    let mut r = a.m;
    let mut q: u128 = 0;
    if r >= bm {
        r -= bm;
        q = 1;
    }
    let mut i = 0;
    while i < 64 {
        let carry = r >> 63;
        r <<= 1;
        q <<= 1;
        if carry != 0 || r >= bm {
            r = r.wrapping_sub(bm);
            q |= 1;
        }
        i += 1;
    }
    let mut e = a.e - b.e - 64;
    let mut r = r as u128;
    let bm = bm as u128;
    if q >> 64 == 0 {
        // a 64-bit quotient has no guard bit yet
        r <<= 1;
        q <<= 1;
        if r >= bm {
            r -= bm;
            q |= 1;
        }
        e -= 1;
    }
    round64(q, e, r != 0)
}

fn mul(a: Ext, b: Ext) -> Ext {
    if a.m == 0 || b.m == 0 {
        return Ext { m: 0, e: 0 };
    }
    round64(a.m as u128 * b.m as u128, a.e + b.e, false)
}

fn add(a: Ext, b: Ext) -> Ext {
    if a.m == 0 {
        return b;
    }
    if b.m == 0 {
        return a;
    }
    let (a, b) = if a.e >= b.e { (a, b) } else { (b, a) };
    let d = (a.e - b.e) as u32;
    let big = (a.m as u128) << 63;
    let small = (b.m as u128) << 63;
    let (sm, sticky) = if d >= 128 {
        (0, true)
    } else {
        (small >> d, small & ((1u128 << d) - 1) != 0)
    };
    round64(big + sm, a.e - 63, sticky)
}

/// The square root rounded to a 64-bit mantissa.
fn esqrt(a: Ext) -> Ext {
    if a.m == 0 {
        return a;
    }
    let (n, e) = if a.e & 1 == 0 { ((a.m as u128) << 64, (a.e - 64) / 2) } else { ((a.m as u128) << 63, (a.e - 63) / 2) };
    // the floor of the root has 64 bits; the next bit is set when the remainder exceeds the root
    let mut r: u128 = 0;
    let mut bit: u128 = 1 << 63;
    while bit != 0 {
        let t = r | bit;
        if t * t <= n {
            r = t;
        }
        bit >>= 1;
    }
    let rem = n - r * r;
    let mut m = r as u64;
    let mut e = e;
    if rem > r {
        let (v, o) = m.overflowing_add(1);
        m = v;
        if o {
            m = 1 << 63;
            e += 1;
        }
    }
    Ext { m, e }
}

#[allow(clippy::eq_op)] pub fn hypot(x: f64, y: f64) -> f64 {
    if x.is_infinite() || y.is_infinite() {
        return f64::INFINITY;
    }
    if x != x {
        return x;
    }
    if y != y {
        return y;
    }
    let ax = if x < 0.0 { -x } else { x };
    let ay = if y < 0.0 { -y } else { y };
    if ax == 0.0 && ay == 0.0 {
        return 0.0;
    }
    let big = if ax > ay { ax } else { ay };
    let bd = dec(big);
    let d = |a: Ext| dec(to_f64(a));
    let ra = d(div(dec(ax), bd));
    let rb = d(div(dec(ay), bd));
    let s = d(add(mul(ra, ra), mul(rb, rb)));
    to_f64(mul(d(esqrt(s)), bd))
}

/// `hypot` of two ints. The rule rounds each step to 64 bits and then to 53. That is the step's double, unless the exact
/// value lies so near the midpoint of two doubles that the first rounding can reach it: then `hypot` decides.
pub fn distance(x: i32, y: i32) -> f64 {
    let (a, b) = (x.unsigned_abs(), y.unsigned_abs());
    let (small, big) = if a > b { (b, a) } else { (a, b) };
    if small == 0 {
        return big as f64;
    }
    match quick_distance(small, big) {
        Some(d) => d,
        None => hypot(x as f64, y as f64),
    }
}

/// `distance` for 0 < `small` <= `big`, or `None` when a step is too near a midpoint.
#[inline(always)]
fn quick_distance(small: u32, big: u32) -> Option<f64> {
    const FRACTION: u64 = (1 << 52) - 1;
    let abs = |v: f64| if v < 0.0 { -v } else { v };
    // the ratio, `m` units of 2^-sh; `rest / big` units are missing to the exact one. The rule's other ratio is 1.
    let d = big as f64;
    let r = small as f64 / d;
    let bits = r.to_bits();
    let m = (bits & FRACTION) | (1 << 52);
    let sh = 1075 - (bits >> 52) as u32;
    let scaled = if sh < 64 { (small as u64) << sh } else { 0 };
    let rest = scaled.wrapping_sub(m.wrapping_mul(big as u64)) as i64;
    if rest != 0 && (bits & FRACTION == 0 || (2 * rest.unsigned_abs()).abs_diff(big as u64) <= (big as u64 >> 10) + 1) {
        return None;
    }
    // 1 + r * r, from 1 to 2: a double's half unit there is 2^-53
    const HALF: f64 = 1.0 / (1u64 << 53) as f64;
    const NEAR: f64 = HALF / 256.0;
    let (p, e) = two_prod(r, r);
    let s0 = 1.0 + p;
    let rest = (p - (s0 - 1.0)) + e;
    let s = s0 + rest;
    if abs(abs(rest - (s - s0)) - HALF) <= NEAR {
        return None;
    }
    // its root, from 1 to 1.42: `rest` is twice the root times what the root misses
    let q = unsafe { sqrt(s) };
    let (p, e) = two_prod(q, q);
    let rest = (s - p) - e;
    if abs(abs(rest) - 2.0 * q * HALF) <= 4.0 * NEAR {
        return None;
    }
    let (p, e) = two_prod(q, d);
    let half = f64::from_bits(p.to_bits() & !FRACTION) * HALF;
    if e != 0.0 && (p.to_bits() & FRACTION == 0 || abs(abs(e) - half) <= half / 256.0) {
        return None;
    }
    Some(p)
}

const ATAN_SIXTEENTHS: [u32; 68] = [
    0x00000000, 0x00000000, 0x00000000, 0x00000000,
    0x3faff55b, 0xb72cfdea, 0xbc3c934d, 0x86d23f1d,
    0x3fbfd5ba, 0x9aac2f6e, 0xbc4cd376, 0x86760c17,
    0x3fc7b97b, 0x4bce5b02, 0x3c5347b0, 0xb4f881ca,
    0x3fcf5b75, 0xf92c80dd, 0x3c68ab6e, 0x3cf7afbd,
    0x3fd36277, 0x3707ebcc, 0xbc6963a5, 0x44b672d8,
    0x3fd6f619, 0x41e4def1, 0xbc7c63aa, 0xe6f6e918,
    0x3fda64ee, 0xc3cc23fd, 0xbc724dec, 0x1b50b7ff,
    0x3fddac67, 0x0561bb4f, 0x3c7a2b7f, 0x222f65e2,
    0x3fe0657e, 0x94db30d0, 0xbc7d5b49, 0x5f6349e6,
    0x3fe1e00b, 0xabdefeb4, 0xbc5928df, 0x287a668f,
    0x3fe345f0, 0x1cce37bb, 0x3c810211, 0x37c71102,
    0x3fe4978f, 0xa3269ee1, 0x3c72419a, 0x87f2a458,
    0x3fe5d589, 0x87169b18, 0x3c60028e, 0x4bc5e7ca,
    0x3fe700a7, 0xc5784634, 0xbc78c34d, 0x25aadef6,
    0x3fe819d0, 0xb7158a4d, 0xbc7bf762, 0x29d3b917,
    0x3fe921fb, 0x54442d18, 0x3c81a626, 0x33145c07,
];
const ATAN_SERIES: [u32; 48] = [
    0x3ff00000, 0x00000000, 0x00000000, 0x00000000,
    0xbfd55555, 0x55555555, 0xbc755555, 0x55555555,
    0x3fc99999, 0x9999999a, 0xbc699999, 0x9999999a,
    0xbfc24924, 0x92492492, 0xbc624924, 0x92492492,
    0x3fbc71c7, 0x1c71c71c, 0x3c5c71c7, 0x1c71c71c,
    0xbfb745d1, 0x745d1746, 0x3c4745d1, 0x745d1746,
    0x3fb3b13b, 0x13b13b14, 0xbc53b13b, 0x13b13b14,
    0xbfb11111, 0x11111111, 0xbc311111, 0x11111111,
    0x3fae1e1e, 0x1e1e1e1e, 0x3c2e1e1e, 0x1e1e1e1e,
    0xbfaaf286, 0xbca1af28, 0xbc4af286, 0xbca1af28,
    0x3fa86186, 0x18618618, 0x3c486186, 0x18618618,
    0xbfa642c8, 0x590b2164, 0xbc3642c8, 0x590b2164,
];
const PI_PI_HALF: [u32; 8] = [
    0x400921fb, 0x54442d18, 0x3ca1a626, 0x33145c07,
    0x3ff921fb, 0x54442d18, 0x3c91a626, 0x33145c07,
];

#[derive(Clone, Copy)]
struct Dd {
    hi: f64,
    lo: f64,
}

fn from_words(hi: u32, lo: u32) -> f64 {
    f64::from_bits(((hi as u64) << 32) | lo as u64)
}
fn konst(t: &[u32], i: usize) -> Dd {
    Dd { hi: from_words(t[4 * i], t[4 * i + 1]), lo: from_words(t[4 * i + 2], t[4 * i + 3]) }
}
fn two_sum(a: f64, b: f64) -> (f64, f64) {
    let t = a + b;
    let bb = t - a;
    (t, (a - (t - bb)) + (b - bb))
}
fn two_prod(a: f64, b: f64) -> (f64, f64) {
    let p = a * b;
    let t = 134217729.0 * a;
    let ah = t - (t - a);
    let al = a - ah;
    let t = 134217729.0 * b;
    let bh = t - (t - b);
    let bl = b - bh;
    (p, ((ah * bh - p) + ah * bl + al * bh) + al * bl)
}
fn make(hi: f64, lo: f64) -> Dd {
    let h = hi + lo;
    Dd { hi: h, lo: lo - (h - hi) }
}
fn neg(a: Dd) -> Dd {
    Dd { hi: -a.hi, lo: -a.lo }
}
fn dadd(a: Dd, b: Dd) -> Dd {
    let (s, mut e) = two_sum(a.hi, b.hi);
    let (t, f) = two_sum(a.lo, b.lo);
    e += t;
    let mut r = make(s, e);
    r.lo += f;
    make(r.hi, r.lo)
}
fn dmul(a: Dd, b: Dd) -> Dd {
    let (p, mut e) = two_prod(a.hi, b.hi);
    e += a.hi * b.lo + a.lo * b.hi;
    make(p, e)
}
fn dmul_d(a: Dd, b: f64) -> Dd {
    let (p, mut e) = two_prod(a.hi, b);
    e += a.lo * b;
    make(p, e)
}
fn ddiv(a: Dd, b: Dd) -> Dd {
    let q1 = a.hi / b.hi;
    let mut r = dadd(a, neg(dmul_d(b, q1)));
    let q2 = r.hi / b.hi;
    r = dadd(r, neg(dmul_d(b, q2)));
    let q3 = r.hi / b.hi;
    dadd(make(q1, q2), make(q3, 0.0))
}
fn from_d(a: f64) -> Dd {
    Dd { hi: a, lo: 0.0 }
}
fn product(a: f64, b: f64) -> Dd {
    let (hi, lo) = two_prod(a, b);
    Dd { hi, lo }
}

fn atan_ratio(n: f64, d: f64) -> Dd {
    if n == 0.0 {
        return from_d(0.0);
    }
    let k = (n * 16.0 / d + 0.5) as i32;
    let num = dadd(from_d(16.0 * n), neg(product(k as f64, d)));
    let den = dadd(from_d(16.0 * d), product(k as f64, n));
    let u = ddiv(num, den);
    let w = dmul(u, u);
    let mut p = konst(&ATAN_SERIES, 11);
    let mut m = 10i32;
    while m >= 0 {
        p = dadd(dmul(p, w), konst(&ATAN_SERIES, m as usize));
        m -= 1;
    }
    let atan_u = dmul(u, p);
    dadd(konst(&ATAN_SIXTEENTHS, k as usize), atan_u)
}

fn atan2_nonneg(s: f64, x: f64) -> Dd {
    let ax = if x < 0.0 { -x } else { x };
    if s == 0.0 && ax == 0.0 {
        return from_d(0.0);
    }
    let mut a = if s <= ax {
        atan_ratio(s, ax)
    } else {
        dadd(konst(&PI_PI_HALF, 1), neg(atan_ratio(ax, s)))
    };
    if x < 0.0 {
        a = dadd(konst(&PI_PI_HALF, 0), neg(a));
    }
    a
}

fn round_shift(v: u64, shift: i32) -> u64 {
    if shift <= 0 {
        return v << (-shift);
    }
    if shift > 64 {
        return 0;
    }
    let (mut q, rem, half) = if shift == 64 {
        (0u64, v, 1u64 << 63)
    } else {
        (v >> shift, v & ((1u64 << shift) - 1), 1u64 << (shift - 1))
    };
    if rem > half || (rem == half && q & 1 == 1) {
        q += 1;
    }
    q
}

fn x87_double(m: u64, e: i32) -> f64 {
    to_f64(Ext { m, e })
}

fn dd_to_x87_double(v: Dd) -> f64 {
    if v.hi == 0.0 {
        return 0.0;
    }
    let hb = v.hi.to_bits();
    let lb = v.lo.to_bits();
    let eh = ((hb >> 52) & 0x7ff) as i32;
    let mh = (hb & ((1u64 << 52) - 1)) | (1u64 << 52);
    let n = mh << 11;
    if v.lo == 0.0 {
        return x87_double(n, eh - 1075 - 11);
    }
    let negl = lb >> 63 != 0;
    let el = ((lb >> 52) & 0x7ff) as i32;
    let ml = (lb & ((1u64 << 52) - 1)) | (1u64 << 52);
    let shift = (eh - 1075 - 11) - (el - 1075);
    if negl && mh == 1u64 << 52 {
        let r = round_shift(ml, shift + 1);
        if r == 0 {
            return x87_double(n, eh - 1075 - 11);
        }
        return x87_double(0u64.wrapping_sub(r), eh - 1075 - 12);
    }
    let r = round_shift(ml, shift);
    x87_double(if negl { n.wrapping_sub(r) } else { n.wrapping_add(r) }, eh - 1075 - 11)
}

/// The arccosine of the kit's rule: the arctangent of s over x with s = sqrt((1 + x)(1 - x)).
#[allow(clippy::eq_op)] pub fn acos(x: f64) -> f64 {
    if x != x {
        return x;
    }
    if x > 1.0 || x < -1.0 {
        return f64::NAN;
    }
    let s = unsafe { sqrt((1.0 + x) * (1.0 - x)) };
    dd_to_x87_double(atan2_nonneg(s, x))
}

#[allow(clippy::approx_constant)]
pub const PI: f64 = 3.14159265358979;

/// The launch angle rule: an angle in 1/65536 of a turn, or 0x8000 when there is none.
pub fn launch_angle(gravity: i32, dx: i32, height: i32, dz: i32, speed: i32, angle: f64) -> i32 {
    let g = gravity as f64;
    let horizontal = distance(dx, dz);
    let square = horizontal * horizontal;
    let gh = g * height as f64;
    let hs = (height as f64) * (height as f64);
    let ss = (speed as f64) * (speed as f64);
    let sum = hs + square;
    let disc = ((ss + 2.0 * gh) * ss + hs * (g * g)) * (square * square) - (square * square) * (g * g) * sum;
    if disc < 0.0 {
        return 0x8000;
    }
    let disc = unsafe { sqrt(disc) };
    let sq2 = (ss + gh) * square;
    let sp = speed as f64;
    match solution((disc + sq2) / (2.0 * sum), sp, angle) {
        Some(a) => a,
        None => solution((sq2 - disc) / (2.0 * sum), sp, angle).unwrap_or(0x8000),
    }
}

/// The result of the launch angle rule from one of its two shares, when that solution wins: it lies above `angle` and is at
/// most a quarter of `PI`. A share that isn't above 0 has the solution `PI / 2`, which never wins, nor does a NaN.
///
/// The solution is `acos`, but only its two comparisons and the whole number it is cut to matter. `atan2` of the same
/// arguments is within 2^-50 of the kit's arctangent, so it decides them, unless one is closer than a far wider margin.
fn solution(share: f64, speed: f64, angle: f64) -> Option<i32> {
    const MARGIN: f64 = 1.0 / (1u64 << 40) as f64;
    const PART: f64 = 1.0 / (1u64 << 20) as f64;
    let whole_and_part = |a: f64| {
        let v = a * 32768.0 / PI;
        (v as i32, v - (v as i32) as f64)
    };
    let near = |a: f64, b: f64| a - b < MARGIN && b - a < MARGIN;
    let wins = |a: f64| angle < a && a <= PI / 4.0;
    if share > 0.0 {
        let x = unsafe { sqrt(share) } / speed;
        // the arccosine of 0.707 is above a quarter of `PI`
        if x > 0.707 && x <= 1.0 {
            let a = unsafe { atan2(sqrt((1.0 + x) * (1.0 - x)), x) };
            let (whole, part) = whole_and_part(a);
            if !(near(a, angle) || near(a, PI / 4.0) || part < PART || part > 1.0 - PART) {
                return if wins(a) { Some((whole as i16) as i32) } else { None };
            }
            let a = acos(x);
            if wins(a) {
                return Some((whole_and_part(a).0 as i16) as i32);
            }
        }
    }
    None
}
