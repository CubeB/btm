//! `map/src/passbuild.rs` against the definition of the full build (specs/map.md, "The full build of class k"):
//! `cargo test --release`.
#![cfg(test)]
#[path = "../../src/passbuild.rs"]
mod passbuild;

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0.wrapping_mul(0x2545_f491_4f6c_dd1d) >> 16
    }
    fn to(&mut self, n: u64) -> i32 {
        (self.next() % n) as i32
    }
}

/// The value the spec gives (x, y), from the pass values of the map.
fn defined(pass: &[u32], (w, h): (i32, i32), (fx, fz): (i32, i32), x: i32, y: i32) -> u32 {
    let all = |x0: i32, y0: i32, x1: i32, y1: i32, ok: fn(u32) -> bool| {
        (y0..y1).all(|yy| (x0..x1).all(|xx| xx >= 0 && xx < w && yy >= 0 && yy < h && ok(pass[(yy * w + xx) as usize])))
    };
    if !all(x, y, x + fx, y + fz, |v| v != 0) {
        0
    } else if all(x - 1, y - 1, x + fx + 1, y + fz + 1, |v| v == 3) {
        3
    } else {
        1
    }
}

#[test]
fn full_builds() {
    let mut r = Rng(0x1234_5678_9abc_def1);
    for round in 0..60_000 {
        let (w, h) = (r.to(40), r.to(40));
        let (fx, fz) = if round % 4 == 0 { (1 + r.to(20), 1 + r.to(passbuild::MAX_FZ as u64)) } else { (1 + r.to(5), 1 + r.to(5)) };
        // from all open to mostly closed
        let (closed, edge) = (r.to(100) * r.to(100) / 100, r.to(100) * r.to(100) / 200);
        let pass: Vec<u32> = (0..w * h)
            .map(|_| match r.to(100) {
                v if v < closed => 0,
                v if v < closed + edge => 1,
                _ => 3,
            })
            .collect();
        // the scratch starts dirty, and holds one byte for each column
        let runs = std::cell::RefCell::new(vec![0xa5u8; w as usize]);
        let mut got = vec![0u32; (w * h) as usize];
        passbuild::build(
            (w, h),
            (fx, fz),
            |x, y| {
                assert!(x >= 0 && x < w && y >= 0 && y < h);
                pass[(y * w + x) as usize]
            },
            |x| runs.borrow()[x as usize] as u32,
            |x, v| runs.borrow_mut()[x as usize] = u8::try_from(v).unwrap(),
            |x, y, v| {
                let at = &mut got[(y * w + x) as usize];
                assert!(*at == 0 && x < w && x >= 0);
                *at = v;
            },
        );
        for y in 0..h {
            for x in 0..w {
                assert_eq!(got[(y * w + x) as usize], defined(&pass, (w, h), (fx, fz), x, y), "({x}, {y}) of {w} by {h}, {fx} by {fz}");
            }
        }
    }
}
