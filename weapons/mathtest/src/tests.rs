use super::kmath::{acos, distance, hypot, launch_angle, PI};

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

fn same_distance(x: i32, y: i32) {
    assert_eq!(distance(x, y).to_bits(), hypot(x as f64, y as f64).to_bits(), "({x}, {y})");
}

#[test]
fn a_distance_is_the_kits_hypot() {
    for x in -3..400 {
        for y in 0..400 {
            same_distance(x, y);
        }
    }
    let edges = [i32::MIN, i32::MIN + 1, -65536, -1, 0, 1, 65536, 1 << 30, i32::MAX - 1, i32::MAX];
    for x in edges {
        for y in edges {
            same_distance(x, y);
        }
    }
    let mut r = Rng(88172645463325252);
    for _ in 0..400_000 {
        let (x, y) = (r.any_size(), r.any_size());
        same_distance(x, y);
        same_distance(x, x.wrapping_add(y >> 16));
        same_distance(x & !0xffff, y & !0xffff);
    }
}

/// The rule with both solutions worked out, whichever wins.
fn plain_launch_angle(gravity: i32, dx: i32, height: i32, dz: i32, speed: i32, angle: f64) -> i32 {
    let g = gravity as f64;
    let horizontal = hypot(dx as f64, dz as f64);
    let square = horizontal * horizontal;
    let gh = g * height as f64;
    let hs = (height as f64) * (height as f64);
    let ss = (speed as f64) * (speed as f64);
    let sum = hs + square;
    let disc = ((ss + 2.0 * gh) * ss + hs * (g * g)) * (square * square) - (square * square) * (g * g) * sum;
    if disc < 0.0 {
        return 0x8000;
    }
    let disc = disc.sqrt();
    let sq2 = (ss + gh) * square;
    let of = |share: f64| if share > 0.0 { acos(share.sqrt() / speed as f64) } else { PI / 2.0 };
    let high = of((disc + sq2) / (2.0 * sum));
    let low = of((sq2 - disc) / (2.0 * sum));
    let used = if angle < high && high <= PI / 4.0 {
        high
    } else if low > angle && low <= PI / 4.0 {
        low
    } else {
        return 0x8000;
    };
    ((used * 32768.0 / PI) as i64 as i16) as i32
}

#[test]
fn a_launch_angle_is_the_plain_rules() {
    let mut r = Rng(1);
    let mut solved = 0;
    for round in 0..600_000 {
        // a map's distances and heights, a shell's speeds; then anything
        let wide = round % 8 == 0;
        let mut part = |bits: u32| if wide { r.any_size() } else { (r.next() as i32) >> (32 - bits) };
        let (dx, dz, height, speed, gravity) = (part(28), part(28), part(24), part(22), part(15));
        let (dx, dz) = if round % 5 == 0 { (dx & !0xffff, 0) } else { (dx, dz) };
        let (speed, gravity) = if wide { (speed, gravity) } else { (speed.abs(), gravity.abs()) };
        let height = if round % 7 == 0 { 0 } else { height };
        let angle = [0.0, -PI / 2.0, 0.5, PI / 4.0, f64::NAN][r.below(5) as usize];
        let want = plain_launch_angle(gravity, dx, height, dz, speed, angle);
        solved += (want != 0x8000) as u32;
        assert_eq!(launch_angle(gravity, dx, height, dz, speed, angle), want, "round {round}: {gravity} ({dx}, {height}, {dz}) {speed} {angle}");
    }
    assert!(solved > 100_000, "only {solved} launches had an angle");
}

#[test]
fn a_launch_angle_beside_the_weapons_pitch_is_the_plain_rules() {
    // the pitch is a solution itself, or a double or a single beside one
    let mut r = Rng(2);
    for _ in 0..100_000 {
        let (dx, dz, height, speed, gravity) = ((r.next() as i32) >> 5, 0, (r.next() as i32) >> 9, ((r.next() as i32) >> 9).abs(), 4000 + r.below(8000) as i32);
        let got = plain_launch_angle(gravity, dx, height, dz, speed, -1.0);
        if got == 0x8000 {
            continue;
        }
        let angle = got as f64 * PI / 32768.0;
        for angle in [angle, f64::from_bits(angle.to_bits() + 1), angle as f32 as f64] {
            assert_eq!(launch_angle(gravity, dx, height, dz, speed, angle), plain_launch_angle(gravity, dx, height, dz, speed, angle), "{gravity} ({dx}, {height}) {speed} {angle}");
        }
    }
}
