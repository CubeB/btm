//! The short ways of `math.rs` against its definitions, bit for bit: `cargo test --release`.
use crate::math::*;

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0.wrapping_mul(0x2545_f491_4f6c_dd1d)
    }
    /// An int of a random size, with the small, the round and the extreme ones common.
    fn int(&mut self) -> i32 {
        let v = (self.next() as i32) >> (self.next() % 32);
        match self.next() % 16 {
            0 => v << 16,
            1 => [0, 1, -1, i32::MAX, i32::MIN, 65536, -65536, 1 << 19][(self.next() % 8) as usize],
            _ => v,
        }
    }
}

const N: u32 = 4_000_000;

fn check_hypot(x: f64, y: f64) {
    let (ax, ay) = (x.abs(), y.abs());
    if ax == 0.0 || ay == 0.0 {
        assert_eq!(hypot(x, y).to_bits(), ax.max(ay).to_bits());
        return;
    }
    let want = hypot_exact(ax, ay, ax.max(ay));
    assert_eq!(hypot(x, y).to_bits(), want.to_bits(), "hypot {x:e} {y:e}");
}

#[test]
fn hypot_of_ints() {
    let mut r = Rng(0x9e37_79b9_7f4a_7c15);
    for _ in 0..N {
        check_hypot(r.int() as f64, r.int() as f64);
    }
    for x in 0..400 {
        for y in 0..400 {
            check_hypot(x as f64, y as f64);
        }
    }
}

#[test]
fn hypot_of_doubles() {
    let mut r = Rng(77);
    for i in 0..N {
        let mut d = || {
            let m = r.next() & 0xf_ffff_ffff_ffff;
            // few bits, many bits, or next to a power of two
            let m = match i % 4 {
                0 => m & !0xffff_ffff,
                1 => m & 3,
                2 => m | 0xf_ffff_ffff_fff0,
                _ => m,
            };
            let e = 1023 - 70 + r.next() % 140;
            f64::from_bits(e << 52 | m)
        };
        let (x, mut y) = (d(), d());
        if i % 3 != 0 {
            // of near sizes, as the values of a match are
            let e = (x.to_bits() >> 52) - (y.to_bits() >> 60 & 7);
            y = f64::from_bits(e << 52 | (y.to_bits() & 0xf_ffff_ffff_ffff));
        }
        check_hypot(x, y);
    }
}

#[test]
fn angles() {
    let mut r = Rng(5);
    let check = |x: i32, z: i32| {
        if x == 0 && z == 0 {
            return;
        }
        let a = angle_exact((x as f64).abs(), z as f64);
        assert_eq!(angle_of_vector(x, z), if x < 0 { a.wrapping_neg() } else { a }, "angle {x} {z}");
    };
    for _ in 0..N {
        check(r.int(), r.int());
    }
    for x in -300..300 {
        for z in -300..300 {
            check(x, z);
        }
    }
}

#[test]
fn rotations() {
    let mut r = Rng(6);
    for i in 0..N / 2 {
        let a = if i < 65536 { i as i32 } else { r.int() };
        let (x, z) = (r.int(), r.int());
        let want = if a == 0 { (x, z) } else { rotate_exact(a as i16 as f64 * ANGLE_TO_RAD, x, z) };
        assert_eq!(rotate_point(a, x, z), want, "rotate {a} {x} {z}");
    }
}

/// The root bit by bit, rounded to even.
fn sqrt_by_bits(x: f64) -> f64 {
    let e = (x.to_bits() >> 52) as i32 - 1075;
    let m = (x.to_bits() & 0xf_ffff_ffff_ffff | 1 << 52) as u128;
    let odd = e & 1;
    // the root of m * 2^odd * 2^56: 55 bits, the last two below the double
    let v = m << (56 + odd);
    let mut root = 0u128;
    for i in (0..56).rev() {
        let t = root | 1 << i;
        if t * t <= v {
            root = t;
        }
    }
    let rem = root * root != v;
    let (mut q, low) = (root >> 2, root & 3);
    if low == 3 || low == 2 && (rem || q & 1 != 0) {
        q += 1;
    }
    q as f64 * ((e - odd) as f64 / 2.0 - 26.0).exp2()
}

#[test]
fn roots() {
    let mut r = Rng(8);
    for _ in 0..N / 4 {
        let e = 1023 - 100 + r.next() % 200;
        let x = f64::from_bits(e << 52 | (r.next() & 0xf_ffff_ffff_ffff) & (!0u64 << (r.next() % 53)));
        assert_eq!(sqrt(x).to_bits(), sqrt_by_bits(x).to_bits(), "sqrt {x:e}");
    }
    assert_eq!(sqrt(0.0).to_bits(), 0);
    assert_eq!(sqrt(-0.0).to_bits(), (-0.0f64).to_bits());
    assert_eq!(sqrt(-1.0).to_bits(), 0xfff8_0000_0000_0000);
    assert_eq!(sqrt(f64::INFINITY), f64::INFINITY);
}
