use super::math::cob_div;
use super::values::{high_half, join_halves, low_half, value, World};

const BLOCK: u32 = 0x10;
const GAME: u32 = 0x100;
const UNITS: u32 = 0x40000;
const REGION: u32 = 0x60000;
const POOL: u16 = 6;
const EMPTY: i32 = 5;

struct Fake {
    mem: Vec<u8>,
    region: u32,
    lava: u32,
    mission_calls: u32,
}

impl World for Fake {
    fn r8(&self, a: u32) -> u8 {
        self.mem[a as usize]
    }
    fn r16(&self, a: u32) -> u16 {
        u16::from_le_bytes(self.mem[a as usize..a as usize + 2].try_into().unwrap())
    }
    fn r32(&self, a: u32) -> u32 {
        u32::from_le_bytes(self.mem[a as usize..a as usize + 4].try_into().unwrap())
    }
    fn block_base(&self) -> u32 {
        BLOCK
    }
    fn game(&self) -> u32 {
        GAME
    }
    fn mod_region(&self) -> u32 {
        self.region
    }
    fn mission_params(&mut self, out: &mut [u32; 31]) {
        self.mission_calls += 1;
        *out = [0xdead; 31];
        out[5] = self.lava;
    }
}

impl Fake {
    fn w8(&mut self, a: u32, v: u8) {
        self.mem[a as usize] = v;
    }
    fn w16(&mut self, a: u32, v: u16) {
        self.mem[a as usize..a as usize + 2].copy_from_slice(&v.to_le_bytes());
    }
    fn w32(&mut self, a: u32, v: u32) {
        self.mem[a as usize..a as usize + 4].copy_from_slice(&v.to_le_bytes());
    }
    fn set_ref(&mut self, a: u32, to: u32) {
        self.w32(a, if to == 0 { 0 } else { to - BLOCK });
    }
    fn sets(&mut self, one: bool, two: bool) {
        self.region = REGION;
        self.w32(REGION + 64, 1);
        self.w32(REGION + 68, one as u32);
        self.w32(REGION + 72, two as u32);
    }
}

fn unit(id: i32) -> u32 {
    UNITS + 280 * id as u32
}

fn player(p: u32) -> u32 {
    GAME + 7011 + 331 * p
}

/// Units 1 to 4 in a pool of 6, unit 5 an empty slot; unit 1 is the script's own. Player 0 is allied with player 2 only.
fn world() -> Fake {
    let mut f = Fake { mem: vec![0; 0x70000], region: 0, lava: 1, mission_calls: 0 };
    f.w16(GAME + 82769, POOL);
    f.w16(GAME + 82767, 25);
    f.w8(GAME + 82559, 3);
    f.set_ref(GAME + 82775, UNITS);
    for id in 1..=4 {
        let u = unit(id);
        f.w16(u + 166, 10 + id as u16);
        f.w16(u + 168, id as u16);
        f.w8(u + 255, (id as u8 - 1) % 3);
        f.set_ref(u + 150, player((id as u32 - 1) % 3));
    }
    f.w16(unit(1) + 184, 7);
    f.w32(unit(1) + 260, 0.5f32.to_bits());
    f.w32(unit(2) + 260, (-0.0f32).to_bits());
    f.w32(unit(3) + 260, 0.25f32.to_bits());
    f.w8(unit(1) + 270, 0b100);
    f.w8(unit(3) + 270, 0b011);
    f.set_ref(unit(1) + 138, unit(3));
    f.set_ref(unit(3) + 134, unit(1));
    f.set_ref(unit(3) + 142, unit(4));
    f.set_ref(unit(4) + 134, unit(1));
    f.w8(player(0) + 264 + 2, 1);
    f.w32(player(0), 1);
    f.w32(player(1), 0);
    f.w32(player(2), 0x100);
    f.w16(player(0) + 252, 12);
    f.w16(player(1) + 252, (-3i16) as u16);
    let info = 0x50000;
    f.set_ref(player(1) + 39, info);
    f.w8(info + 149, 2);
    f
}

const SET1: [i32; 8] = [32, 69, 70, 71, 72, 73, 74, 75];
const SET2: [i32; 12] = [81, 82, 83, 90, 92, 93, 110, 270, 271, 370, 371, 372];
const UNIT_ROWS: [i32; 8] = [72, 73, 74, 75, 81, 82, 83, 110];
const PLAYER_ROWS: [i32; 3] = [90, 92, 93];

/// Every number of both sets with its arguments and the answer the world above gives.
fn cases() -> Vec<(i32, i32, i32, i32)> {
    vec![
        (32, 0, 0, 700),
        (69, 0, 0, 1),
        (70, 0, 0, 250),
        (71, 0, 0, 1),
        (72, 3, 0, 2),
        (72, 0, 0, 0),
        (73, 0, 0, 1 - (0.5f32 * -99.0) as i32),
        (73, 2, 0, 0),
        (73, 3, 0, 1 - (0.25f32 * -99.0) as i32),
        (73, 4, 0, 0),
        (74, 3, 0, 1),
        (74, 2, 0, 0),
        (74, 1, 0, 0),
        (74, 0, 0, 0),
        (75, 0, 0, 1),
        (75, 4, 0, 1),
        (81, 3, 0, 4),
        (81, 0, 0, 0),
        (82, 3, 0, 1),
        (82, 0, 0, 0),
        (83, 0, 0, 3),
        (83, 3, 0, 0),
        (90, 0, 0, 1),
        (90, 1, 0, 0),
        (90, 2, 0, 1),
        (92, 1, 0, 2),
        (92, 0, 0, 0),
        (93, 0, 0, 12),
        (93, 1, 0, -3),
        (110, 0, 0, 1),
        (110, 3, 0, 0),
        (270, 0, 0, 3 << 16),
        (271, 0, 0, 1),
        (370, 0x0010fff0, 0, -16),
        (371, 0x0010fff0, 0, 17),
        (372, 17, -16, 0x0010fff0),
    ]
}

fn set_of(num: i32) -> (bool, bool) {
    (SET1.contains(&num), SET2.contains(&num))
}

#[test]
fn every_number_answers_with_its_set_on() {
    for &n in SET1.iter().chain(&SET2) {
        assert!(cases().iter().any(|c| c.0 == n), "no case for {n}");
    }
    for (n, a, b, want) in cases() {
        let mut f = world();
        let (one, two) = set_of(n);
        f.sets(one, two);
        assert_eq!(value(&mut f, unit(1), n, a, b), Some(want), "value {n} of ({a}, {b})");
    }
}

#[test]
fn every_number_reads_as_any_other_with_its_set_off() {
    for (n, a, b, _) in cases() {
        let (one, two) = set_of(n);
        let mut base = world();
        assert_eq!(value(&mut base, unit(1), n, a, b), None, "value {n} with the base set");
        let mut other = world();
        other.sets(!one, !two);
        assert_eq!(value(&mut other, unit(1), n, a, b), None, "value {n} with only the other set on");
        assert_eq!(base.mission_calls + other.mission_calls, 0, "value {n} called GetMissionParams");
    }
}

#[test]
fn lava_world_follows_the_mission_params() {
    let mut f = world();
    f.sets(false, true);
    f.lava = 0;
    assert_eq!(value(&mut f, unit(1), 271, 0, 0), Some(0));
    assert_eq!(f.mission_calls, 1);
}

#[test]
fn an_empty_slot_or_an_id_out_of_range_gives_0() {
    for &n in &UNIT_ROWS {
        for id in [EMPTY, POOL as i32, POOL as i32 + 1, -1, 0x10001, i32::MIN] {
            let mut f = world();
            f.sets(true, true);
            assert_eq!(value(&mut f, unit(1), n, id, 0), Some(0), "value {n} of unit {id}");
        }
    }
    for &n in &PLAYER_ROWS {
        for p in [10, -1, i32::MAX] {
            let mut f = world();
            f.sets(true, true);
            assert_eq!(value(&mut f, unit(1), n, p, 0), Some(0), "value {n} of player {p}");
        }
    }
}

#[test]
fn the_values_of_no_set_stay_unanswered() {
    let other = [0, 1, 4, 17, 20, 29, 94, 100, 105, 107, 130, 136, 138, 178, 273, 280, 314, -1, 65536];
    for n in other {
        let mut f = world();
        f.sets(true, true);
        assert_eq!(value(&mut f, unit(1), n, 1, 1), None, "value {n}");
    }
}

#[test]
fn joining_the_halves_gives_the_value_back() {
    let mut x: u32 = 0x1234_5678;
    let mut values = vec![0, 1, -1, 0x7fff, 0x8000, 0xffff, 0x10000, -0x8000, -0x8001, i32::MIN, i32::MAX, 0x0010fff0];
    for _ in 0..100_000 {
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        values.push(x as i32);
    }
    let mut f = world();
    f.sets(false, true);
    for a in values {
        let lo = value(&mut f, unit(1), 370, a, 0).unwrap();
        let hi = value(&mut f, unit(1), 371, a, 0).unwrap();
        assert_eq!((lo, hi), (low_half(a), high_half(a)));
        assert!((-0x8000..0x8000).contains(&lo), "{a:#x}");
        assert_eq!(value(&mut f, unit(1), 372, hi, lo), Some(a), "{a:#x}");
        assert_eq!(join_halves(hi, lo), a);
    }
}

#[test]
fn division_by_zero_and_the_overflow_run_on() {
    assert_eq!(cob_div(5, 0), 0);
    assert_eq!(cob_div(i32::MIN, 0), 0);
    assert_eq!(cob_div(i32::MIN, -1), i32::MIN);
    assert_eq!(cob_div(7, -2), -3);
    assert_eq!(cob_div(-7, 2), -3);
    assert_eq!(cob_div(i32::MAX, 1), i32::MAX);
}
