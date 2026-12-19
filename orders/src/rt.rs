//! The kit runtime's arithmetic: scaled sine and cosine, the angle of a vector, hypot, sqrt and ftol.

use crate::tables::*;

#[inline(always)]
pub fn scaled_sin(a: i32, s: i32) -> i32 {
    let a = (a as u32) & 0xffff;
    let e = SIN[(((a + 32) >> 7) & 511) as usize] as i64;
    ((e * (s as i64) + 4096) >> 13) as i32
}

#[inline(always)]
pub fn scaled_cos(a: i32, s: i32) -> i32 {
    let a = (a as u32) & 0xffff;
    let e = SIN[(((a + 0x4020) >> 7) & 511) as usize] as i64;
    ((e * (s as i64) + 4096) >> 13) as i32
}

/// Step(a, s) = (-S(a, s), 0, -C(a, s)), each negation wrapping.
#[inline(always)]
pub fn step(a: i32, s: i32) -> (i32, i32, i32) {
    (scaled_sin(a, s).wrapping_neg(), 0, scaled_cos(a, s).wrapping_neg())
}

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
    (if hi >> 31 != 0 { 0u32.wrapping_sub(low) } else { low }) as i32
}

const MANT: u64 = 0xFFFFF_FFFF_FFFF;
const TOP: u64 = 1 << 63;

pub fn sqrt(x: f64) -> f64 {
    let bits = x.to_bits();
    if bits << 1 == 0 {
        return x;
    }
    if bits >> 63 != 0 {
        return f64::from_bits(0xFFF8_0000_0000_0000);
    }
    let e = ((bits >> 52) & 0x7ff) as i32;
    if e == 0x7ff {
        return x;
    }
    let mut m = bits & MANT;
    let mut exp2: i32;
    if e == 0 {
        exp2 = -1074;
        while m & (1 << 52) == 0 {
            m <<= 1;
            exp2 -= 1;
        }
    } else {
        m |= 1 << 52;
        exp2 = e - 1075;
    }
    if exp2 & 1 != 0 {
        m <<= 1;
        exp2 -= 1;
    }
    let mut root: u64 = 0;
    let mut rem: u64 = 0;
    let mut i = 0;
    while i < 56 {
        let pair = if i <= 26 { (m >> (52 - 2 * i)) & 3 } else { 0 };
        rem = (rem << 2) | pair;
        if rem >= ((root << 2) | 1) {
            rem -= (root << 2) | 1;
            root = (root << 1) | 1;
        } else {
            root <<= 1;
        }
        i += 1;
    }
    let mut mm = root >> 3;
    let pair = root & 7;
    if pair > 4 || (pair == 4 && (rem != 0 || (mm & 1) != 0)) {
        mm += 1;
    }
    if mm == 1 << 53 {
        mm >>= 1;
        exp2 += 2;
    }
    f64::from_bits((((exp2 / 2 + 1049) as u64) << 52) | (mm & MANT))
}

// ---- 80-bit style values: a 64-bit mantissa times 2^e ----

#[derive(Clone, Copy)]
pub struct Ext {
    m: u64,
    e: i32,
}

const ZERO: Ext = Ext { m: 0, e: 0 };

fn mul_64(a: u64, b: u64) -> (u64, u64) {
    let a0 = a & 0xffff_ffff;
    let a1 = a >> 32;
    let b0 = b & 0xffff_ffff;
    let b1 = b >> 32;
    let p00 = a0 * b0;
    let p01 = a0 * b1;
    let p10 = a1 * b0;
    let p11 = a1 * b1;
    let mid = (p00 >> 32) + (p01 & 0xffff_ffff) + (p10 & 0xffff_ffff);
    let lo = (p00 & 0xffff_ffff) | (mid << 32);
    let hi = p11 + (p01 >> 32) + (p10 >> 32) + (mid >> 32);
    (hi, lo)
}

fn clz64(v: u64) -> i32 {
    v.leading_zeros() as i32
}

fn ext_from_u128(mut hi: u64, mut lo: u64, e: i32, sticky: bool) -> Ext {
    if hi == 0 && lo == 0 {
        return ZERO;
    }
    let mut s = 0;
    if hi == 0 {
        hi = lo;
        lo = 0;
        s = 64;
    }
    let sh = clz64(hi);
    if sh != 0 {
        hi = (hi << sh) | (lo >> (64 - sh));
        lo <<= sh;
        s += sh;
    }
    let g = lo >> 63;
    let mut r = Ext { m: hi, e: e - s + 64 };
    if g != 0 && (sticky || (lo << 1) != 0 || (r.m & 1) != 0) {
        r.m = r.m.wrapping_add(1);
        if r.m == 0 {
            r.m = TOP;
            r.e += 1;
        }
    }
    r
}

pub fn ext_of_double(d: f64) -> Ext {
    let bits = d.to_bits() & 0x7FFF_FFFF_FFFF_FFFF;
    let mut m = bits & MANT;
    let mut e = (bits >> 52) as i32;
    if bits == 0 {
        return ZERO;
    }
    if e == 0 {
        e = 1;
    } else {
        m |= 1 << 52;
    }
    let sh = clz64(m);
    Ext { m: m << sh, e: e - 1075 - sh }
}

pub fn double_of_ext(x: Ext) -> f64 {
    if x.m == 0 {
        return 0.0;
    }
    let lead = x.e + 63;
    let drop = if lead >= -1022 { 11 } else { 11 + (-1022 - lead) };
    if drop > 64 {
        return 0.0;
    }
    let (mut q, guard, below);
    if drop == 64 {
        q = 0u64;
        guard = x.m >> 63;
        below = (x.m << 1) != 0;
    } else {
        q = x.m >> drop;
        guard = (x.m >> (drop - 1)) & 1;
        below = (x.m & ((1u64 << (drop - 1)) - 1)) != 0;
    }
    if guard != 0 && (below || (q & 1) != 0) {
        q += 1;
    }
    let mut lead = lead;
    let bits;
    if lead >= -1022 {
        if q == 1 << 53 {
            q >>= 1;
            lead += 1;
        }
        if lead > 1023 {
            return f64::from_bits(0x7FF0_0000_0000_0000);
        }
        bits = (((lead + 1023) as u64) << 52) | (q & MANT);
    } else {
        bits = q;
    }
    f64::from_bits(bits)
}

pub fn ext_mul(a: Ext, b: Ext) -> Ext {
    if a.m == 0 || b.m == 0 {
        return ZERO;
    }
    let (hi, lo) = mul_64(a.m, b.m);
    ext_from_u128(hi, lo, a.e + b.e, false)
}

pub fn ext_add(mut a: Ext, mut b: Ext) -> Ext {
    if a.m == 0 {
        return b;
    }
    if b.m == 0 {
        return a;
    }
    if b.e > a.e {
        let t = a;
        a = b;
        b = t;
    }
    let d = a.e - b.e;
    let mut sticky = false;
    let (bh, bl);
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
    ext_from_u128(hi, lo, e, sticky)
}

pub fn ext_div(a: Ext, b: Ext) -> Ext {
    if a.m == 0 {
        return ZERO;
    }
    let mut ma = a.m >> 11;
    let mb = b.m >> 11;
    let mut xa = a.e + 11;
    let xb = b.e + 11;
    if ma < mb {
        ma <<= 1;
        xa -= 1;
    }
    let mut rem = ma;
    let mut q: u64 = 0;
    let mut i = 0;
    while i < 64 {
        q <<= 1;
        if rem >= mb {
            rem -= mb;
            q |= 1;
        }
        rem <<= 1;
        i += 1;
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

#[derive(Clone, Copy)]
struct U128 {
    hi: u64,
    lo: u64,
}

fn u128_ge(a: U128, b: U128) -> bool {
    a.hi > b.hi || (a.hi == b.hi && a.lo >= b.lo)
}

fn u128_sub(a: U128, b: U128) -> U128 {
    U128 { lo: a.lo.wrapping_sub(b.lo), hi: a.hi.wrapping_sub(b.hi).wrapping_sub((a.lo < b.lo) as u64) }
}

fn u128_shl(a: U128, n: u32) -> U128 {
    U128 { hi: (a.hi << n) | (a.lo >> (64 - n)), lo: a.lo << n }
}

pub fn ext_sqrt(a: Ext) -> Ext {
    if a.m == 0 {
        return ZERO;
    }
    let odd = a.e & 1;
    let shift: i32 = if odd != 0 { 65 } else { 66 };
    let mut rem = U128 { hi: 0, lo: 0 };
    let mut root = U128 { hi: 0, lo: 0 };
    let mut i = 0;
    while i < 65 {
        let pos = 128 - 2 * i;
        let mut pair = 0u64;
        if pos - shift >= 0 && pos - shift < 64 {
            pair = (a.m >> (pos - shift)) & 3;
        } else if pos - shift == -1 {
            pair = (a.m << 1) & 3;
        }
        rem = u128_shl(rem, 2);
        rem.lo |= pair;
        let mut cand = u128_shl(root, 2);
        cand.lo |= 1;
        root = u128_shl(root, 1);
        if u128_ge(rem, cand) {
            rem = u128_sub(rem, cand);
            root.lo |= 1;
        }
        i += 1;
    }
    let guard = (root.lo & 1) != 0;
    let sticky = rem.hi != 0 || rem.lo != 0;
    let mut r = Ext { m: (root.hi << 63) | (root.lo >> 1), e: (a.e - shift) / 2 + 1 };
    if guard && (sticky || (r.m & 1) != 0) {
        r.m = r.m.wrapping_add(1);
        if r.m == 0 {
            r.m = TOP;
            r.e += 1;
        }
    }
    r
}

pub fn ext64_to_double(m: u64, e: i32) -> f64 {
    double_of_ext(Ext { m, e })
}

/// The kit's hypot of two finite doubles.
#[allow(clippy::eq_op)] pub fn hypot(x: f64, y: f64) -> f64 {
    let ax = f64::from_bits(x.to_bits() & 0x7FFF_FFFF_FFFF_FFFF);
    let ay = f64::from_bits(y.to_bits() & 0x7FFF_FFFF_FFFF_FFFF);
    if ax == f64::INFINITY || ay == f64::INFINITY {
        return f64::INFINITY;
    }
    if ax != ax {
        return x;
    }
    if ay != ay {
        return y;
    }
    if ax == 0.0 && ay == 0.0 {
        return 0.0;
    }
    let big = if ax > ay { ax } else { ay };
    let eb = ext_of_double(big);
    let ra = double_of_ext(ext_div(ext_of_double(ax), eb));
    let rb = double_of_ext(ext_div(ext_of_double(ay), eb));
    let ea = ext_of_double(ra);
    let eb2 = ext_of_double(rb);
    let sum = double_of_ext(ext_add(ext_mul(ea, ea), ext_mul(eb2, eb2)));
    let root = double_of_ext(ext_sqrt(ext_of_double(sum)));
    double_of_ext(ext_mul(ext_of_double(root), eb))
}

/// hyp(x, y): the kit's hypot of two ints converted to double.
pub fn hyp(x: i32, y: i32) -> f64 {
    hypot(x as f64, y as f64)
}

// ---- double-double atan2 ----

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
    let mut t = 134217729.0 * a;
    let ah = t - (t - a);
    let al = a - ah;
    t = 134217729.0 * b;
    let bh = t - (t - b);
    let bl = b - bh;
    (p, ((ah * bh - p) + ah * bl + al * bh) + al * bl)
}

fn dd_const(w: &[u32], i: usize) -> Dd {
    let k = 4 * i;
    Dd {
        hi: f64::from_bits(((w[k] as u64) << 32) | w[k + 1] as u64),
        lo: f64::from_bits(((w[k + 2] as u64) << 32) | w[k + 3] as u64),
    }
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

fn dd_atan_ratio(n: f64, d: f64) -> Dd {
    if n == 0.0 {
        return dd_from(0.0);
    }
    let k = (n * 16.0 / d + 0.5) as i32;
    let num = dd_add(dd_from(16.0 * n), dd_neg(dd_product(k as f64, d)));
    let den = dd_add(dd_from(16.0 * d), dd_product(k as f64, n));
    let u = dd_div(num, den);
    let w = dd_mul(u, u);
    let mut p = dd_const(&ATAN_SERIES, 11);
    let mut m = 10i32;
    while m >= 0 {
        let c = dd_const(&ATAN_SERIES, m as usize);
        p = dd_add(dd_mul(p, w), c);
        m -= 1;
    }
    let atan_u = dd_mul(u, p);
    let table = dd_const(&ATAN16, k as usize);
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
        let c = dd_const(&PI_HALF, 1);
        a = dd_add(c, dd_neg(dd_atan_ratio(ax, s)));
    }
    if x < 0.0 {
        let c = dd_const(&PI_HALF, 0);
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
        q = 0u64;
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

fn dd_to_x87_double(v: Dd) -> f64 {
    let hb = v.hi.to_bits();
    let lb = v.lo.to_bits();
    if v.hi == 0.0 {
        return 0.0;
    }
    let eh = ((hb >> 52) & 0x7ff) as i32;
    let mh = (hb & ((1u64 << 52) - 1)) | (1u64 << 52);
    let n = mh << 11;
    if v.lo == 0.0 {
        return ext64_to_double(n, eh - 1075 - 11);
    }
    let neg = (lb >> 63) != 0;
    let el = ((lb >> 52) & 0x7ff) as i32;
    let ml = (lb & ((1u64 << 52) - 1)) | (1u64 << 52);
    let shift = (eh - 1075 - 11) - (el - 1075);
    if neg && mh == (1u64 << 52) {
        let r = round_shift(ml, shift + 1);
        if r == 0 {
            return ext64_to_double(n, eh - 1075 - 11);
        }
        return ext64_to_double(0u64.wrapping_sub(r), eh - 1075 - 12);
    }
    let r = round_shift(ml, shift);
    ext64_to_double(if neg { n.wrapping_sub(r) } else { n.wrapping_add(r) }, eh - 1075 - 11)
}

fn round_to_int(v: f64) -> i32 {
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

/// A(x, z): the angle of a vector, kept as a signed 32-bit value (callers take the low 16 bits).
pub fn angle(x: i32, z: i32) -> i32 {
    if x == 0 && z == 0 {
        return 0;
    }
    let a = dd_to_x87_double(dd_atan2_nonneg(if x < 0 { (x as f64) * -1.0 } else { x as f64 }, z as f64));
    let r = round_to_int(a * 10430.37835047);
    if x < 0 {
        r.wrapping_neg()
    } else {
        r
    }
}
