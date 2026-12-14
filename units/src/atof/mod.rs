//! The C runtime's `atoi` and `atof` (`runtime/vectors`, "Text to a number"): the 80-bit scanner and multiplier.
mod pow10;
use pow10::*;

#[inline(always)]
fn is_space(c: u8) -> bool {
    (9..=13).contains(&c) || c == 32
}

/// `atoi` of the bytes of `s` (reads stop at the first 0 byte too): the value modulo 2^32.
#[allow(dead_code)]
pub fn atoi(s: &[u8]) -> i32 {
    let mut i = 0;
    while i < s.len() && is_space(s[i]) {
        i += 1;
    }
    let mut neg = false;
    if i < s.len() && (s[i] == b'+' || s[i] == b'-') {
        neg = s[i] == b'-';
        i += 1;
    }
    let mut v: u32 = 0;
    while i < s.len() && s[i].is_ascii_digit() {
        v = v.wrapping_mul(10).wrapping_add((s[i] - b'0') as u32);
        i += 1;
    }
    (if neg { v.wrapping_neg() } else { v }) as i32
}

/// An 80-bit value as five 16-bit words (lowest first) and a biased exponent.
#[derive(Clone, Copy)]
struct Ext {
    w: [u16; 5],
    e: i32,
}

fn mul(x: Ext, y: Ext) -> Option<Ext> {
    // None: infinite product
    let (mut ex, mut ey) = (x.e, y.e);
    if ex == 32767 || ey == 32767 || ex + ey > 49149 {
        return None;
    }
    if ex + ey <= 16319 {
        return Some(Ext { w: [0; 5], e: 0 });
    }
    let mut zero = false;
    if ex == 0 {
        ex += 1;
        if x.w == [0; 5] {
            zero = true;
        }
    }
    if ey == 0 {
        ey += 1;
        if y.w == [0; 5] {
            zero = true;
        }
    }
    if zero {
        return Some(Ext { w: [0; 5], e: 0 });
    }
    let mut a = [0u16; 6];
    let mut i = 0;
    while i <= 4 {
        let mut j = 0;
        while j <= 4 - i {
            let p = x.w[i + j] as u32 * y.w[4 - j] as u32;
            let cur = a[i] as u32 | ((a[i + 1] as u32) << 16);
            let (s, c) = cur.overflowing_add(p);
            a[i] = s as u16;
            a[i + 1] = (s >> 16) as u16;
            if c && i + 2 < 6 {
                a[i + 2] = a[i + 2].wrapping_add(1);
            }
            j += 1;
        }
        i += 1;
    }
    let mut v: u128 = 0;
    let mut k = 0;
    while k < 6 {
        v |= (a[k] as u128) << (16 * k);
        k += 1;
    }
    let mut e = ex + ey - 16382;
    while e > 0 && (v >> 95) & 1 == 0 {
        v <<= 1;
        e -= 1;
    }
    if e <= 0 {
        e -= 1;
        let mut lost = false;
        while e < 0 {
            if v & 1 != 0 {
                lost = true;
            }
            v >>= 1;
            e += 1;
        }
        if lost {
            v |= 1;
        }
    }
    // mantissa a5..a1, rounded by a0
    let a0 = (v & 0xffff) as u32;
    let mut m = v >> 16;
    if a0 > 0x8000 || (a0 == 0x8000 && m & 1 == 1) {
        m += 1;
    }
    if m >> 80 != 0 {
        m = 1u128 << 79;
        e += 1;
    }
    if e >= 32767 {
        return None;
    }
    let mut w = [0u16; 5];
    let mut k = 0;
    while k < 5 {
        w[k] = (m >> (16 * k)) as u16;
        k += 1;
    }
    Some(Ext { w, e })
}

/// `atof` of the bytes: the double of the 80-bit scan.
pub fn atof(s: &[u8]) -> f64 {
    let n = s.len();
    let mut i = 0;
    while i < n && is_space(s[i]) {
        i += 1;
    }
    let mut neg = false;
    if i < n && (s[i] == b'+' || s[i] == b'-') {
        neg = s[i] == b'-';
        i += 1;
    }
    let at = |k: usize| if k < n { s[k] } else { 0 };
    if !(at(i).is_ascii_digit() || (at(i) == b'.' && at(i + 1).is_ascii_digit())) {
        return 0.0;
    }
    let mut digits = [0u8; 25];
    let mut nd = 0usize;
    let mut pw: i32 = 0;
    // integer part: leading zeros are skipped
    while at(i) == b'0' {
        i += 1;
    }
    while at(i).is_ascii_digit() {
        if nd < 25 {
            digits[nd] = at(i) - b'0';
            nd += 1;
        } else {
            pw += 1;
        }
        i += 1;
    }
    if at(i) == b'.' {
        i += 1;
        while at(i).is_ascii_digit() {
            let d = at(i) - b'0';
            if nd < 25 {
                if nd == 0 && d == 0 {
                    pw -= 1;
                } else {
                    digits[nd] = d;
                    nd += 1;
                    pw -= 1;
                }
            }
            i += 1;
        }
    }
    // exponent
    let mut ex: i32 = 0;
    if matches!(at(i), b'e' | b'E' | b'd' | b'D') {
        let mut k = i + 1;
        let mut eneg = false;
        if at(k) == b'+' || at(k) == b'-' {
            eneg = at(k) == b'-';
            k += 1;
        }
        if at(k).is_ascii_digit() {
            let mut v = 0i32;
            while at(k).is_ascii_digit() {
                if v <= 5200 {
                    v = v * 10 + (at(k) - b'0') as i32;
                    if v > 5200 {
                        v = 5201;
                    }
                }
                k += 1;
            }
            ex = if eneg { -v } else { v };
        }
    }
    let mut last10 = false;
    if nd == 25 {
        digits[23] += (digits[24] >= 5) as u8;
        if digits[23] == 10 {
            last10 = true;
        }
        nd = 24;
        pw += 1;
    }
    while nd > 0 && digits[nd - 1] == 0 && !last10 {
        nd -= 1;
        pw += 1;
    }
    if nd == 0 {
        return if neg { -0.0 } else { 0.0 };
    }
    let mut d: u128 = 0;
    let mut k = 0;
    while k < nd {
        d = if k == nd - 1 && last10 { d * 10 + 10 } else { d * 10 + digits[k] as u128 };
        k += 1;
    }
    let p = ex + pw;
    if p > 5200 {
        return if neg { f64::NEG_INFINITY } else { f64::INFINITY };
    }
    if p < -5200 {
        return if neg { -0.0 } else { 0.0 };
    }
    let bl = 128 - d.leading_zeros() as i32;
    let m = d << (80 - bl);
    let mut acc = Ext { w: [0; 5], e: 16383 + bl - 1 };
    let mut k = 0;
    while k < 5 {
        acc.w[k] = (m >> (16 * k)) as u16;
        k += 1;
    }
    let ap = p.unsigned_abs();
    let mut g = 0;
    let mut rest = ap;
    while rest != 0 {
        let dg = (rest & 7) as usize;
        if dg != 0 {
            let (h, l, e) = if p < 0 { POW_NEG[dg - 1 + 7 * g] } else { POW_POS[dg - 1 + 7 * g] };
            let f = Ext {
                w: [l, h as u16, (h >> 16) as u16, (h >> 32) as u16, (h >> 48) as u16],
                e: e as i32,
            };
            match mul(acc, f) {
                Some(r) => acc = r,
                None => return if neg { f64::NEG_INFINITY } else { f64::INFINITY },
            }
        }
        rest >>= 3;
        g += 1;
    }
    // the 80-bit result to a double
    if acc.w == [0; 5] || acc.e == 0 {
        return if neg { -0.0 } else { 0.0 };
    }
    let mut mm: u128 = 0;
    let mut k = 0;
    while k < 5 {
        mm |= (acc.w[k] as u128) << (16 * k);
        k += 1;
    }
    let mut e = acc.e - 16383;
    let mut kept = (mm >> 27) as u64;
    let dropped = mm & ((1u128 << 27) - 1);
    if (dropped >> 26) & 1 == 1 && dropped & ((1u128 << 25) - 1) != 0 {
        kept += 1;
    }
    if kept >> 53 != 0 {
        kept = 1u64 << 52;
        e += 1;
    }
    let r = if e >= 1024 {
        f64::INFINITY
    } else if e >= -1022 {
        f64::from_bits((((e + 1023) as u64) << 52) | (kept & ((1u64 << 52) - 1)))
    } else if e >= -1076 {
        let word = (mm << 16) >> (-1023 - e) as u32;
        let mut n = (word >> 43) as u64;
        let dropped = word & ((1u128 << 43) - 1);
        if (dropped >> 42) & 1 == 1 && dropped & ((1u128 << 41) - 1) != 0 {
            n += 1;
        }
        f64::from_bits((n & ((1u64 << 53) - 1)) >> 1)
    } else {
        0.0
    };
    if neg {
        -r
    } else {
        r
    }
}
