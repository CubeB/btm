//! Bit-exact maths of the scripts module: rotation of a point, angle of a vector, hypot and the
//! double to int conversion, after `runtime/` of the kit (MIT licence, `runtime/LICENSE`).

const RAD_TO_ANGLE16: u64 = 0x40c45f306dc9c78a;
const ANGLE16_TO_RAD: u64 = 0x3f1921fb54442c5a;

const ATAN_SIXTEENTHS: [[u64; 2]; 17] = [
    [0x0000000000000000, 0x0000000000000000],
    [0x3faff55bb72cfdea, 0xbc3c934d86d23f1d],
    [0x3fbfd5ba9aac2f6e, 0xbc4cd37686760c17],
    [0x3fc7b97b4bce5b02, 0x3c5347b0b4f881ca],
    [0x3fcf5b75f92c80dd, 0x3c68ab6e3cf7afbd],
    [0x3fd362773707ebcc, 0xbc6963a544b672d8],
    [0x3fd6f61941e4def1, 0xbc7c63aae6f6e918],
    [0x3fda64eec3cc23fd, 0xbc724dec1b50b7ff],
    [0x3fddac670561bb4f, 0x3c7a2b7f222f65e2],
    [0x3fe0657e94db30d0, 0xbc7d5b495f6349e6],
    [0x3fe1e00babdefeb4, 0xbc5928df287a668f],
    [0x3fe345f01cce37bb, 0x3c81021137c71102],
    [0x3fe4978fa3269ee1, 0x3c72419a87f2a458],
    [0x3fe5d58987169b18, 0x3c60028e4bc5e7ca],
    [0x3fe700a7c5784634, 0xbc78c34d25aadef6],
    [0x3fe819d0b7158a4d, 0xbc7bf76229d3b917],
    [0x3fe921fb54442d18, 0x3c81a62633145c07],
];

const ATAN_SERIES: [[u64; 2]; 12] = [
    [0x3ff0000000000000, 0x0000000000000000],
    [0xbfd5555555555555, 0xbc75555555555555],
    [0x3fc999999999999a, 0xbc6999999999999a],
    [0xbfc2492492492492, 0xbc62492492492492],
    [0x3fbc71c71c71c71c, 0x3c5c71c71c71c71c],
    [0xbfb745d1745d1746, 0x3c4745d1745d1746],
    [0x3fb3b13b13b13b14, 0xbc53b13b13b13b14],
    [0xbfb1111111111111, 0xbc31111111111111],
    [0x3fae1e1e1e1e1e1e, 0x3c2e1e1e1e1e1e1e],
    [0xbfaaf286bca1af28, 0xbc4af286bca1af28],
    [0x3fa8618618618618, 0x3c48618618618618],
    [0xbfa642c8590b2164, 0xbc3642c8590b2164],
];

const PI_PI_HALF: [[u64; 2]; 2] = [
    [0x400921fb54442d18, 0x3ca1a62633145c07],
    [0x3ff921fb54442d18, 0x3c91a62633145c07],
];

/// (80-bit mantissa, biased exponent)

#[derive(Clone, Copy)]
struct Ext {
    m: u64,
    e: i32,
}

const TOP: u64 = 1 << 63;
const ZERO_EXT: Ext = Ext { m: 0, e: 0 };

fn ext_from_u128(v: u128, e: i32, sticky: bool) -> Ext {
    if v == 0 {
        return ZERO_EXT;
    }
    let s = v.leading_zeros() as i32;
    let v = v << s;
    let hi = (v >> 64) as u64;
    let lo = v as u64;
    let mut r = Ext { m: hi, e: e - s + 64 };
    let g = lo >> 63 != 0;
    if g && (sticky || (lo << 1) != 0 || (r.m & 1) != 0) {
        r.m = r.m.wrapping_add(1);
        if r.m == 0 {
            r.m = TOP;
            r.e += 1;
        }
    }
    r
}

fn ext_of_double(d: u64) -> Ext {
    let bits = d & 0x7fff_ffff_ffff_ffff;
    let mut m = bits & 0xf_ffff_ffff_ffff;
    let mut e = (bits >> 52) as i32;
    if bits == 0 {
        return ZERO_EXT;
    }
    if e == 0 {
        e = 1;
    } else {
        m |= 1 << 52;
    }
    let sh = m.leading_zeros() as i32;
    Ext { m: m << sh, e: e - 1075 - sh }
}

fn double_of_ext(x: Ext) -> u64 {
    if x.m == 0 {
        return 0;
    }
    let mut lead = x.e + 63;
    let drop = if lead >= -1022 { 11 } else { 11 + (-1022 - lead) };
    if drop > 64 {
        return 0;
    }
    let (mut q, guard, below);
    if drop == 64 {
        q = 0u64;
        guard = x.m >> 63 != 0;
        below = (x.m << 1) != 0;
    } else {
        q = x.m >> drop;
        guard = (x.m >> (drop - 1)) & 1 != 0;
        below = (x.m & ((1u64 << (drop - 1)) - 1)) != 0;
    }
    if guard && (below || (q & 1) != 0) {
        q += 1;
    }
    if lead >= -1022 {
        if q == 1 << 53 {
            q >>= 1;
            lead += 1;
        }
        if lead > 1023 {
            return 0x7ff0_0000_0000_0000;
        }
        (((lead + 1023) as u64) << 52) | (q & 0xf_ffff_ffff_ffff)
    } else {
        q
    }
}

fn ext_mul(a: Ext, b: Ext) -> Ext {
    if a.m == 0 || b.m == 0 {
        return ZERO_EXT;
    }
    ext_from_u128((a.m as u128) * (b.m as u128), a.e + b.e, false)
}

fn ext_add(mut a: Ext, mut b: Ext) -> Ext {
    if a.m == 0 {
        return b;
    }
    if b.m == 0 {
        return a;
    }
    if b.e > a.e {
        core::mem::swap(&mut a, &mut b);
    }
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
    let (mut hi, carry) = a.m.overflowing_add(bh);
    let mut e = a.e - 64;
    if carry {
        sticky |= lo & 1 != 0;
        lo = (lo >> 1) | (hi << 63);
        hi = (hi >> 1) | TOP;
        e += 1;
    }
    ext_from_u128(((hi as u128) << 64) | lo as u128, e, sticky)
}

fn ext_div(a: Ext, b: Ext) -> Ext {
    if a.m == 0 {
        return ZERO_EXT;
    }
    let mut ma = a.m >> 11;
    let mb = b.m >> 11;
    let mut q = 0u64;
    let mut xa = a.e + 11;
    let xb = b.e + 11;
    if ma < mb {
        ma <<= 1;
        xa -= 1;
    }
    let mut rem = ma;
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

fn ext_sqrt(a: Ext) -> Ext {
    if a.m == 0 {
        return ZERO_EXT;
    }
    let odd = a.e & 1;
    let shift: i32 = if odd != 0 { 65 } else { 66 };
    let mut rem: u128 = 0;
    let mut root: u128 = 0;
    for i in 0..65 {
        let pos = 128 - 2 * i;
        let mut pair = 0u64;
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
    let guard = root & 1 != 0;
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


pub fn bx_ftol(x: u64) -> i32 {
    let lo = x as u32;
    let hi = (x >> 32) as u32;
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
        (lo >> -shift) | (mhi << (32 + shift))
    } else {
        mhi >> (-shift - 32)
    };
    (if hi >> 31 != 0 { 0u32.wrapping_sub(low) } else { low }) as i32
}

/// `v` truncated toward zero, for a finite `v` of magnitude below 2^63 (no saturating conversion).
fn trunc64(v: f64) -> i64 {
    let b = v.to_bits();
    let e = ((b >> 52) & 0x7ff) as i32;
    if e < 1023 {
        return 0;
    }
    let m = (b & 0xf_ffff_ffff_ffff) | (1 << 52);
    let sh = e - 1075;
    let a = if sh >= 0 { m << (sh as u32) } else { m >> ((-sh) as u32) } as i64;
    if (b >> 63) != 0 {
        a.wrapping_neg()
    } else {
        a
    }
}

/// `v` rounded to the nearest int, ties to even; `i32::MIN` when that is not an int (NaN included).
pub fn round_to_int(v: f64) -> i32 {
    // Below 2^52 in magnitude, adding and taking away 2^52 rounds to an integer, to nearest with ties to even (the
    // only rounding of wasm's arithmetic), and exactly so: the sum's unit in the last place is 1. From 2^52 on, `v`
    // is an integer already.
    const TWO52: f64 = 4503599627370496.0;
    let r = if v >= 0.0 {
        if v < TWO52 { (v + TWO52) - TWO52 } else { v }
    } else if v > -TWO52 {
        (v - TWO52) + TWO52
    } else {
        v
    };
    if r >= -2147483648.0 && r <= 2147483647.0 {
        r as i32
    } else {
        i32::MIN
    }
}

/// The product of the int x and the 64-bit mantissa (hi:lo) with the sign/exponent word, rounded to 53 bits.
pub fn mul_ext(x: i32, mant_hi: u32, mant_lo: u32, sign_exp: u32) -> u64 {
    if x == 0 {
        return 0;
    }
    let ax: u32 = if x < 0 { 0u32.wrapping_sub(x as u32) } else { x as u32 };
    let neg = (x < 0) != ((sign_exp & 0x8000) != 0);
    let phi = ax as u64 * mant_hi as u64;
    let plo = ax as u64 * mant_lo as u64;
    let carry = phi + (plo >> 32);
    let low32 = plo & 0xffff_ffff;
    let sh = (64 - carry.leading_zeros() as i32) - 32;
    let top = (carry << (32 - sh)) | (low32 >> sh);
    let sticky = low32 & ((1u64 << sh) - 1);
    let mut r = top >> 11;
    let rem = top & 0x7ff;
    if rem > 0x400 || (rem == 0x400 && (sticky != 0 || (r & 1) != 0)) {
        r += 1;
    }
    let mut exp = (sign_exp & 0x7fff) as i32 - 16383 + sh;
    if r == 1 << 53 {
        r >>= 1;
        exp += 1;
    }
    let mut hi = (((exp + 1023) as u32) << 20) | ((r >> 32) as u32 & 0xfffff);
    if neg {
        hi |= 0x8000_0000;
    }
    ((hi as u64) << 32) | (r & 0xffff_ffff)
}


#[derive(Clone, Copy)]
struct Dd {
    hi: f64,
    lo: f64,
}

fn fb(b: u64) -> f64 {
    f64::from_bits(b)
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

fn dd_of(a: f64) -> Dd {
    Dd { hi: a, lo: 0.0 }
}

fn dd_const(w: [u64; 2]) -> Dd {
    Dd { hi: fb(w[0]), lo: fb(w[1]) }
}

fn dd_product(a: f64, b: f64) -> Dd {
    let (hi, lo) = two_prod(a, b);
    Dd { hi, lo }
}

fn dd_atan_ratio(n: f64, d: f64) -> Dd {
    if n == 0.0 {
        return dd_of(0.0);
    }
    let k = trunc64(n * 16.0 / d + 0.5) as i32;
    let k = k.clamp(0, 16);
    let num = dd_add(dd_of(16.0 * n), dd_neg(dd_product(k as f64, d)));
    let den = dd_add(dd_of(16.0 * d), dd_product(k as f64, n));
    let u = dd_div(num, den);
    let w = dd_mul(u, u);
    let mut p = dd_const(ATAN_SERIES[11]);
    for m in (0..=10).rev() {
        p = dd_add(dd_mul(p, w), dd_const(ATAN_SERIES[m]));
    }
    let atan_u = dd_mul(u, p);
    dd_add(dd_const(ATAN_SIXTEENTHS[k as usize]), atan_u)
}

fn dd_atan2_nonneg(s: f64, x: f64) -> Dd {
    let ax = if x < 0.0 { -x } else { x };
    if s == 0.0 && ax == 0.0 {
        return dd_of(0.0);
    }
    let mut a;
    if s <= ax {
        a = dd_atan_ratio(s, ax);
    } else {
        a = dd_add(dd_const(PI_PI_HALF[1]), dd_neg(dd_atan_ratio(ax, s)));
    }
    if x < 0.0 {
        a = dd_add(dd_const(PI_PI_HALF[0]), dd_neg(a));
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

fn dd_to_x87_double(v: Dd) -> u64 {
    let hb = v.hi.to_bits();
    let lb = v.lo.to_bits();
    if v.hi == 0.0 {
        return 0;
    }
    let eh = ((hb >> 52) & 0x7ff) as i32;
    let mh = (hb & ((1 << 52) - 1)) | (1 << 52);
    let n = mh << 11;
    let ex = |m: u64, e: i32| double_of_ext(Ext { m, e });
    if v.lo == 0.0 {
        return ex(n, eh - 1075 - 11);
    }
    let neg = lb >> 63 != 0;
    let el = ((lb >> 52) & 0x7ff) as i32;
    let ml = (lb & ((1 << 52) - 1)) | (1 << 52);
    let shift = (eh - 1075 - 11) - (el - 1075);
    if neg && mh == 1 << 52 {
        let r = round_shift(ml, shift + 1);
        if r == 0 {
            return ex(n, eh - 1075 - 11);
        }
        return ex(0u64.wrapping_sub(r), eh - 1075 - 12);
    }
    let r = round_shift(ml, shift);
    ex(if neg { n.wrapping_sub(r) } else { n.wrapping_add(r) }, eh - 1075 - 11)
}

pub fn angle_of_vector(x: i32, z: i32) -> i32 {
    if x == 0 && z == 0 {
        return 0;
    }
    let s = (x as i64).abs() as f64;
    let a = dd_to_x87_double(dd_atan2_nonneg(s, z as f64));
    let v = fb(a) * fb(RAD_TO_ANGLE16);
    let r = round_to_int(v);
    if x < 0 {
        r.wrapping_neg()
    } else {
        r
    }
}


pub fn hypot_bits(xb: u64, yb: u64) -> u64 {
    let inf = 0x7ff0_0000_0000_0000u64;
    let is_inf = |b: u64| (b & 0x7fff_ffff_ffff_ffff) == inf;
    let is_nan = |b: u64| (b & 0x7fff_ffff_ffff_ffff) > inf;
    if is_inf(xb) || is_inf(yb) {
        return inf;
    }
    if is_nan(xb) {
        return xb;
    }
    if is_nan(yb) {
        return yb;
    }
    let ax = xb & 0x7fff_ffff_ffff_ffff;
    let ay = yb & 0x7fff_ffff_ffff_ffff;
    if ax == 0 && ay == 0 {
        return 0;
    }
    let big = if fb(ax) >= fb(ay) { ax } else { ay };
    let eb = ext_of_double(big);
    let ra = double_of_ext(ext_div(ext_of_double(ax), eb));
    let rb = double_of_ext(ext_div(ext_of_double(ay), eb));
    let (ea, ebb) = (ext_of_double(ra), ext_of_double(rb));
    let sum = double_of_ext(ext_add(ext_mul(ea, ea), ext_mul(ebb, ebb)));
    let root = double_of_ext(ext_sqrt(ext_of_double(sum)));
    double_of_ext(ext_mul(ext_of_double(root), eb))
}


// ---------------------------------------------------------------- sine and cosine of an angle at 64 bits

/// Sine and cosine of a 16-bit angle as 64-bit mantissas with a sign/exponent word (the 80-bit
/// value of the kit's sin/cos table): (mantissa, sign/exponent) each.
#[derive(Clone, Copy)]
pub struct Trig {
    pub angle: u16,
    pub valid: bool,
    pub sm: u64,
    pub se: u32,
    pub cm: u64,
    pub ce: u32,
    /// The same two to the nearest 2^-`TURN_FRAC`, for `turn`.
    sf: i64,
    cf: i64,
}

pub const NO_TRIG: Trig = Trig { angle: 0, valid: false, sm: 0, se: 0, cm: 0, ce: 0, sf: 0, cf: 0 };

const FRAC: u32 = 120;

/// The 128-bit product of two 64-bit words, from 32-bit halves: a `u128` product is a call to `__multi3` in wasm.
#[inline(always)]
const fn mul64(a: u64, b: u64) -> u128 {
    const M: u64 = 0xffff_ffff;
    let (a0, a1, b0, b1) = (a & M, a >> 32, b & M, b >> 32);
    let (p00, p01, p10, p11) = (a0 * b0, a0 * b1, a1 * b0, a1 * b1);
    let mid = (p00 >> 32) + (p01 & M) + (p10 & M);
    let lo = (p00 & M) | (mid << 32);
    let hi = p11 + (p01 >> 32) + (p10 >> 32) + (mid >> 32);
    ((hi as u128) << 64) | lo as u128
}

const fn mulq(a: u128, b: u128) -> u128 {
    let (a0, a1) = (a as u64, (a >> 64) as u64);
    let (b0, b1) = (b as u64, (b >> 64) as u64);
    let p00 = mul64(a0, b0);
    let mid = mul64(a0, b1) + mul64(a1, b0);
    let p11 = mul64(a1, b1);
    let (lo, c) = p00.overflowing_add(mid << 64);
    let hi = p11 + (mid >> 64) + c as u128;
    (hi << (128 - FRAC)) | (lo >> FRAC)
}

/// The magnitude of an angle `u` (0 to 32768) as the kit's table takes it: the double nearest to its radians.
const fn radians(u: i32) -> f64 {
    u as f64 * f64::from_bits(ANGLE16_TO_RAD)
}

/// Sine and cosine of `radians(u)` with `FRAC` bits of fraction, by their Taylor series.
pub const fn series(u: i32) -> [i128; 2] {
    if u == 0 {
        return [0, 1 << FRAC];
    }
    let bits = radians(u).to_bits();
    let e = ((bits >> 52) & 0x7ff) as i32;
    let mant = (bits & 0xf_ffff_ffff_ffff) | (1 << 52);
    let x: u128 = (mant as u128) << ((e - 1075 + FRAC as i32) as u32);
    let x2 = mulq(x, x);
    let one: u128 = 1 << FRAC;
    let (mut s, mut c) = (x as i128, one as i128);
    let (mut st, mut ct) = (x, one);
    let mut n = 1u128;
    loop {
        ct = mulq(ct, x2) / ((2 * n - 1) * (2 * n));
        st = mulq(st, x2) / ((2 * n) * (2 * n + 1));
        if ct == 0 && st == 0 {
            return [s, c];
        }
        if n & 1 == 1 {
            c -= ct as i128;
            s -= st as i128;
        } else {
            c += ct as i128;
            s += st as i128;
        }
        n += 1;
    }
}

const fn series_table(step: i32) -> [[i128; 2]; 129] {
    let mut t = [[0; 2]; 129];
    let mut i = 0;
    while i < 129 {
        t[i] = series(i as i32 * step);
        i += 1;
    }
    t
}

/// The sines and cosines of the angles 0, 256, ..., 32768 and of 0 to 128, computed when the module is built.
static COARSE: [[i128; 2]; 129] = series_table(256);
static FINE: [[i128; 2]; 129] = series_table(1);

/// `a * b` with `FRAC` bits of fraction, both from 0 to 1. The product of the low words, below 2^-112, is left out: it is
/// 0 when either is 0 or 1, so an angle found in a table keeps its entry's bits.
#[inline(always)]
fn mul_unit(a: u128, b: u128) -> i128 {
    let (a0, a1) = (a as u64, (a >> 64) as u64);
    let (b0, b1) = (b as u64, (b >> 64) as u64);
    let mid = mul64(a0, b1) + mul64(a1, b0);
    ((mul64(a1, b1) << (128 - FRAC)) + (mid >> (FRAC - 64))) as i128
}

/// A value with `FRAC` bits of fraction rounded to a 64-bit mantissa, to nearest with ties to even. Its shifts are of
/// 64-bit words, since a variable `u128` shift is a call in wasm.
#[inline(always)]
pub fn to_x87(v: u128, neg: bool) -> (u64, u32) {
    if v == 0 {
        return (0, 0);
    }
    let (mut hi, mut lo) = ((v >> 64) as u64, v as u64);
    let mut len = 128;
    if hi == 0 {
        (hi, lo) = (lo, 0);
        len = 64;
    }
    let z = hi.leading_zeros();
    len -= z as i32;
    if z != 0 {
        hi = (hi << z) | (lo >> (64 - z));
        lo <<= z;
    }
    if lo > TOP || (lo == TOP && hi & 1 != 0) {
        hi = hi.wrapping_add(1);
        if hi == 0 {
            hi = TOP;
            len += 1;
        }
    }
    (hi, (len - FRAC as i32 - 1 + 16383) as u32 | if neg { 0x8000 } else { 0 })
}

/// The sine and cosine of an angle: those of the nearest multiple of 256 and of the rest, joined by the addition
/// theorem. `radians` rounds, so the radians of the parts miss those of the angle by some 2^-53, and `d`, that
/// difference, turns the result by as much. `valuetest` compares every angle with the series of the whole angle.
pub fn trig(angle: u16) -> Trig {
    let t = angle as i16 as i32;
    let u = t.abs();
    let i = (u + 128) >> 8;
    let r = u - (i << 8);
    let [sa, ca] = COARSE[i as usize];
    let [sb, cb] = FINE[r.unsigned_abs() as usize];
    let ca_abs = ca.unsigned_abs();
    let (sc, cs) = (mul_unit(sa as u128, cb as u128), mul_unit(ca_abs, sb as u128));
    let (cc, ss) = (mul_unit(ca_abs, cb as u128), mul_unit(sa as u128, sb as u128));
    let mut sv = if (ca < 0) != (r < 0) { sc - cs } else { sc + cs };
    let mut cv = (if ca < 0 { -cc } else { cc }) - if r < 0 { -ss } else { ss };
    let rest = radians(r.abs());
    // each difference is exact: of nearby doubles, or of 0
    let d = (radians(u) - radians(i << 8)) - if r < 0 { -rest } else { rest };
    if d != 0.0 {
        // the parts' values to 53 bits are enough for so small a turn; 2^-60 of it is `FRAC`'s unit
        const UNIT: f64 = 1.0 / (1u64 << 60) as f64;
        let scaled = d * (1u64 << 50) as f64 * (1u64 << 60) as f64;
        let (sf, cf) = ((sv >> 60) as i64 as f64 * UNIT, (cv >> 60) as i64 as f64 * UNIT);
        sv += (trunc64(cf * scaled) as i128) << (FRAC - 110);
        cv -= (trunc64(sf * scaled) as i128) << (FRAC - 110);
    }
    let (sm, se) = to_x87(sv.unsigned_abs(), (sv < 0) != (t < 0));
    let (cm, ce) = to_x87(cv.unsigned_abs(), cv < 0);
    let near = |v: i128, neg: bool| {
        let f = ((v + (1 << (FRAC - TURN_FRAC - 1))) >> (FRAC - TURN_FRAC)) as i64;
        if neg { -f } else { f }
    };
    Trig { angle, valid: true, sm, se, cm, ce, sf: near(sv, t < 0), cf: near(cv, false) }
}

/// A direct-mapped cache of `trig`, for one call.
pub struct TrigCache {
    pub e: [Trig; 16],
}

impl TrigCache {
    pub const fn new() -> TrigCache {
        TrigCache { e: [NO_TRIG; 16] }
    }
    pub fn get(&mut self, angle: u16) -> Trig {
        let k = (angle as usize ^ (angle as usize >> 4)) & 15;
        if !(self.e[k].valid && self.e[k].angle == angle) {
            self.e[k] = trig(angle);
        }
        self.e[k]
    }
}

/// The kit's `rotate_point`. The module turns points with `Rot3`; `mathtest/` checks this against the kit's vectors.
#[allow(dead_code)]
pub fn rotate_point(c: &mut TrigCache, angle: u16, x: i32, z: i32) -> (i32, i32) {
    if angle == 0 {
        return (x, z);
    }
    turn(&c.get(angle), x, z)
}

const TURN_FRAC: u32 = 36;
/// The coordinates `turn` takes in fixed point: 1024 map pixels to either side.
const TURN_REACH: i32 = 1 << 26;

/// `rotate_point` by an angle not 0 whose sine and cosine are `t`.
///
/// `turn_exact` gives the integers nearest to two sums, each off its true value by less than 2^-25 with coordinates below
/// 2^26. The fixed-point sum here is off by at most 2 * 2^26 * 2^-37 = 2^-10. When it lies further than both errors
/// from the midpoint of two integers, both sums round to the same one; when it does not, `turn_exact` decides.
#[inline(always)]
pub fn turn(t: &Trig, x: i32, z: i32) -> (i32, i32) {
    const HALF: i64 = 1 << (TURN_FRAC - 1);
    const DOUBT: i64 = (1 << (TURN_FRAC - 10)) + (1 << (TURN_FRAC - 24));
    // `v` holds the sum plus a half: its fraction is within `DOUBT` of 0 or 1 near a midpoint
    let sure = |v: i64| (v.wrapping_sub(DOUBT) & ((1 << TURN_FRAC) - 1)) < (1 << TURN_FRAC) - 2 * DOUBT;
    let near = |v: i32| (v.wrapping_add(TURN_REACH) as u32) < 2 * TURN_REACH as u32;
    if near(x) && near(z) {
        let (xl, zl) = (x as i64, z as i64);
        let a = xl * t.cf - zl * t.sf + HALF;
        let b = zl * t.cf + xl * t.sf + HALF;
        if sure(a) && sure(b) {
            return ((a >> TURN_FRAC) as i32, (b >> TURN_FRAC) as i32);
        }
    }
    turn_exact(t, x, z)
}

/// `turn` by the kit's arithmetic: each product to 53 bits, then their sum, then the nearest integer.
#[cold]
#[inline(never)]
pub fn turn_exact(t: &Trig, x: i32, z: i32) -> (i32, i32) {
    let m = |v: i32, mant: u64, se: u32| f64::from_bits(mul_ext(v, (mant >> 32) as u32, mant as u32, se));
    let xc = m(x, t.cm, t.ce);
    let zc = m(z, t.cm, t.ce);
    let xs = m(x, t.sm, t.se);
    let zs = m(z, t.sm, t.se);
    (round_to_int(xc - zs), round_to_int(zc + xs))
}

/// The three-angle rotation of a point: bank on (x, y), pitch on (y, z), heading on (x, z).
pub fn rotate3(c: &mut TrigCache, p: [i32; 3], bank: u16, heading: u16, pitch: u16) -> [i32; 3] {
    Rot3::new(c, bank, heading, pitch).apply(p)
}

/// `rotate3` by three angles, their sines and cosines looked up once for the many points a pose turns by them.
pub struct Rot3 {
    bank: Option<Trig>,
    heading: Option<Trig>,
    pitch: Option<Trig>,
}

impl Rot3 {
    pub fn new(c: &mut TrigCache, bank: u16, heading: u16, pitch: u16) -> Rot3 {
        let mut get = |a: u16| if a == 0 { None } else { Some(c.get(a)) };
        Rot3 { bank: get(bank), heading: get(heading), pitch: get(pitch) }
    }

    #[inline(always)]
    pub fn apply(&self, p: [i32; 3]) -> [i32; 3] {
        let (x, y) = match &self.bank { Some(t) => turn(t, p[0], p[1]), None => (p[0], p[1]) };
        let (y, z) = match &self.pitch { Some(t) => turn(t, y, p[2]), None => (y, p[2]) };
        let (x, z) = match &self.heading { Some(t) => turn(t, x, z), None => (x, z) };
        [x, y, z]
    }
}

/// COB's DIV, `b / a`: 0 for a divisor of 0, and the most negative value over -1 wraps to itself, so a faulty script runs
/// on alike on every machine (specs/scripts.md, section 5).
#[inline(always)]
pub fn cob_div(b: i32, a: i32) -> i32 {
    if a == 0 {
        0
    } else {
        b.wrapping_div(a)
    }
}

pub fn ftol(d: f64) -> i32 {
    bx_ftol(d.to_bits())
}

pub fn hypot(x: f64, y: f64) -> f64 {
    f64::from_bits(hypot_bits(x.to_bits(), y.to_bits()))
}
