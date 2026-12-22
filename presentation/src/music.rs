//! The music part (specs/presentation-music.md): the music player (section 3), the category changes and the picks (4.3 to 4.5), the
//! mood sampler (4.8), the ends of tracks and fades (4.9), the narration (4.10) and the console's music commands (4.12). The state is
//! in the presentation memory; the category table, the locked track, the selected track and the options are the options part's
//! (`dlg::D`), which the music page shares.

use crate::cap;
use crate::dlg;
use crate::frame;
use crate::mem::*;
use crate::musicraw as raw;
use crate::view::*;

const IN_TRACK_END: u32 = 12;
const IN_MUSIC_MODE: u32 = 13;
const IN_MUSIC_PLAY: u32 = 14;
const IN_MUSIC_STOP: u32 = 15;
const EV_CD_ACTIVITY: u32 = 12;

const STOPPED: i32 = 0;
const PLAYING: i32 = 1;
const PAUSED: i32 = 2;

#[repr(C)]
struct M {
    /// N, the number of tracks (4.2).
    n: i32,
    cur: i32,
    play: i32,
    cat: i32,
    order: i32,
    switch: i32,
    fade: i32,
    /// 1 when the frame's ends are taken after the speech step (4.1, step 7).
    late: i32,
    // the mood sampler
    amounts: [i32; 30],
    idx: i32,
    last_clock: u32,
    count: i32,
    last_mood: i32,
    clock: u32,
    active: i32,
    start_frame: i32,
    ended: i32,
    prev_units: u32,
    // what the frame before left for this one
    pend_load: i32,
    pend_end: i32,
    // the exit question's Yes with the desktop intent: the stop is made at `Shutdown`
    desktop_leave: i32,
    narr: [u8; 288],
}

#[inline(always)]
unsafe fn m() -> &'static mut M {
    &mut *(R_MUSIC as *mut M)
}

const _: () = assert!(core::mem::size_of::<M>() <= 0x1000);

/// The category table's index for track `t`: the table has 104 entries.
#[inline(always)]
fn ci(t: i32) -> usize {
    t.clamp(0, 103) as usize
}

// ---------------------------------------------------------------------------------------------------------------------
// The calls: a request of a control's pass at the end of a frame is kept with the pass's sounds (cap.rs).

unsafe fn emit(op: u8, a: i32, b: i32) {
    if cap::on() {
        return cap::rec(op, [a, b, 0, 0, 0, 0, 0, 0], 0);
    }
    cap::make_music(op, a, b);
}

unsafe fn playing() -> bool {
    raw::Playing() != 0
}

/// Whether the player knows the host's `TrackCount` (the answer at `Load`) and the number of tracks.
pub unsafe fn tracks() -> i32 {
    m().n
}

pub unsafe fn current_track() -> i32 {
    m().cur
}

/// `Load` (4.2): the player's first values and the mood sampler's.
pub unsafe fn load(at_menus: bool) {
    zero(R_MUSIC, core::mem::size_of::<M>());
    // the clock's latch (4.8) is the frame part's: a frame with a `frameTime` above 0 sets it
    frame::reset_live();
    let s = m();
    // the category table has 104 entries (tracks 0 to 103): a larger answer is held to 103 (NONCONFORMANT.md)
    s.n = raw::TrackCount().clamp(0, 103);
    s.cur = (s.n > 0) as i32;
    s.cat = 0;
    s.order = 4;
    s.switch = 1;
    s.last_mood = -1;
    s.active = !at_menus as i32;
}

// ---------------------------------------------------------------------------------------------------------------------
// 4.3 a change of category, 4.4 the pick, 4.5 plays and stops.

/// A change to category `c` (4.3).
pub unsafe fn set_category(c: i32) {
    let s = m();
    if c == s.cat || !(0..=4).contains(&c) {
        return;
    }
    let faded = s.order == 4 || c == 2 || c == 3;
    let mut fade = 0;
    let mut pick_now = false;
    if faded {
        if s.cat == 4 || s.fade != 0 {
            s.fade = 0;
            pick_now = true;
        } else {
            fade = 1;
            s.fade = 1;
        }
    }
    emit(cap::MUS_CAT, c, fade);
    s.cat = c;
    if pick_now {
        pick();
    }
}

/// A stop inside a pick or after a request: the current track, the play state and the fade (4.5).
unsafe fn stop_state() {
    let s = m();
    s.cur = (s.n > 0) as i32;
    s.play = STOPPED;
    s.fade = 0;
}

/// A stop that a rule of 4.6 or 4.7 asks for: `StopMusic`, whatever the state, then the stop.
pub unsafe fn stop_request() {
    emit(cap::MUS_STOP, 0, 0);
    stop_state();
}

/// Plays track `k` (4.5).
pub unsafe fn play_track(k: i32) {
    let s = m();
    if s.switch != 0 && k == 0 {
        s.play = PLAYING;
        pick();
    } else {
        play_from_pick(k);
    }
}

/// `play_track` for a track of 1 and up, which is all a pick asks for (so that a pick does not call itself).
unsafe fn play_from_pick(k: i32) {
    let s = m();
    if s.switch == 0 {
        return;
    }
    if k > s.n {
        s.play = PLAYING;
        s.cur = k;
        return;
    }
    if playing() && k == s.cur {
        s.play = PLAYING;
        return;
    }
    s.play = PLAYING;
    emit(cap::MUS_TRACK, k, 0);
    s.cur = k;
}

/// The pick (4.4).
#[inline(never)]
pub unsafe fn pick() {
    let s = m();
    if s.n == 0 {
        return;
    }
    if s.cat == 4 {
        stop_state();
        return;
    }
    if s.play == PAUSED {
        return;
    }
    let d = dlg::d();
    if (s.cat == 0 || s.cat == 1) && (1..=3).contains(&s.order) {
        if s.order == 1 {
            if !playing() {
                let next = if s.cur < 1 { 1 } else { s.cur + 1 };
                play_from_pick(next);
                s.cur = if next > s.n { 1 } else { next };
            }
        } else if s.order == 2 {
            if !playing() {
                let r = crate::draw() as i32;
                play_from_pick(r % s.n + 1);
            }
        } else if !playing() || s.cur != d.locked_track {
            if d.locked_track == 0 {
                d.locked_track = 1;
            }
            play_from_pick(d.locked_track);
        }
        s.play = PLAYING;
        return;
    }
    let mut r = (crate::draw() & 15) as i32;
    if r == 0 {
        r = 1;
    }
    if !(playing() && d.cat[ci(s.cur)] as i32 == s.cat) {
        let mut k = 0;
        for t in 1..=s.n {
            if d.cat[ci(t)] as i32 == s.cat {
                k += 1;
            }
        }
        if k == 0 {
            stop_state();
        } else {
            let mut want = (r - 1) % k + 1;
            let mut t = s.cur;
            // the track after the current one up to N, then 1 up to the current track itself
            let mut found = 0;
            for _ in 0..s.n {
                t = if t >= s.n { 1 } else { t + 1 };
                if d.cat[ci(t)] as i32 == s.cat {
                    want -= 1;
                    if want == 0 {
                        found = t;
                        break;
                    }
                }
            }
            play_from_pick(found);
        }
    }
    s.play = PLAYING;
}

/// A pause or a resume (4.5): the in-match options menu's opening and close.
pub unsafe fn pause() {
    let s = m();
    if s.switch == 0 || s.play == STOPPED {
        return;
    }
    emit(cap::MUS_PAUSE, 0, 0);
    s.play = PAUSED;
}

pub unsafe fn resume() {
    let s = m();
    if s.switch == 0 || s.play == STOPPED {
        return;
    }
    emit(cap::MUS_RESUME, 0, 0);
    s.play = PLAYING;
}

/// A selection of track `k` (4.5): the track the page selects.
pub unsafe fn select(k: i32) -> i32 {
    let s = m();
    if s.n == 0 {
        return 0;
    }
    let mut k = k;
    if k > s.n {
        k %= s.n;
    }
    if s.play == PLAYING {
        play_track(k);
        s.cur
    } else {
        s.cur = k;
        k
    }
}

/// `SetMusicVolume` with the options' music volume (4.7).
pub unsafe fn set_volume() {
    emit(cap::MUS_VOL, dlg::d().music_vol, 0);
}

// ---------------------------------------------------------------------------------------------------------------------
// 4.7 the music page's controls.

pub unsafe fn set_order(o: i32) {
    m().order = o;
}

/// `NOTRAK`: the switch takes the option; off asks for a stop.
pub unsafe fn notrak() {
    let s = m();
    s.switch = (dlg::d().cd_music != 0) as i32;
    if s.switch == 0 {
        stop_request();
    }
}

/// The restored player's order of `UNDO` and `CANCEL`: the order, then the pick when the CD music option changes (4.7).
pub unsafe fn undo(order: i32, cd: i32, locked: i32, vol: i32) {
    let d = dlg::d();
    m().order = order;
    d.music_vol = vol;
    if d.cd_music != cd {
        pick();
    }
    d.cd_music = cd;
    if locked <= m().n {
        d.locked_track = locked;
    }
    set_volume();
}

/// Music page `RESTORE` (4.7).
pub unsafe fn restore() {
    let d = dlg::d();
    d.music_vol = 32;
    if d.cd_music == 0 {
        d.cd_music = 1;
        pick();
    }
    set_volume();
}

/// The page's close: a stop in the menus, the pick in a match (Q4).
pub unsafe fn page_close(menus: bool) {
    if menus {
        stop_request();
    } else {
        pick();
    }
}

/// A disc button of the page (`CDPLAY`, `CDNEXT`, `CDPREV`, `CDSTOP`): the selected track changes as 4.7 says.
pub unsafe fn disc(name: &[u8]) -> bool {
    let d = dlg::d();
    let n = m().n;
    if name == b"CDPLAY" {
        play_track(d.sel_track);
    } else if name == b"CDNEXT" {
        let k = if d.sel_track + 1 > n { 1 } else { d.sel_track + 1 };
        d.sel_track = select(k);
    } else if name == b"CDPREV" {
        let k = if d.sel_track - 1 < 1 { n } else { d.sel_track - 1 };
        d.sel_track = select(k);
    } else if name == b"CDSTOP" {
        stop_request();
        d.sel_track = select(1);
    } else {
        return false;
    }
    true
}

// ---------------------------------------------------------------------------------------------------------------------
// 4.9 the ends of tracks and fades, 4.12 the console's commands.

unsafe fn track_end() {
    let s = m();
    if s.fade != 0 {
        s.fade = 0;
        pick();
    } else if s.play == PLAYING && !playing() {
        pick();
    }
}

unsafe fn take_ends() {
    for i in 0..frame::input_count() {
        let p = frame::input_at(i);
        if r32(p) == IN_TRACK_END {
            track_end();
        }
    }
}

unsafe fn console_commands() {
    for i in 0..frame::input_count() {
        let p = frame::input_at(i);
        let a = ri32(p + 4);
        match r32(p) {
            IN_MUSIC_MODE => set_category(a),
            IN_MUSIC_PLAY => {
                let s = m();
                if s.switch != 0 {
                    if a == 0 {
                        s.play = PLAYING;
                        pick();
                    } else if a >= 1 && a <= s.n {
                        play_track(a);
                    }
                }
            }
            IN_MUSIC_STOP => stop_request(),
            _ => {}
        }
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// The frame (4.1).

/// The start of a frame, after `FrameBegin`: the music clock, the session's volume, the requests of the match's load and end, the
/// ends with no fade in progress and the console's commands (4.1, steps 1 to 3).
pub unsafe fn frame_start() {
    let s = m();
    let f = g().frame;
    let ft = frame::frame_time();
    s.clock = if frame::live() {
        s.clock.wrapping_add(ft as u32)
    } else {
        (33u32.wrapping_mul((f as u32).wrapping_sub(1)).wrapping_mul(30)) / 1000
    };
    if f == 1 {
        set_volume();
    }
    if s.pend_load != 0 {
        s.pend_load = 0;
        set_category(0);
        if !playing() {
            pick();
        }
    }
    if s.pend_end != 0 {
        s.pend_end = 0;
        stop_request();
        set_category(4);
    }
    s.late = (s.fade != 0) as i32;
    if s.late == 0 {
        take_ends();
    }
    console_commands();
    // the frames after the match's end that hold its removal can no longer sample
    if s.ended != 0 && g().steps == 0 && g().view == 0 && f > s.ended {
        s.active = 0;
    }
}

/// The ends of a frame with a fade in progress, after the speech step (4.1, step 7).
pub unsafe fn ends_late() {
    if m().late != 0 {
        take_ends();
    }
}

/// A sim event of the frame (4.8, the meter).
pub unsafe fn event(ev: usize) {
    if frame::ev_kind(ev) == EV_CD_ACTIVITY {
        let s = m();
        s.amounts[s.idx as usize] = s.amounts[s.idx as usize].wrapping_add(frame::ev_arg(ev, 0));
    }
}

/// The mood sampler (4.8), after the frame's controls and before its events.
pub unsafe fn sample() {
    let s = m();
    let gg = g();
    if s.active == 0 || gg.left != 0 || gg.frame <= s.start_frame {
        return;
    }
    if s.clock <= s.last_clock.wrapping_add(30) {
        return;
    }
    s.count = s.count.wrapping_add(1);
    if s.count > 10 {
        let mut total = 0i32;
        for a in s.amounts {
            total = total.wrapping_add(a);
        }
        let mut recent = 0i32;
        for k in 1..=5 {
            recent = recent.wrapping_add(s.amounts[((s.idx + 30 - k) % 30) as usize]);
        }
        let mut mood = s.last_mood;
        if s.cat == 0 && (total > 50 || recent > 30) && s.prev_units > 30 {
            mood = 1;
        } else if s.cat == 1 && total < 10 && recent == 0 && s.count > 60 {
            mood = 0;
        }
        if mood != s.last_mood {
            set_category(mood);
            s.count = 0;
            s.last_mood = mood;
        }
    }
    s.idx = (s.idx + 1) % 30;
    s.amounts[s.idx as usize] = 0;
    s.last_clock = s.clock;
}

/// The end of a frame: what the next frame starts with, and the controller's unit count for its sample.
pub unsafe fn frame_end() {
    let s = m();
    let gg = g();
    s.pend_load = (gg.match_event == 1) as i32;
    s.pend_end = (gg.match_event == 2 && gg.left == 0) as i32;
    if gg.match_event == 2 && gg.left == 0 {
        s.ended = gg.frame;
    }
    s.prev_units = 0;
    if gg.view != 0 {
        let c = r8(gg.view + V_CONTROLLER) as usize;
        if c < 10 {
            s.prev_units = r16(gg.view + V_PLAYERS + c * P_SIZE + P_UNIT_COUNT);
        }
    }
}

/// A match the menus start (`StartMatch`): the meter is reset, and sampling begins in the next frame.
pub unsafe fn match_started() {
    let s = m();
    s.amounts = [0; 30];
    s.idx = 0;
    s.active = 1;
    s.ended = 0;
    s.start_frame = g().frame;
}

/// The main menu's opening (4.6).
pub unsafe fn menu_opened() {
    set_category(4);
}

/// The exit question's `Yes` (4.6): the change to 4, then the stop with the main-menu intent; the desktop intent stops at `Shutdown`.
pub unsafe fn leave_yes(desktop: bool) {
    set_category(4);
    if desktop {
        m().desktop_leave = 1;
    } else {
        stop_request();
        m().active = 0;
    }
}

pub unsafe fn shutdown() {
    if m().desktop_leave != 0 {
        m().desktop_leave = 0;
        raw::StopMusic();
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// 4.10 the narration.

/// Asks the host to stream the narration file of a mission key's value: `camps\briefs\`, the value up to its last `.`, then `.WAV`
/// (no request for an empty value, a path over 255 bytes or one with a byte outside 0x20 to 0x7e).
pub unsafe fn narration(value: &[u8]) {
    if value.is_empty() {
        return;
    }
    let v = &value[..value.len().min(255)];
    let stem = match v.iter().rposition(|&c| c == b'.') {
        Some(p) => &v[..p],
        None => v,
    };
    let dir = b"camps\\briefs\\";
    let total = dir.len() + stem.len() + 4;
    if total > 255 {
        return;
    }
    let buf = &mut m().narr;
    let mut n = 0;
    for part in [&dir[..], stem, b".WAV"] {
        for &c in part {
            if !(0x20..=0x7e).contains(&c) {
                return;
            }
            buf[n] = c;
            n += 1;
        }
    }
    buf[n] = 0;
    emit(cap::MUS_NARR, buf.as_ptr() as i32, 0);
}
