//! The unit values of the two value sets (specs/scripts.md, section 4, "The value sets"), read only in a build with
//! the `mods` feature.

/// What the value sets read of the shared memory, and the one import they make.
pub trait World {
    fn r8(&self, a: u32) -> u8;
    fn r16(&self, a: u32) -> u16;
    fn r32(&self, a: u32) -> u32;
    fn block_base(&self) -> u32;
    fn game(&self) -> u32;
    /// `g_modRegion`: 0 with the base set.
    fn mod_region(&self) -> u32;
    fn mission_params(&mut self, out: &mut [u32; 31]);
}

const OPTIONS: u32 = 64;
const OPT_SET1: u32 = OPTIONS + 4;
const OPT_SET2: u32 = OPTIONS + 8;

const G_PLAYERS: u32 = 7011;
const G_SEA_LEVEL: u32 = 82559;
const G_UNITS_PER_PLAYER: u32 = 82767;
const G_POOL_COUNT: u32 = 82769;
const G_UNITS: u32 = 82775;

const P_SIZE: u32 = 331;
const P_ACTIVE: u32 = 0;
const P_INFO: u32 = 39;
const P_KILLS: u32 = 252;
const P_ALLIED: u32 = 264;
const I_SIDE: u32 = 149;

const U_SIZE: u32 = 280;
const U_CARRIER: u32 = 134;
const U_CARGO: u32 = 138;
const U_CARGO_NEXT: u32 = 142;
const U_PLAYER: u32 = 150;
const U_DEF_INDEX: u32 = 166;
const U_ID: u32 = 168;
const U_KILL_COUNT: u32 = 184;
const U_PLAYER_INDEX: u32 = 255;
const U_BUILD_LEFT: u32 = 260;
const U_ACTIVATE: u32 = 270;

const MP_LAVA_WORLD: usize = 20 / 4;

/// Which value set a number belongs to, if any.
fn set_of(num: i32) -> u32 {
    match num {
        32 | 69..=75 => 1,
        81..=83 | 90 | 92 | 93 | 110 | 270 | 271 | 370..=372 => 2,
        _ => 0,
    }
}

fn set_on<W: World>(w: &W, set: u32) -> bool {
    let region = w.mod_region();
    region != 0 && w.r32(region + if set == 1 { OPT_SET1 } else { OPT_SET2 }) != 0
}

fn rf<W: World>(w: &W, a: u32) -> u32 {
    match w.r32(a) {
        0 => 0,
        o => w.block_base().wrapping_add(o),
    }
}

/// The unit of id `x`, or 0 for none; `this` is what id 0 names.
fn unit_of<W: World>(w: &W, x: i32, this: u32) -> u32 {
    if x == 0 {
        return this;
    }
    let g = w.game();
    if x < 1 || x > w.r16(g + G_POOL_COUNT) as i32 - 1 {
        return 0;
    }
    let u = rf(w, g + G_UNITS).wrapping_add(U_SIZE * x as u32);
    if w.r16(u + U_DEF_INDEX) == 0 {
        0
    } else {
        u
    }
}

fn player_of<W: World>(w: &W, p: i32) -> u32 {
    if (0..=9).contains(&p) {
        w.game() + G_PLAYERS + P_SIZE * p as u32
    } else {
        0
    }
}

fn id_at<W: World>(w: &W, a: u32) -> i32 {
    match rf(w, a) {
        0 => 0,
        u => w.r16(u + U_ID) as i32,
    }
}

/// The low half of a packed position: its low 16 bits, signed.
pub fn low_half(a: i32) -> i32 {
    a as i16 as i32
}

/// The high half, which a negative low half borrows from.
pub fn high_half(a: i32) -> i32 {
    a.wrapping_sub(low_half(a)) >> 16
}

pub fn join_halves(hi: i32, lo: i32) -> i32 {
    hi.wrapping_shl(16).wrapping_add(lo)
}

/// Unit value `num` of `u` when `num` is in a value set that is on, else `None`.
pub fn value<W: World>(w: &mut W, u: u32, num: i32, a: i32, b: i32) -> Option<i32> {
    let set = set_of(num);
    if set == 0 || !set_on(w, set) {
        return None;
    }
    let v = match num {
        32 => w.r16(u + U_KILL_COUNT) as i32 * 100,
        69 => 1,
        70 => w.r16(w.game() + G_UNITS_PER_PLAYER) as i32 * 10,
        71 => w.r16(u + U_ID) as i32,
        72 => match unit_of(w, a, 0) {
            0 => 0,
            t => w.r8(t + U_PLAYER_INDEX) as i32,
        },
        73 => match unit_of(w, a, u) {
            0 => 0,
            t => {
                let bl = f32::from_bits(w.r32(t + U_BUILD_LEFT));
                if bl == 0.0 {
                    0
                } else {
                    1i32.wrapping_sub(super::math::ftol((bl * -99.0f32) as f64))
                }
            }
        },
        74 => {
            let (t, pl) = (unit_of(w, a, 0), rf(w, u + U_PLAYER));
            if t == 0 || pl == 0 {
                0
            } else {
                (w.r8(pl + P_ALLIED + w.r8(t + U_PLAYER_INDEX) as u32) != 0) as i32
            }
        }
        75 => (unit_of(w, a, u) != 0) as i32,
        81..=83 => match unit_of(w, a, u) {
            0 => 0,
            t => id_at(w, t + [U_CARGO_NEXT, U_CARRIER, U_CARGO][(num - 81) as usize]),
        },
        90 | 92 | 93 => match player_of(w, a) {
            0 => 0,
            p => match num {
                90 => (w.r32(p + P_ACTIVE) != 0) as i32,
                92 => match rf(w, p + P_INFO) {
                    0 => 0,
                    info => w.r8(info + I_SIDE) as i32,
                },
                _ => w.r16(p + P_KILLS) as i16 as i32,
            },
        },
        110 => match unit_of(w, a, u) {
            0 => 0,
            t => ((w.r8(t + U_ACTIVATE) >> 2) & 1) as i32,
        },
        270 => (w.r8(w.game() + G_SEA_LEVEL) as i32) << 16,
        271 => {
            let mut params = [0u32; 31];
            w.mission_params(&mut params);
            (params[MP_LAVA_WORLD] != 0) as i32
        }
        370 => low_half(a),
        371 => high_half(a),
        _ => join_halves(a, b),
    };
    Some(v)
}
