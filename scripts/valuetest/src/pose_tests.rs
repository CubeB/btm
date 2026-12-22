//! The maths of the pose against its plain forms: the series of each whole angle, and the kit's turn.
use super::math::{series, to_x87, trig, turn, turn_exact, Trig};

/// Numbers that repeat from run to run (xorshift).
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn below(&mut self, n: u32) -> u32 {
        ((self.next() >> 32) % n as u64) as u32
    }
    /// A signed number of any size up to 32 bits, sizes evenly likely.
    fn any_size(&mut self) -> i32 {
        (self.next() as i32) >> self.below(32)
    }
}

#[test]
fn every_angle_has_the_sine_and_cosine_of_its_series() {
    for angle in 1..=u16::MAX {
        let t = angle as i16 as i32;
        let [s, c] = series(t.abs());
        let got = trig(angle);
        let want = (to_x87(s.unsigned_abs(), (s < 0) != (t < 0)), to_x87(c.unsigned_abs(), c < 0));
        assert_eq!(((got.sm, got.se), (got.cm, got.ce)), want, "angle {angle}");
    }
}

#[test]
fn a_turn_in_fixed_point_is_the_exact_turn() {
    let mut r = Rng(88172645463325252);
    let same = |t: &Trig, x: i32, z: i32| assert_eq!(turn(t, x, z), turn_exact(t, x, z), "angle {}, ({x}, {z})", t.angle);
    let edge = 1 << 26;
    for angle in 1..=u16::MAX {
        let t = trig(angle);
        for (x, z) in [(edge, edge), (-edge, -edge), (edge - 1, -edge), (-edge - 1, 0), (i32::MIN, i32::MAX), (i32::MIN, i32::MIN), (65536, 0), (0, -65536), (1, 1)] {
            same(&t, x, z);
        }
        for _ in 0..60 {
            let (x, z) = (r.any_size(), r.any_size());
            same(&t, x, z);
            same(&t, x, x);
            same(&t, x & !0xffff, z & !0xffff);
        }
    }
}
