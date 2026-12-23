// The kit's runtime arithmetic (runtime/vectors/README.md, "Rules"), in integers and doubles.
use crate::tables::*;

#[derive(Clone, Copy)]
pub struct Ext {
    pub m: u64,
    pub e: i32,
}

extern "C" {
    #[link_name = "sqrt"]
    fn c_sqrt(x: f64) -> f64;
}

const TOP: u64 = 1 << 63;
const ZERO: Ext = Ext { m: 0, e: 0 };

fn clz(v: u64) -> i32 {
    v.leading_zeros() as i32
}

pub fn fabs(d: f64) -> f64 {
    f64::from_bits(d.to_bits() & 0x7fff_ffff_ffff_ffff)
}

fn ext_from_u128(v: u128, e: i32, sticky: bool) -> Ext {
    if v == 0 {
        return ZERO;
    }
    let lz = v.leading_zeros() as i32;
    let v = v << lz;
    let hi = (v >> 64) as u64;
    let lo = v as u64;
    let mut r = Ext { m: hi, e: e - lz + 64 };
    if (lo >> 63) != 0 && (sticky || (lo << 1) != 0 || (r.m & 1) != 0) {
        r.m = r.m.wrapping_add(1);
        if r.m == 0 {
            r.m = TOP;
            r.e += 1;
        }
    }
    r
}

pub fn ext_of_double(d: f64) -> Ext {
    let bits = d.to_bits() & 0x7fff_ffff_ffff_ffff;
    let mut m = bits & 0xf_ffff_ffff_ffff;
    let mut e = (bits >> 52) as i32;
    if bits == 0 {
        return ZERO;
    }
    if e == 0 {
        e = 1;
    } else {
        m |= 1 << 52;
    }
    let sh = clz(m);
    Ext { m: m << sh, e: e - 1075 - sh }
}

pub fn double_of_ext(x: Ext) -> f64 {
    if x.m == 0 {
        return 0.0;
    }
    let mut lead = x.e + 63;
    let drop = if lead >= -1022 { 11 } else { 11 + (-1022 - lead) };
    if drop > 64 {
        return 0.0;
    }
    let (mut q, guard, below);
    if drop == 64 {
        q = 0u64;
        guard = (x.m >> 63) != 0;
        below = (x.m << 1) != 0;
    } else {
        q = x.m >> drop;
        guard = ((x.m >> (drop - 1)) & 1) != 0;
        below = (x.m & ((1u64 << (drop - 1)) - 1)) != 0;
    }
    if guard && (below || (q & 1) != 0) {
        q += 1;
    }
    let bits;
    if lead >= -1022 {
        if q == (1u64 << 53) {
            q >>= 1;
            lead += 1;
        }
        if lead > 1023 {
            return f64::from_bits(0x7ff0_0000_0000_0000);
        }
        bits = (((lead + 1023) as u64) << 52) | (q & 0xf_ffff_ffff_ffff);
    } else {
        bits = q;
    }
    f64::from_bits(bits)
}

pub fn ext_mul(a: Ext, b: Ext) -> Ext {
    if a.m == 0 || b.m == 0 {
        return ZERO;
    }
    ext_from_u128((a.m as u128) * (b.m as u128), a.e + b.e, false)
}

pub fn ext_add(a: Ext, b: Ext) -> Ext {
    if a.m == 0 {
        return b;
    }
    if b.m == 0 {
        return a;
    }
    let (a, b) = if b.e > a.e { (b, a) } else { (a, b) };
    let d = a.e - b.e;
    let mut sticky = false;
    let (bh, bl): (u64, u64);
    if d >= 128 {
        bh = 0;
        bl = 0;
        sticky = true;
    } else if d >= 64 {
        bh = 0;
        bl = if d == 64 { b.m } else { b.m >> (d - 64) };
        sticky = d > 64 && (b.m & ((1u64 << (d - 64)) - 1)) != 0;
    } else if d == 0 {
        bh = b.m;
        bl = 0;
    } else {
        bh = b.m >> d;
        bl = b.m << (64 - d);
    }
    let mut lo = bl;
    let mut hi = a.m.wrapping_add(bh);
    let mut e = a.e - 64;
    if hi < a.m {
        sticky |= (lo & 1) != 0;
        lo = (lo >> 1) | (hi << 63);
        hi = (hi >> 1) | TOP;
        e += 1;
    }
    ext_from_u128(((hi as u128) << 64) | lo as u128, e, sticky)
}

pub fn ext_div(a: Ext, b: Ext) -> Ext {
    let mut ma = a.m >> 11;
    let mb = b.m >> 11;
    let mut xa = a.e + 11;
    let xb = b.e + 11;
    if a.m == 0 {
        return ZERO;
    }
    if ma < mb {
        ma <<= 1;
        xa -= 1;
    }
    let mut rem = ma;
    let mut q = 0u64;
    for _ in 0..64 {
        q <<= 1;
        if rem >= mb {
            rem -= mb;
            q |= 1;
        }
        rem <<= 1;
    }
    let guard = rem >= mb;
    if guard {
        rem -= mb;
    }
    let sticky = rem != 0;
    let mut r = Ext { m: q, e: xa - xb - 63 };
    if guard && (sticky || (q & 1) != 0) {
        r.m = r.m.wrapping_add(1);
        if r.m == 0 {
            r.m = TOP;
            r.e += 1;
        }
    }
    r
}

pub fn ext_sqrt(a: Ext) -> Ext {
    if a.m == 0 {
        return ZERO;
    }
    let odd = a.e & 1;
    let shift: i32 = if odd != 0 { 65 } else { 66 };
    let mut rem: u128 = 0;
    let mut root: u128 = 0;
    for i in 0..65 {
        let pos = 128 - 2 * i;
        let mut pair: u64 = 0;
        if pos - shift >= 0 && pos - shift < 64 {
            pair = (a.m >> (pos - shift)) & 3;
        } else if pos - shift == -1 {
            pair = (a.m << 1) & 3;
        }
        rem = (rem << 2) | pair as u128;
        let cand = (root << 2) | 1;
        root <<= 1;
        if rem >= cand {
            rem -= cand;
            root |= 1;
        }
    }
    let guard = (root & 1) != 0;
    let sticky = rem != 0;
    let mut r = Ext { m: (root >> 1) as u64, e: (a.e - shift) / 2 + 1 };
    if guard && (sticky || (r.m & 1) != 0) {
        r.m = r.m.wrapping_add(1);
        if r.m == 0 {
            r.m = TOP;
            r.e += 1;
        }
    }
    r
}

/// Correctly rounded square root of a finite non-negative double.
pub fn sqrt(x: f64) -> f64 {
    let bits = x.to_bits();
    if (bits << 1) == 0 {
        return x;
    }
    if (bits >> 63) != 0 {
        return f64::from_bits(0xfff8_0000_0000_0000);
    }
    if (bits >> 52) == 0x7ff {
        return x;
    }
    // f64.sqrt of wasm is correctly rounded
    unsafe { c_sqrt(x) }
}

/// Truncation toward zero to 64 bits, low 32 bits; 0 for NaN, infinity, 2^63 and above.
pub fn ftol(x: f64) -> i32 {
    let b = x.to_bits();
    let lo = b as u32;
    let hi = (b >> 32) as u32;
    let e = ((hi >> 20) & 0x7ff) as i32;
    if e < 1023 || e >= 1023 + 63 {
        return 0;
    }
    let mhi = (hi & 0xfffff) | 0x100000;
    let shift = e - 1075;
    let low: u32 = if shift >= 32 {
        0
    } else if shift >= 0 {
        lo << shift
    } else if shift > -32 {
        (lo >> (-shift)) | (mhi << (32 + shift))
    } else {
        mhi >> (-shift - 32)
    };
    (if (hi >> 31) != 0 { 0u32.wrapping_sub(low) } else { low }) as i32
}

pub fn round_to_int(v: f64) -> i32 {
    if !(v > -4e18 && v < 4e18) {
        return i32::MIN;
    }
    let mut t = v as i64;
    let f = v - (t as f64);
    if v >= 0.0 {
        if f > 0.5 || (f == 0.5 && (t & 1) != 0) {
            t += 1;
        }
    } else if f < -0.5 || (f == -0.5 && (t & 1) != 0) {
        t -= 1;
    }
    if t > 2147483647 || t < -2147483648 {
        return i32::MIN;
    }
    t as i32
}

/// The mantissa (53 bits) and the exponent of a normal positive double.
#[inline(always)]
fn split(d: f64) -> (u64, i32) {
    let b = d.to_bits();
    ((b & 0xf_ffff_ffff_ffff) | (1 << 52), (b >> 52) as i32 - 1075)
}

/// Whether a remainder is so near to `half`, half a unit in the last place, that a rounding to 64 bits before the one
/// to 53 could turn the result: what `hypot_fast` leaves to the exact way.
#[inline(always)]
fn near_half(rem: i64, half: u64) -> bool {
    (rem.unsigned_abs().wrapping_sub(half) as i64).unsigned_abs() <= half >> 9
}

/// `hypot` of two values from 2^-60 to 2^60, `big` the larger, with one operation of the hardware for each step.
///
/// The definition rounds each step twice, to 64 bits and then to 53. That is the one correct rounding to 53 bits unless
/// the exact value of the step lies within a rounding to 64 bits of the middle of two doubles. Each step's exact
/// remainder says how far it is: near the middle (or where the spacing of the doubles changes) this gives None. A
/// remainder is less than 2^63, so its low 64 bits are all of it.
#[inline(always)]
fn hypot_fast(big: f64, small: f64) -> Option<f64> {
    let ok = |d: f64| (d.to_bits() >> 52).wrapping_sub(1023 - 60) < 120;
    if !ok(big) || !ok(small) {
        return None;
    }
    let (mb, eb) = split(big);
    let (ms, es) = split(small);
    // q = small / big, up to 1
    let q = small / big;
    let (mq, eq) = split(q);
    let r = (ms << (es - eq - eb)).wrapping_sub(mq.wrapping_mul(mb)) as i64;
    if near_half(2 * r, mb) || (mq == 1 << 52 && r != 0) {
        return None;
    }
    // s = 1 + q * q, from 1 to 2: p + e is the exact square, s + t the exact 1 + p
    let p = q * q;
    let (mp, ep) = split(p);
    let e = mq.wrapping_mul(mq).wrapping_sub(mp << (ep - 2 * eq)) as i64;
    let unit = f64::from_bits(((2 * eq + 1023) as u64) << 52);
    let s = 1.0 + p;
    let d = (p - (s - 1.0)) + e as f64 * unit;
    const HALF: f64 = 1.0 / 9007199254740992.0;
    if fabs(d) >= HALF * (1.0 - 1.0 / 512.0) || (s >= 2.0 && d != 0.0) {
        return None;
    }
    // the root of s, from 1 to 1.4143
    let root = unsafe { c_sqrt(s) };
    let (m, x) = split(s);
    let (mr, xr) = split(root);
    let r = (m << (x - 2 * xr)).wrapping_sub(mr.wrapping_mul(mr)) as i64;
    if near_half(r, mr) {
        return None;
    }
    let v = root * big;
    let (mv, ev) = split(v);
    let sh = ev - xr - eb;
    let r = mr.wrapping_mul(mb).wrapping_sub(mv << sh) as i64;
    if near_half(r, 1 << (sh - 1)) || (mv == 1 << 52 && r < 0) {
        return None;
    }
    Some(v)
}

#[allow(clippy::eq_op)] pub fn hypot(x: f64, y: f64) -> f64 {
    let ax = fabs(x);
    let ay = fabs(y);
    if ax == f64::INFINITY || ay == f64::INFINITY {
        return f64::INFINITY;
    }
    if x != x {
        return x;
    }
    if y != y {
        return y;
    }
    if ax == 0.0 && ay == 0.0 {
        return 0.0;
    }
    let (big, small) = if ax > ay { (ax, ay) } else { (ay, ax) };
    if small == 0.0 {
        return big;
    }
    if let Some(r) = hypot_fast(big, small) {
        return r;
    }
    hypot_exact(ax, ay, big)
}

/// The definition of `hypot`, for positive values, `big` the larger.
#[inline(never)]
pub fn hypot_exact(ax: f64, ay: f64, big: f64) -> f64 {
    let eb = ext_of_double(big);
    let ra = double_of_ext(ext_div(ext_of_double(ax), eb));
    let rb = double_of_ext(ext_div(ext_of_double(ay), eb));
    let ea = ext_of_double(ra);
    let ebb = ext_of_double(rb);
    let sum = double_of_ext(ext_add(ext_mul(ea, ea), ext_mul(ebb, ebb)));
    let root = double_of_ext(ext_sqrt(ext_of_double(sum)));
    double_of_ext(ext_mul(ext_of_double(root), eb))
}

// ---- double-double -------------------------------------------------------------------------

#[derive(Clone, Copy)]
struct Dd {
    hi: f64,
    lo: f64,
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

fn dd_make(hi: f64, lo: f64) -> Dd {
    let h = hi + lo;
    Dd { hi: h, lo: lo - (h - hi) }
}

fn dd_neg(a: Dd) -> Dd {
    Dd { hi: -a.hi, lo: -a.lo }
}

fn dd_add(a: Dd, b: Dd) -> Dd {
    let (s, mut e) = two_sum(a.hi, b.hi);
    let (t, f) = two_sum(a.lo, b.lo);
    e += t;
    let mut r = dd_make(s, e);
    r.lo += f;
    dd_make(r.hi, r.lo)
}

fn dd_mul(a: Dd, b: Dd) -> Dd {
    let (p, mut e) = two_prod(a.hi, b.hi);
    e += a.hi * b.lo + a.lo * b.hi;
    dd_make(p, e)
}

fn dd_mul_d(a: Dd, b: f64) -> Dd {
    let (p, mut e) = two_prod(a.hi, b);
    e += a.lo * b;
    dd_make(p, e)
}

fn dd_div(a: Dd, b: Dd) -> Dd {
    let q1 = a.hi / b.hi;
    let mut r = dd_add(a, dd_neg(dd_mul_d(b, q1)));
    let q2 = r.hi / b.hi;
    r = dd_add(r, dd_neg(dd_mul_d(b, q2)));
    let q3 = r.hi / b.hi;
    let q = dd_make(q1, q2);
    dd_add(q, dd_make(q3, 0.0))
}

fn dd_from(a: f64) -> Dd {
    Dd { hi: a, lo: 0.0 }
}

fn dd_product(a: f64, b: f64) -> Dd {
    let (hi, lo) = two_prod(a, b);
    Dd { hi, lo }
}

fn dd_const(w: &[u32]) -> Dd {
    Dd {
        hi: f64::from_bits(((w[0] as u64) << 32) | w[1] as u64),
        lo: f64::from_bits(((w[2] as u64) << 32) | w[3] as u64),
    }
}

fn dd_atan_ratio(n: f64, d: f64) -> Dd {
    if n == 0.0 {
        return dd_from(0.0);
    }
    let kv = n * 16.0 / d + 0.5;
    let k = if kv > -1e9 && kv < 1e9 { kv as i32 } else { 0 };
    let kf = k as f64;
    let num = dd_add(dd_from(16.0 * n), dd_neg(dd_product(kf, d)));
    let den = dd_add(dd_from(16.0 * d), dd_product(kf, n));
    let u = dd_div(num, den);
    let w = dd_mul(u, u);
    let mut p = dd_const(&ATAN_SERIES[4 * 11..]);
    let mut m = 10;
    while m >= 0 {
        let c = dd_const(&ATAN_SERIES[4 * m as usize..]);
        p = dd_add(dd_mul(p, w), c);
        m -= 1;
    }
    let atan_u = dd_mul(u, p);
    let table = dd_const(&ATAN16[4 * k as usize..]);
    dd_add(table, atan_u)
}

fn dd_atan2_nonneg(s: f64, x: f64) -> Dd {
    let ax = if x < 0.0 { -x } else { x };
    if s == 0.0 && ax == 0.0 {
        return dd_from(0.0);
    }
    let mut a;
    if s <= ax {
        a = dd_atan_ratio(s, ax);
    } else {
        let c = dd_const(&PI_HALF[4..]);
        a = dd_add(c, dd_neg(dd_atan_ratio(ax, s)));
    }
    if x < 0.0 {
        let c = dd_const(&PI_HALF[0..]);
        a = dd_add(c, dd_neg(a));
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
    let (mut q, rem, half);
    if shift == 64 {
        q = 0;
        rem = v;
        half = 1u64 << 63;
    } else {
        q = v >> shift;
        rem = v & ((1u64 << shift) - 1);
        half = 1u64 << (shift - 1);
    }
    if rem > half || (rem == half && (q & 1) != 0) {
        q += 1;
    }
    q
}

/// The double-double rounded to a 64-bit mantissa (positive hi).
fn dd_to_ext(v: Dd) -> Ext {
    let hb = v.hi.to_bits();
    let lb = v.lo.to_bits();
    if v.hi == 0.0 {
        return ZERO;
    }
    let eh = ((hb >> 52) & 0x7ff) as i32;
    let mh = (hb & 0xf_ffff_ffff_ffff) | (1 << 52);
    let n = mh << 11;
    if v.lo == 0.0 {
        return Ext { m: n, e: eh - 1075 - 11 };
    }
    let neg = (lb >> 63) != 0;
    let el = ((lb >> 52) & 0x7ff) as i32;
    let ml = (lb & 0xf_ffff_ffff_ffff) | (1 << 52);
    let shift = (eh - 1075 - 11) - (el - 1075);
    if neg && mh == (1 << 52) {
        let r = round_shift(ml, shift + 1);
        if r == 0 {
            return Ext { m: n, e: eh - 1075 - 11 };
        }
        return Ext { m: 0u64.wrapping_sub(r), e: eh - 1075 - 12 };
    }
    let r = round_shift(ml, shift);
    Ext { m: if neg { n.wrapping_sub(r) } else { n.wrapping_add(r) }, e: eh - 1075 - 11 }
}

fn dd_to_x87_double(v: Dd) -> f64 {
    double_of_ext(dd_to_ext(v))
}

const RAD_TO_ANGLE: f64 = 10430.37835047;
pub const ANGLE_TO_RAD: f64 = 9.587379924285e-05;

/// `v` rounded to an int as `round_to_int` does it, when a value up to `err` from `v` is sure to round to the same one.
#[inline(always)]
fn round_sure(v: f64, err: f64) -> Option<i32> {
    // |v| is below 2^34
    let t = v as i64;
    let f = fabs(v - t as f64);
    if fabs(f - 0.5) <= err {
        return None;
    }
    let up = (f > 0.5) as i64;
    let t = if v >= 0.0 { t + up } else { t - up };
    Some(if t > 2147483647 || t < -2147483648 { i32::MIN } else { t as i32 })
}

/// The high word of an entry of the double-double tables.
#[inline(always)]
fn hi_word(t: &[u32], i: usize) -> f64 {
    f64::from_bits(((t[4 * i] as u64) << 32) | t[4 * i + 1] as u64)
}

/// atan(n / d) for whole numbers 0 <= n <= d < 2^33, d not 0, to within 1e-15.
#[inline(always)]
fn atan_near(n: f64, d: f64) -> f64 {
    let k = ((n * 16.0 / d + 0.5) as i32 & 31).min(16);
    let kf = k as f64;
    let u = (16.0 * n - kf * d) / (16.0 * d + kf * n);
    let w = u * u;
    let p = 1.0 + w * (-1.0 / 3.0 + w * (1.0 / 5.0 + w * (-1.0 / 7.0 + w * (1.0 / 9.0 + w * (-1.0 / 11.0)))));
    hi_word(&ATAN16, k as usize) + u * p
}

/// The definition of the angle of (`ax`, `z`), `ax` not negative.
#[inline(never)]
pub fn angle_exact(ax: f64, z: f64) -> i32 {
    round_to_int(dd_to_x87_double(dd_atan2_nonneg(ax, z)) * RAD_TO_ANGLE)
}

/// The angle of the vector (x, z): atan2(|x|, z) in 16-bit units, negated for a negative x. The full int.
pub fn angle_of_vector(x: i32, z: i32) -> i32 {
    if x == 0 && z == 0 {
        return 0;
    }
    let ax = if x < 0 { -(x as i64) } else { x as i64 } as f64;
    let zf = z as f64;
    let az = fabs(zf);
    let mut a = if ax <= az { atan_near(ax, az) } else { hi_word(&PI_HALF, 1) - atan_near(az, ax) };
    if z < 0 {
        a = hi_word(&PI_HALF, 0) - a;
    }
    // doubles settle it unless the angle is next to the middle of two units
    let r = match round_sure(a * RAD_TO_ANGLE, 1e-7) {
        Some(r) => r,
        None => angle_exact(ax, zf),
    };
    if x < 0 {
        r.wrapping_neg()
    } else {
        r
    }
}

// ---- sine table ------------------------------------------------------------------------------

pub fn scaled_sine(a: i32, s: i32) -> i32 {
    let e = (((a.wrapping_add(32)) >> 7) & 511) as usize;
    (((SIN[e] as i64) * (s as i64) + 4096) >> 13) as i32
}

pub fn scaled_cosine(a: i32, s: i32) -> i32 {
    let e = (((a.wrapping_add(0x4020)) >> 7) & 511) as usize;
    (((SIN[e] as i64) * (s as i64) + 4096) >> 13) as i32
}

// ---- rotating a point -------------------------------------------------------------------------

fn dd_sincos(theta: f64) -> (Dd, Dd) {
    // Taylor series, theta the exact double.
    let x = dd_from(theta);
    let x2 = dd_product(theta, theta);
    let mut sin = x;
    let mut cos = dd_from(1.0);
    let mut ts = x;
    let mut tc = dd_from(1.0);
    let mut n = 1.0f64;
    let mut i = 0;
    while i < 30 {
        tc = dd_neg(dd_div(dd_mul(tc, x2), dd_from((2.0 * n - 1.0) * (2.0 * n))));
        ts = dd_neg(dd_div(dd_mul(ts, x2), dd_from((2.0 * n) * (2.0 * n + 1.0))));
        cos = dd_add(cos, tc);
        sin = dd_add(sin, ts);
        n += 1.0;
        i += 1;
        // the rest are below double-double precision
        if tc.hi.abs() < 1e-45 && ts.hi.abs() < 1e-45 {
            break;
        }
    }
    (sin, cos)
}

/// |x| * m * 2^e rounded to a double (single rounding), sign applied.
fn mul_ext(x: i32, m: u64, e: i32, neg: bool) -> f64 {
    if x == 0 || m == 0 {
        return 0.0;
    }
    let ax = if x < 0 { (x as i64).unsigned_abs() } else { x as u64 };
    let p = (ax as u128) * (m as u128);
    let l = 128 - p.leading_zeros() as i32;
    let (mant, ex): (u64, i32);
    if l <= 53 {
        mant = p as u64;
        ex = e;
    } else {
        let sh = l - 53;
        let q = (p >> sh) as u64;
        let rem = p & ((1u128 << sh) - 1);
        let half = 1u128 << (sh - 1);
        let mut q2 = q;
        if rem > half || (rem == half && (q & 1) != 0) {
            q2 += 1;
        }
        mant = q2;
        ex = e + sh;
    }
    let scale = f64::from_bits(((ex + 1023) as u64) << 52);
    let v = (mant as f64) * scale;
    if neg != (x < 0) {
        -v
    } else {
        v
    }
}

fn dd_signed_ext(v: Dd) -> (Ext, bool) {
    if v.hi < 0.0 {
        (dd_to_ext(dd_neg(v)), true)
    } else {
        (dd_to_ext(v), false)
    }
}

/// The sine and cosine of `theta`, |theta| < 3.2, to within 1e-15.
#[inline(always)]
fn sincos_near(theta: f64) -> (f64, f64) {
    let half = hi_word(&PI_HALF, 1);
    let k = (theta / half + if theta < 0.0 { -0.5 } else { 0.5 }) as i32;
    let r = theta - k as f64 * half;
    let w = r * r;
    let s = r * (1.0 + w * (-1.0 / 6.0 + w * (1.0 / 120.0 + w * (-1.0 / 5040.0 + w * (1.0 / 362880.0
        + w * (-1.0 / 39916800.0 + w * (1.0 / 6227020800.0 + w * (-1.0 / 1307674368000.0))))))));
    let c = 1.0 + w * (-1.0 / 2.0 + w * (1.0 / 24.0 + w * (-1.0 / 720.0 + w * (1.0 / 40320.0 + w * (-1.0 / 3628800.0
        + w * (1.0 / 479001600.0 + w * (-1.0 / 87178291200.0 + w * (1.0 / 20922789888000.0))))))));
    match k & 3 {
        0 => (s, c),
        1 => (c, -s),
        2 => (-s, -c),
        _ => (-c, s),
    }
}

pub fn rotate_point(angle: i32, x: i32, z: i32) -> (i32, i32) {
    if angle == 0 {
        return (x, z);
    }
    let t = (angle as i16) as i32;
    let theta = (t as f64) * ANGLE_TO_RAD;
    // doubles settle it unless a coordinate is next to the middle of two ints
    let (s, c) = sincos_near(theta);
    let (fx, fz) = (x as f64, z as f64);
    let err = (fabs(fx) + fabs(fz)) * 1e-14 + 1e-9;
    if let (Some(rx), Some(rz)) = (round_sure(fx * c - fz * s, err), round_sure(fz * c + fx * s, err)) {
        return (rx, rz);
    }
    rotate_exact(theta, x, z)
}

/// The definition of the rotation, by an angle in radians.
#[inline(never)]
pub fn rotate_exact(theta: f64, x: i32, z: i32) -> (i32, i32) {
    let (s, c) = dd_sincos(theta);
    let (se, sneg) = dd_signed_ext(s);
    let (ce, cneg) = dd_signed_ext(c);
    let xc = mul_ext(x, ce.m, ce.e, cneg);
    let zc = mul_ext(z, ce.m, ce.e, cneg);
    let xs = mul_ext(x, se.m, se.e, sneg);
    let zs = mul_ext(z, se.m, se.e, sneg);
    (round_to_int(xc - zs), round_to_int(zc + xs))
}
