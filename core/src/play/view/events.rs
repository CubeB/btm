//! The judging of the sim events of a frame (specs/engine-play.md, 4.6 "events"; docs/view.md, "Messages").
use super::fill::blk;
use super::rd::Rd;
use crate::events::Rec;
use crate::play::layout_gen as G;

/// The message kinds: the kinds whose delivery depends on the player.
pub const MESSAGE_KINDS: [u16; 13] = [1, 2, 12, 13, 14, 21, 22, 23, 25, 26, 30, 31, 33];
pub const KIND_RADAR_UNITS: u16 = 34;
pub const KIND_RADAR_MAPPED: u16 = 35;

pub fn is_message_kind(k: u16) -> bool {
    MESSAGE_KINDS.contains(&k)
}

/// Whether the event reaches the module: `rd` is the state at the moment of the judgement, `removal` the rule of the removal's events
/// (kind 1 reaches when the unit's owner is the viewer, alive or not).
pub fn judge(rd: &Rd, game: u32, viewer: u8, controller: u8, rec: &Rec, removal: bool) -> bool {
    let a = &rec.args;
    match rec.kind {
        30 | 31 => (viewer as u32) < 32 && (a[4] >> viewer) & 1 != 0,
        1 => {
            let idx = a[0];
            let pool = rd.r16(game + G::Game::poolCount) as u32;
            if idx >= pool {
                return false;
            }
            let ub = blk(rd.r32(game + G::Game::units));
            let u = ub + idx * G::Unit::SIZE;
            let owner_is_viewer = rd.r8(u + G::Unit::playerIndex) == viewer;
            if removal {
                owner_is_viewer
            } else {
                rd.r16(u + G::Unit::unitDefIndex) != 0 && rd.r32(u + G::Unit::flags) & 0x1000_0000 != 0 && owner_is_viewer
            }
        }
        23 => a[0] == viewer as u32,
        12 => a[1] == controller as u32 || a[2] == controller as u32,
        25 | 26 => a[0] == controller as u32,
        _ => true,
    }
}

/// The 28 bytes of an event as a `ViewMessage` (kind, flags, six arguments).
pub fn message_bytes(rec: &Rec) -> [u8; 28] {
    let mut b = [0u8; 28];
    b[0..2].copy_from_slice(&rec.kind.to_le_bytes());
    b[2..4].copy_from_slice(&rec.flags.to_le_bytes());
    for (i, v) in rec.args.iter().enumerate() {
        b[4 + 4 * i..8 + 4 * i].copy_from_slice(&v.to_le_bytes());
    }
    b
}
