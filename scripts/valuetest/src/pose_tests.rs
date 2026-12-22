//! The pose and its maths against their plain forms: the series of each whole angle, the kit's turn, and the pose rule as
//! specs/scripts.md, section 4, states it, step by step.
use super::math::{series, to_x87, trig, turn, turn_exact, Trig, TrigCache};
use super::pose::*;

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

const BLOCK: u32 = 0x100;
const STATE: u32 = 0x1000;
const OBJECTS: u32 = 0x4000;
const POINTS: u32 = 0x10000;
const SIZE: usize = 0x40000;

#[derive(Clone, PartialEq)]
struct Fake(Vec<u8>);

impl Mem for Fake {
    fn r16(&self, a: u32) -> u16 {
        u16::from_le_bytes(self.0[a as usize..a as usize + 2].try_into().unwrap())
    }
    fn r32(&self, a: u32) -> u32 {
        u32::from_le_bytes(self.0[a as usize..a as usize + 4].try_into().unwrap())
    }
    fn w16(&mut self, a: u32, v: u16) {
        self.0[a as usize..a as usize + 2].copy_from_slice(&v.to_le_bytes());
    }
    fn w32(&mut self, a: u32, v: u32) {
        self.0[a as usize..a as usize + 4].copy_from_slice(&v.to_le_bytes());
    }
    fn copy(&mut self, dst: u32, src: u32, n: u32) {
        self.0.copy_within(src as usize..(src + n) as usize, dst as usize);
    }
    fn block_base(&self) -> u32 {
        BLOCK
    }
}

impl Fake {
    fn rf(&self, a: u32) -> u32 {
        match self.r32(a) {
            0 => 0,
            o => o + BLOCK,
        }
    }
    fn set_ref(&mut self, a: u32, to: u32) {
        self.w32(a, if to == 0 { 0 } else { to - BLOCK });
    }
    /// The first record in piece order whose child chain holds `m`.
    fn parent(&self, m: u32) -> u32 {
        for j in 0..self.r32(STATE + M_COUNT) {
            let x = piece(j);
            let mut c = self.rf(x + MP_CHILD);
            while c != 0 {
                if c == m {
                    return x;
                }
                c = self.rf(c + MP_SIBLING);
            }
        }
        0
    }
    /// `m`, its parent, and so on up.
    fn line(&self, m: u32) -> Vec<u32> {
        let mut l = vec![m];
        while self.parent(l[l.len() - 1]) != 0 {
            l.push(self.parent(l[l.len() - 1]));
        }
        l
    }
}

fn piece(i: u32) -> u32 {
    STATE + M_PIECES + i * MP_SIZE
}

/// The pose rule: every piece restored first, then every piece under the root turned once by itself and by each ancestor.
fn plain_pose(f: &mut Fake) {
    let n = f.r32(STATE + M_COUNT);
    let root = f.rf(STATE + M_ROOT);
    let restored: Vec<bool> = (0..n).map(|i| f.line(piece(i)).iter().any(|&a| f.r16(a + MP_MODIFIED) == 0)).collect();
    for i in (0..n).filter(|&i| restored[i as usize]) {
        let (m, o) = (piece(i), f.r32(piece(i)));
        f.copy(f.rf(m + MP_POINTS), f.r32(o + O_VERTICES), f.r32(o + O_VERTEX_COUNT) * 12);
        for k in 0..3 {
            f.w32(m + MP_OFFSET + 4 * k, 0);
        }
        f.w16(m + MP_MODIFIED, 0);
    }
    for m in (0..n).map(piece) {
        let line = f.line(m);
        if f.r16(m + MP_MODIFIED) != 0 || line[line.len() - 1] != root {
            continue;
        }
        let pts = f.rf(m + MP_POINTS);
        let mut points: Vec<u32> = (0..f.r32(f.r32(m) + O_VERTEX_COUNT)).map(|k| pts + 12 * k).collect();
        points.push(m + MP_OFFSET);
        for v in line {
            let own = |k: u32| if v == root { f.r16(STATE + M_POS + k) } else { 0 };
            let bank = f.r16(v + MP_ROT + 4).wrapping_add(own(0));
            let heading = f.r16(v + MP_ROT + 2).wrapping_add(own(2));
            let pitch = f.r16(v + MP_ROT).wrapping_add(own(4));
            let by = |angle: u16, x: i32, z: i32| if angle == 0 { (x, z) } else { turn_exact(&trig(angle), x, z) };
            for &a in &points {
                let (x, y) = by(bank, f.r32(a) as i32, f.r32(a + 4) as i32);
                let (y, z) = by(pitch, y, f.r32(a + 8) as i32);
                let (x, z) = by(heading, x, z);
                for (k, p) in [x, y, z].into_iter().enumerate() {
                    let k = 4 * k as u32;
                    let shift = f.r32(v + MP_TRANS + k).wrapping_add(f.r32(f.r32(v) + O_BOX + k));
                    f.w32(a + k, (p as u32).wrapping_add(shift));
                }
            }
        }
    }
}

/// A model of `n` pieces in a random tree (some beside the root at the top), its points and offsets left from another pose.
fn model(r: &mut Rng, n: u32) -> Fake {
    let mut f = Fake(vec![0; SIZE]);
    f.w32(STATE + M_COUNT, n);
    f.set_ref(STATE + M_ROOT, piece(0));
    let angle = |r: &mut Rng| if r.below(2) == 0 { 0 } else { r.next() as u16 };
    for k in 0..3 {
        let a = angle(r);
        f.w16(STATE + M_POS + 2 * k, a);
    }
    let whole = r.below(2) == 0;
    let mut at = POINTS;
    for i in 0..n {
        let (m, o) = (piece(i), OBJECTS + 64 * i);
        let count = r.below(9);
        f.w32(m, o);
        f.w32(o + O_VERTEX_COUNT, count);
        f.w32(o + O_VERTICES, at);
        f.set_ref(m + MP_POINTS, at + 12 * count);
        for k in 0..6 * count {
            let v = r.any_size() >> 6;
            f.w32(at + 4 * k, v as u32);
        }
        at += 24 * count;
        for k in 0..3 {
            let (shift, box_, left, a) = (r.any_size() >> 8, r.any_size() >> 8, r.next() as u32, angle(r));
            f.w32(m + MP_TRANS + 4 * k, shift as u32);
            f.w32(o + O_BOX + 4 * k, box_ as u32);
            f.w32(m + MP_OFFSET + 4 * k, left);
            f.w16(m + MP_ROT + 2 * k, if r.below(3) == 0 { a } else { 0 });
        }
        f.w16(m + MP_MODIFIED, if (i == 0 && whole) || r.below(4) == 0 { 0 } else { 1 });
        // the new piece goes to the head of a chain: an earlier piece's children, or the root's siblings
        let link = if i == 0 { continue } else if r.below(12) == 0 { piece(0) + MP_SIBLING } else { piece(r.below(i)) + MP_CHILD };
        let next = f.rf(link);
        f.set_ref(m + MP_SIBLING, next);
        f.set_ref(link, m);
    }
    f
}

#[test]
fn a_pose_leaves_the_memory_of_the_plain_rule() {
    let mut r = Rng(1);
    for round in 0..3000 {
        // past 64 pieces the parents are searched, not looked up
        let n = if round % 100 == 0 { 60 + r.below(10) } else { r.below(24) };
        let mut f = model(&mut r, n);
        let mut plain = f.clone();
        plain_pose(&mut plain);
        pose_model(&mut f, STATE, &mut TrigCache::new());
        let first = f.0.iter().zip(&plain.0).position(|(a, b)| a != b);
        assert_eq!(first, None, "round {round}, {n} pieces: the first byte that differs");
    }
}
