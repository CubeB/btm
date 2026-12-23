// The kit runtime's fixed-point and floating-point maths that the units module calls (runtime/vectors/README.md, "Rules").
// SPDX-License-Identifier: MIT

use crate::sine::sine;

/// scaled_sine and scaled_cosine share the table; `a` is the angle plus the quarter-turn bias.
#[inline(always)]
pub fn scaled_cosine(a: u32, scale: i32) -> i32 {
    let e = sine(((a.wrapping_add(0x4020)) >> 7) as usize & 511) as i64;
    ((e * scale as i64 + 4096) >> 13) as i32
}

const Q: u32 = 120;

/// The 128-bit product of two 64-bit words, from 32-bit halves: a `u128` product is a call to `__multi3` in wasm.
#[inline(always)]
fn mul64(a: u64, b: u64) -> u128 {
    const M: u64 = 0xffff_ffff;
    let (a0, a1, b0, b1) = (a & M, a >> 32, b & M, b >> 32);
    let (p00, p01, p10, p11) = (a0 * b0, a0 * b1, a1 * b0, a1 * b1);
    let mid = (p00 >> 32) + (p01 & M) + (p10 & M);
    let lo = (p00 & M) | (mid << 32);
    let hi = p11 + (p01 >> 32) + (p10 >> 32) + (mid >> 32);
    ((hi as u128) << 64) | lo as u128
}

#[inline(always)]
fn mulfix(a: i128, b: i128) -> i128 {
    let neg = (a < 0) != (b < 0);
    let (x, y) = (a.unsigned_abs(), b.unsigned_abs());
    let (xh, xl) = ((x >> 64) as u64, x as u64);
    let (yh, yl) = ((y >> 64) as u64, y as u64);
    let ll = mul64(xl, yl);
    let lh = mul64(xl, yh);
    let hl = mul64(xh, yl);
    let hh = mul64(xh, yh);
    // 256-bit product = hh<<128 + (lh+hl)<<64 + ll
    let mid = (ll >> 64) + (lh & 0xffff_ffff_ffff_ffff) + (hl & 0xffff_ffff_ffff_ffff);
    let lo = (ll & 0xffff_ffff_ffff_ffff) | (mid << 64);
    let hi = hh + (lh >> 64) + (hl >> 64) + (mid >> 64);
    // shift right by Q (< 128): result = (hi << (128 - Q)) | (lo >> Q)
    let r = (hi << (128 - Q)) | (lo >> Q);
    if neg {
        -(r as i128)
    } else {
        r as i128
    }
}

/// `a / d` truncating toward zero, `d` below 2^32, by 32-bit limbs.
fn divs(a: i128, d: u32) -> i128 {
    let u = a.unsigned_abs();
    // the limbs written out, so that every shift is by a constant (a variable `u128` shift is a call in wasm)
    const M: u64 = 0xffff_ffff;
    let d = d as u64;
    let (hi, lo) = ((u >> 64) as u64, u as u64);
    let c3 = hi >> 32;
    let (q3, r) = (c3 / d, c3 % d);
    let c2 = (r << 32) | (hi & M);
    let (q2, r) = (c2 / d, c2 % d);
    let c1 = (r << 32) | (lo >> 32);
    let (q1, r) = (c1 / d, c1 % d);
    let c0 = (r << 32) | (lo & M);
    let q0 = c0 / d;
    let q = (((q3 << 32) | q2) as u128) << 64 | ((q1 << 32) | q0) as u128;
    if a < 0 {
        -(q as i128)
    } else {
        q as i128
    }
}

/// sin and cos of a non-negative double `th` (below 4), each as the 64-bit mantissa, exponent of two
/// and sign of the correctly rounded 80-bit value. Returns ((sm, se, sneg), (cm, ce, cneg)).
fn sincos(th: f64) -> ((u64, i32, bool), (u64, i32, bool)) {
    let bits = th.to_bits();
    let ex = ((bits >> 52) & 0x7ff) as i32;
    let mant = (bits & ((1u64 << 52) - 1)) | (1u64 << 52);
    let e = ex - 1075;
    let sh = Q as i32 + e;
    let x: i128 = if sh >= 0 { (mant as i128) << sh } else { (mant as i128) >> (-sh) };
    let x2 = mulfix(x, x);
    let one: i128 = 1i128 << Q;
    let mut s = x;
    let mut t = x;
    let mut n: i128 = 1;
    loop {
        t = divs(-mulfix(t, x2), ((2 * n) * (2 * n + 1)) as u32);
        if t == 0 {
            break;
        }
        s += t;
        n += 1;
    }
    let mut c = one;
    let mut t = one;
    let mut n: i128 = 1;
    loop {
        t = divs(-mulfix(t, x2), ((2 * n - 1) * (2 * n)) as u32);
        if t == 0 {
            break;
        }
        c += t;
        n += 1;
    }
    (to_x87(s), to_x87(c))
}

fn to_x87(v: i128) -> (u64, i32, bool) {
    if v == 0 {
        return (0, 0, false);
    }
    let neg = v < 0;
    let a = v.unsigned_abs();
    let bl = 128 - a.leading_zeros() as i32;
    let shift = bl - 64;
    let (mut m, sh) = if shift > 0 {
        let m = (a >> shift) as u64;
        let rem = a & ((1u128 << shift) - 1);
        let half = 1u128 << (shift - 1);
        let up = rem > half || (rem == half && (m & 1) == 1);
        (if up { m as u128 + 1 } else { m as u128 }, shift)
    } else {
        ((a << (-shift)) as u128, shift)
    };
    let mut sh = sh;
    if m == 1u128 << 64 {
        m >>= 1;
        sh += 1;
    }
    (m as u64, sh - Q as i32, neg)
}

#[inline(always)]
fn pow2(k: i32) -> f64 {
    f64::from_bits(((k + 1023) as u64) << 52)
}

/// |x| * (m * 2^e), the exact product rounded to nearest-even double, with the sign of the operands.
fn mulround(x: i32, m: u64, e: i32, cneg: bool) -> f64 {
    if x == 0 || m == 0 {
        return 0.0;
    }
    let p = mul64(m, x.unsigned_abs() as u64);
    let bl = 128 - p.leading_zeros() as i32;
    let r = if bl <= 53 {
        (p as u64 as f64) * pow2(e)
    } else {
        let shift = bl - 53;
        let mut q = (p >> shift) as u64;
        let rem = p & ((1u128 << shift) - 1);
        let half = 1u128 << (shift - 1);
        if rem > half || (rem == half && (q & 1) == 1) {
            q += 1;
        }
        (q as f64) * pow2(shift + e)
    };
    if (x < 0) != cneg {
        -r
    } else {
        r
    }
}

#[inline(always)]
fn rint(v: f64) -> f64 {
    let big = 4503599627370496.0f64;
    if v >= 0.0 {
        if v >= big {
            v
        } else {
            (v + big) - big
        }
    } else if v <= -big {
        v
    } else {
        (v - big) + big
    }
}

#[inline(always)]
fn d2i_round(v: f64) -> i32 {
    let r = rint(v);
    if r >= -2147483648.0 && r < 2147483648.0 {
        r as i32
    } else {
        i32::MIN
    }
}

/// `v` rounded to an int as `d2i_round` does it, when every value up to `err` from `v` rounds to the same one.
#[inline(always)]
fn round_sure(v: f64, err: f64) -> Option<i32> {
    // |v| is below 2^33
    let t = v as i64;
    let f = v - t as f64;
    let f = if f < 0.0 { -f } else { f };
    if f - 0.5 <= err && f - 0.5 >= -err {
        return None;
    }
    let up = (f > 0.5) as i64;
    let t = if v >= 0.0 { t + up } else { t - up };
    Some(if t > 2147483647 || t < -2147483648 { i32::MIN } else { t as i32 })
}

/// The sine and cosine of `th`, |th| < 3.2, to within 1e-15.
#[inline(always)]
fn sincos_near(th: f64) -> (f64, f64) {
    let k = (th / PI_2 + if th < 0.0 { -0.5 } else { 0.5 }) as i32;
    let r = th - k as f64 * PI_2;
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

/// The kit's rotate_point, `Turn::new(angle).apply(x, z)`: the sine and cosine of the angle are found once, for
/// several points turned by it. They are near ones, in doubles, which settle a point unless one of its coordinates is
/// next to the middle of two ints: that point is turned by `turn_exact`, the kit's rule.
#[derive(Clone, Copy)]
pub struct Turn {
    zero: bool,
    theta: f64,
    s: f64,
    c: f64,
}

impl Turn {
    pub fn new(angle: u32) -> Turn {
        let a = angle & 0xffff;
        if a == 0 {
            return Turn { zero: true, theta: 0.0, s: 0.0, c: 1.0 };
        }
        let theta = a as u16 as i16 as f64 * 9.587379924285e-05f64;
        let (s, c) = sincos_near(theta);
        Turn { zero: false, theta, s, c }
    }

    /// The kit's `rotate_point(angle, x, z)` for the angle the turn was made for.
    #[inline(always)]
    pub fn apply(&self, x: i32, z: i32) -> (i32, i32) {
        if self.zero {
            return (x, z);
        }
        let (fx, fz) = (x as f64, z as f64);
        let err = (x.unsigned_abs() as f64 + z.unsigned_abs() as f64) * 1e-14 + 1e-9;
        match (round_sure(fx * self.c - fz * self.s, err), round_sure(fz * self.c + fx * self.s, err)) {
            (Some(rx), Some(rz)) => (rx, rz),
            _ => turn_exact(self.theta, x, z),
        }
    }
}

/// The rotation by an angle in radians, from the correctly rounded 80-bit sine and cosine.
#[inline(never)]
pub fn turn_exact(theta: f64, x: i32, z: i32) -> (i32, i32) {
    let neg = theta < 0.0;
    let ((sm, se, sn), (cm, ce, cn)) = sincos(if neg { -theta } else { theta });
    let sneg = sn != neg;
    let xc = mulround(x, cm, ce, cn);
    let zc = mulround(z, cm, ce, cn);
    let xs = mulround(x, sm, se, sneg);
    let zs = mulround(z, sm, se, sneg);
    (d2i_round(xc - zs), d2i_round(zc + xs))
}

fn atan_small(s: f64) -> f64 {
    // |s| is below 1/32
    let s2 = s * s;
    let mut sum = 0.0f64;
    let mut term = s;
    let mut k = 1.0f64;
    let mut i = 0;
    while i < 8 {
        sum += term / k;
        term = -term * s2;
        k += 2.0;
        i += 1;
    }
    sum
}

include!("atan_tab.rs");

fn atan_pos(t: f64) -> f64 {
    // t >= 0, any magnitude
    if t > 1.0 {
        return PI_2 - atan_pos(1.0 / t);
    }
    let k = (t * 16.0 + 0.5) as usize; // 0..=16
    let c = k as f64 / 16.0;
    let s = (t - c) / (1.0 + t * c);
    (unsafe { *ATAN_K.as_ptr().add(k) }) + atan_small(s)
}

/// The kit's angle_of_vector (x, z).
pub fn angle_of_vector(x: i32, z: i32) -> i32 {
    if x == 0 && z == 0 {
        return 0;
    }
    let ax = (x as i64).abs() as f64;
    let zf = z as f64;
    let at = if z > 0 {
        atan_pos(ax / zf)
    } else if z < 0 {
        PI - atan_pos(ax / -zf)
    } else {
        PI_2
    };
    let r = d2i_round(at * 10430.37835047f64);
    if x < 0 {
        r.wrapping_neg()
    } else {
        r
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn turns_are_the_kit_s() {
        let mut seed = 1u64;
        let mut next = || {
            seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
            (seed >> 32) as u32
        };
        for angle in 0..0x10000u32 {
            let turn = Turn::new(angle);
            for i in 0..12 {
                // points of every size
                let (x, z) = ((next() as i32) >> (next() % 32), (next() as i32) >> (next() % 32));
                let (x, z) = if i % 3 == 0 { (x << 15, z << 15) } else { (x, z) };
                let theta = angle as u16 as i16 as f64 * 9.587379924285e-05f64;
                let want = if angle == 0 { (x, z) } else { turn_exact(theta, x, z) };
                assert_eq!(turn.apply(x, z), want, "{angle}: {x} {z}");
            }
        }
        for (x, z) in [(i32::MIN, i32::MIN), (i32::MAX, i32::MIN), (0, i32::MAX), (0, 0), (1, 0)] {
            for angle in 1..0x10000u32 {
                let theta = angle as u16 as i16 as f64 * 9.587379924285e-05f64;
                assert_eq!(Turn::new(angle).apply(x, z), turn_exact(theta, x, z), "{angle}: {x} {z}");
            }
        }
    }
}
