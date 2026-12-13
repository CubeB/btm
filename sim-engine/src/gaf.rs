//! The GAF services over the memory (module-abi 9.3; layouts 7.1), apart from the wasm plumbing so they can be tested.
//!
//! * Frame table (an animation, load data): u16 frame count at +0, u8 loop flag at +2, 8-byte entries from +40:
//!   u32 frame address, u32 duration in ticks.
//! * Cursor (`Handle`, 12 bytes of the block): u16 frame index at +0, u16 ticks left at +2, u8 loop flag at +4,
//!   u32 animation address at +8 (0: no animation).
use sim::mem::Mem;

pub const TABLE_HEAD: u32 = 48;
pub const ENTRIES: u32 = 40;

fn ok(m: &Mem, addr: u32, len: u32) -> bool {
    addr as u64 + len as u64 <= m.bytes.len() as u64
}

/// `GetGafFrame(table, index)`: the frame address, 0 for an index outside the table.
pub fn get_frame(m: &Mem, t: u32, i: i32) -> u32 {
    if t != 0 && i >= 0 && ok(m, t, TABLE_HEAD) && (i as u32) < m.r16(t) as u32 && ok(m, t + ENTRIES + 8 * i as u32, 8) {
        m.r32(t + ENTRIES + 8 * i as u32)
    } else {
        0
    }
}

fn duration(m: &Mem, anim: u32, i: u32) -> u32 {
    if ok(m, anim + ENTRIES + 8 * i, 8) {
        m.r32(anim + ENTRIES + 4 + 8 * i)
    } else {
        0
    }
}

/// `InitGafSequence(cursor, animation, index)`: starts at `index` (the first frame when it is not below the count).
pub fn init(m: &mut Mem, cur: u32, anim: u32, idx: i32) {
    if cur != 0 && anim != 0 && idx >= 0 && ok(m, cur, 12) && ok(m, anim, TABLE_HEAD) {
        let count = m.r16(anim) as u32;
        let i = if (idx as u32) < count { idx as u32 } else { 0 };
        let dur = if count > 0 { duration(m, anim, i) } else { 0 };
        m.w16(cur, i as u16);
        m.w16(cur + 2, dur as u16);
        m.w8(cur + 4, m.r8(anim + 2));
        m.w32(cur + 8, anim);
    }
}

/// `StepGafSequence(cursor)`: 1 when the cursor moved to the next frame or ended, 0 when it stayed.
pub fn step(m: &mut Mem, cur: u32) -> i32 {
    if cur == 0 || !ok(m, cur, 12) {
        return 0;
    }
    let anim = m.r32(cur + 8);
    if anim == 0 {
        return 0;
    }
    let ticks = m.r16(cur + 2) as u32;
    if ticks >= 2 {
        m.w16(cur + 2, (ticks - 1) as u16);
        return 0;
    }
    let count = if ok(m, anim, 2) { m.r16(anim) as u32 } else { 0 };
    let mut i = m.r16(cur) as u32 + 1;
    if i >= count {
        if m.r8(cur + 4) != 0 && count > 0 {
            i = 0;
        } else {
            m.w32(cur + 8, 0); // the animation ends: the cursor drops it
            return 1;
        }
    }
    m.w16(cur, i as u16);
    m.w16(cur + 2, duration(m, anim, i) as u16);
    1
}

/// `GetGafSequenceFrame(cursor)`: the frame the cursor shows, 0 with no animation or past the end.
pub fn sequence_frame(m: &Mem, cur: u32) -> u32 {
    if cur != 0 && ok(m, cur, 12) {
        let anim = m.r32(cur + 8);
        if anim != 0 && ok(m, anim, TABLE_HEAD) {
            let (i, count) = (m.r16(cur) as u32, m.r16(anim) as u32);
            if i < count && ok(m, anim + ENTRIES + 8 * i, 8) {
                return m.r32(anim + ENTRIES + 8 * i);
            }
        }
    }
    0
}

#[cfg(test)]
mod tests {
    use super::*;

    /// a 3-frame table at 0x100 (durations 1, 3, 2; loop flag `looped`) and a cursor at 0x20
    fn setup(buf: &mut Vec<u8>, looped: u8) {
        let mut m = Mem::new(buf);
        m.w16(0x100, 3);
        m.w8(0x102, looped);
        for (i, (f, d)) in [(0x400u32, 1u32), (0x500, 3), (0x600, 2)].iter().enumerate() {
            m.w32(0x100 + 40 + 8 * i as u32, *f);
            m.w32(0x100 + 44 + 8 * i as u32, *d);
        }
    }

    #[test]
    fn frames_and_bounds() {
        let mut b = vec![0u8; 0x1000];
        setup(&mut b, 0);
        let m = Mem::new(&mut b);
        assert_eq!(get_frame(&m, 0x100, 0), 0x400);
        assert_eq!(get_frame(&m, 0x100, 2), 0x600);
        assert_eq!(get_frame(&m, 0x100, 3), 0);
        assert_eq!(get_frame(&m, 0x100, -1), 0);
        assert_eq!(get_frame(&m, 0, 0), 0);
    }

    #[test]
    fn sequence_ends_when_it_does_not_loop() {
        let mut b = vec![0u8; 0x1000];
        setup(&mut b, 0);
        let mut m = Mem::new(&mut b);
        init(&mut m, 0x20, 0x100, 0);
        assert_eq!((m.r16(0x20), m.r16(0x22), m.r8(0x24), m.r32(0x28)), (0, 1, 0, 0x100));
        assert_eq!(sequence_frame(&m, 0x20), 0x400);
        // frame 0 has 1 tick left: the first step moves to frame 1 (3 ticks)
        assert_eq!(step(&mut m, 0x20), 1);
        assert_eq!((m.r16(0x20), m.r16(0x22)), (1, 3));
        assert_eq!((step(&mut m, 0x20), step(&mut m, 0x20)), (0, 0)); // 3 -> 2 -> 1
        assert_eq!(step(&mut m, 0x20), 1); // to frame 2 (2 ticks)
        assert_eq!(sequence_frame(&m, 0x20), 0x600);
        assert_eq!(step(&mut m, 0x20), 0); // 2 -> 1
        assert_eq!(step(&mut m, 0x20), 1); // past the last frame: the animation is dropped
        assert_eq!(m.r32(0x28), 0);
        assert_eq!(sequence_frame(&m, 0x20), 0);
        assert_eq!(step(&mut m, 0x20), 0); // no animation: stays
    }

    #[test]
    fn sequence_loops_with_the_flag_and_index_past_count_starts_at_zero() {
        let mut b = vec![0u8; 0x1000];
        setup(&mut b, 1);
        let mut m = Mem::new(&mut b);
        init(&mut m, 0x20, 0x100, 7);
        assert_eq!(m.r16(0x20), 0);
        init(&mut m, 0x20, 0x100, 2);
        assert_eq!((m.r16(0x20), m.r16(0x22), m.r8(0x24)), (2, 2, 1));
        assert_eq!((step(&mut m, 0x20), step(&mut m, 0x20)), (0, 1));
        assert_eq!((m.r16(0x20), m.r32(0x28)), (0, 0x100)); // back to the first frame
    }
}
