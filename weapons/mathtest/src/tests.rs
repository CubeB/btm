use super::kmath::{distance, hypot};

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
