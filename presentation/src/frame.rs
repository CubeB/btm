//! The order of a frame (specs/presentation-battle.md 4.D.1, with specs/presentation-sound.md 4.1): the events from before the
//! frame's ticks, the speech step, the inputs, then each tick (its events, the camera and the shake, the particles, the `View`
//! record), then the frame's own drawing.

use crate::mem::*;
use crate::{a, c, d, e, radar};

#[allow(dead_code)] // the event kinds and input words of `docs/presentation-interface.md`, kept as a table
pub const EV_UNIT_SPEECH: u32 = 1;
pub const EV_NANO: u32 = 3;
pub const EV_REVERSE_NANO: u32 = 4;
pub const EV_TELEPORT: u32 = 5;
pub const EV_THRUST: u32 = 6;
pub const EV_WAKE: u32 = 7;
pub const EV_BUBBLES: u32 = 8;
pub const EV_WEAPON_SMOKE: u32 = 9;
pub const EV_TIMED_SUB: u32 = 10;
pub const EV_SHAKE: u32 = 11;
pub const EV_FORCES_DESTROYED: u32 = 13;
pub const EV_FOCUS_COMMANDER: u32 = 19;
#[allow(dead_code)]
pub const EV_PLAYER_TOOK_LEAD: u32 = 21;
pub const EV_PLAYER_LEFT: u32 = 22;
pub const EV_SMOKE: u32 = 27;
pub const EV_WHITE_SMOKE: u32 = 28;
pub const EV_BLACK_SMOKE: u32 = 29;
pub const EV_REMOVE_UNIT_SPEECH: u32 = 32;
#[allow(dead_code)]
pub const EV_MESSAGE: u32 = 33;
pub const EV_RADAR_UNITS: u32 = 34;
pub const EV_RADAR_MAPPED: u32 = 35;

// The fields of a `PresentationFrameInput` (interfaces/presentation.h).
#[allow(dead_code)]
pub const FI_FRAME: usize = 0;
#[allow(dead_code)]
pub const FI_TICK: usize = 4;
#[allow(dead_code)]
pub const FI_STEPS: usize = 8;
pub const FI_INPUT_COUNT: usize = 12;
pub const FI_INPUTS: usize = 16;
pub const FI_EVENT_COUNT: usize = 20;
pub const FI_EVENTS: usize = 24;
#[allow(dead_code)]
pub const FI_VIEW: usize = 28;
#[allow(dead_code)]
pub const FI_MATCH_EVENT: usize = 32;
pub const FI_RADAR_COUNT: usize = 36;
pub const FI_RADAR: usize = 40;
pub const FI_POSE_COUNT: usize = 44;
pub const FI_POSES: usize = 48;

/// The frame input: its fields as the frame was given them.
#[inline(always)]
pub unsafe fn input_u32(off: usize) -> u32 {
    r32(g().input + off)
}

pub unsafe fn event_count() -> usize {
    if g().left != 0 {
        return 0;
    }
    input_u32(FI_EVENT_COUNT) as usize
}
/// The address of event `i` (a `PresentationEvent`: tick at 0, then the 28 bytes of a `ViewMessage`).
pub unsafe fn event_at(i: usize) -> usize {
    input_u32(FI_EVENTS) as usize + i * 32
}
pub unsafe fn ev_tick(ev: usize) -> i32 {
    ri32(ev)
}
pub unsafe fn ev_kind(ev: usize) -> u32 {
    r16(ev + 4)
}
pub unsafe fn ev_flags(ev: usize) -> u32 {
    r16(ev + 6)
}
/// Argument `i` of the event (0 to 5 in the record, 6 to 11 in the continuation record that follows it).
pub unsafe fn ev_arg(ev: usize, i: usize) -> i32 {
    if i < 6 {
        ri32(ev + 8 + i * 4)
    } else {
        ri32(ev + 32 + 8 + (i - 6) * 4)
    }
}
/// True for the second record of an event of more than six arguments (flag bit 15).
pub unsafe fn ev_is_continuation(ev: usize) -> bool {
    ev_flags(ev) & 0x8000 != 0
}

pub unsafe fn input_count() -> usize {
    #[cfg(feature = "mods")]
    if let Some(n) = crate::mods::input_count() {
        return n;
    }
    input_u32(FI_INPUT_COUNT) as usize
}
/// The address of input event `i`: kind, a, b (i32 each).
pub unsafe fn input_at(i: usize) -> usize {
    input_u32(FI_INPUTS) as usize + i * 12
}

pub unsafe fn pose_count() -> usize {
    if g().left != 0 {
        return 0;
    }
    input_u32(FI_POSE_COUNT) as usize
}
/// The address of pose `i`: tick (i32), unit (i32), bank, heading, pitch, dropped (i16 each).
pub unsafe fn pose_at(i: usize) -> usize {
    input_u32(FI_POSES) as usize + i * 16
}

/// The time since the frame before, in thirtieths of a second: 0 in a test-mode frame.
pub unsafe fn frame_time() -> i32 {
    input_u32(52) as i32
}

static mut LIVE: bool = false;

/// A session's `Load` clears the latch.
pub unsafe fn reset_live() {
    LIVE = false;
}

/// Takes the frame's time in, before the frame's music clock.
pub unsafe fn note_time() {
    if frame_time() != 0 {
        LIVE = true;
    }
}

/// A person plays this run: some frame of it had a time, which no frame of a test-mode run has.
pub unsafe fn live() -> bool {
    LIVE
}

pub unsafe fn radar_count() -> usize {
    if g().left != 0 {
        return 0;
    }
    input_u32(FI_RADAR_COUNT) as usize
}
/// The address of radar snapshot `i`: tick (i32), kind (i32), size (i32), bytes (address).
pub unsafe fn radar_at(i: usize) -> usize {
    input_u32(FI_RADAR) as usize + i * 16
}

/// One sim event of the frame, acted on at `tick`: the sound part's requests and every battle part that reads the kind.
unsafe fn dispatch(ev: usize, tick: i32) {
    if ev_is_continuation(ev) {
        return;
    }
    a::EVENT_TICK = tick;
    crate::sound_event(ev);
    crate::music::event(ev);
    a::event(ev, tick);
    d::event(ev, tick);
    e::event(ev, tick);
    crate::panels::event(ev, tick);
    crate::side::event(ev, tick);
    crate::b::event(ev, tick);
    // the minimap's items on its own targets trap in the gate's host (see IMPLEMENTATION-NOTES): only the load's events
    radar::event(ev, tick);
}

/// Handles the frame: everything of `Frame` but the call of `FrameBegin` and `FrameEnd`. Each stage is its own function, so that
/// the frame of `run` holds no locals of the stages (and no stage's frame is added to a deeper one's).
#[inline(never)]
pub unsafe fn run() {
    let gg = g();
    let view = gg.view;
    let mut steps = gg.steps;
    let tick = gg.tick;
    let base = gg.base;
    let mut nev = event_count();

    load_stage(view, nev);

    // the frame's input, the captured output of the pass at the end of the frame before, and the pass before step 1 (4.1)
    crate::ui::frame_begin();
    crate::music::sample();
    // a leave in this frame's pass: the match is gone, the frame's events and ticks are not acted on (4.F.1)
    let left = gg.left != 0;
    if left {
        nev = 0;
        steps = 0;
    }

    let i = events_before(nev, base);
    inputs_stage(view);
    let i = ticks_stage(i, nev, base, tick, steps);
    events_left(i, nev);
    if !(left && view != 0) {
        steps_stage();
    }
    draw_stage(view);
    end_stage(view);
}

#[inline(never)]
unsafe fn load_stage(view: usize, nev: usize) {
    let gg = g();
    // A later match (4.D.1): its load frame makes the battle state again.
    if gg.match_event == 1 && gg.tables != 0 {
        gg.tables = 0;
        gg.in_match = 0;
    }
    // The load's frame: the events of tick 0 of a match come with a frame that has no view; the battle state is made then.
    if view == 0 && (gg.in_match == 0 || crate::fe::load_frame_of_menus()) {
        let mut load_events = false;
        for i in 0..nev {
            if ev_tick(event_at(i)) == 0 {
                load_events = true;
                break;
            }
        }
        if load_events && (gg.tables == 0 || crate::fe::load_frame_of_menus()) {
            crate::battle_load_frame();
        }
    }
    // The first frame with a view.
    if view != 0 && gg.tables == 0 {
        crate::battle_first_view();
    }
}

/// 0. the events from before the frame's ticks (tick <= base), in order; returns the index of the first one left.
#[inline(never)]
unsafe fn events_before(nev: usize, base: i32) -> usize {
    let mut i = 0;
    while i < nev {
        let ev = event_at(i);
        if ev_tick(ev) > base {
            break;
        }
        dispatch(ev, ev_tick(ev));
        i += 1;
    }
    i
}

/// 1. the speech step, then the inputs
#[inline(never)]
unsafe fn inputs_stage(view: usize) {
    crate::speech_and_inputs();
    crate::ui::flush_speech();
    // the sounds that the pass at the end of the frame before asked for: after the speech step, before the frame's sim events
    crate::cap::replay_sound();

    // frame input of the camera (the mouse), before the first tick step
    e::frame_start();
    a::speed_frame_start();
    if view != 0 {
        c::apply_poses();
    }
}

/// 2. each tick; returns the index of the first event left.
#[inline(never)]
unsafe fn ticks_stage(mut i: usize, nev: usize, base: i32, tick: i32, steps: i32) -> usize {
    let mut t = base + 1;
    while t <= tick && steps > 0 {
        while i < nev && ev_tick(event_at(i)) <= t {
            let ev = event_at(i);
            dispatch(ev, t);
            i += 1;
        }
        e::camera_step(t);
        crate::b::fog_tick(t);
        d::step(t);
        let gg = g();
        if gg.draws != gg.draws_reported {
            crate::interface::View(t, gg.draws as i32);
            gg.draws_reported = gg.draws;
        }
        t += 1;
    }
    i
}

/// events left over (a tick beyond the frame's own): act on them at the frame's tick
#[inline(never)]
unsafe fn events_left(mut i: usize, nev: usize) {
    while i < nev {
        let ev = event_at(i);
        dispatch(ev, ev_tick(ev));
        i += 1;
    }
}

/// steps 2 to 4 of the interface part (4.1), the side panel's refresh, the visible list
#[inline(never)]
unsafe fn steps_stage() {
    radar::after_events();
    crate::ui::steps_2_to_4();
    a::expire_messages();
}

/// 3. the frame's own drawing
#[inline(never)]
unsafe fn draw_stage(view: usize) {
    if view == 0 {
        crate::fe::frame();
    }
    if view != 0 {
        if !crate::ui::quitting() && !crate::ui::leaving() {
            a::draw_frame();
            crate::ui::after_draw();
        } else {
            // 4.8.4: the yes of the exit question blanks the screen (to the desktop; a leave: 4.F.1); the frame has no draw of its own
            crate::gui::target_screen();
            crate::display::Clear(0);
        }
    }
}

#[inline(never)]
unsafe fn end_stage(view: usize) {
    let gg = g();
    crate::ui::cursor_line();
    // The match's end (4.D.1): the frame that ends it is drawn like any other; the frame after it (no view) holds the events of the
    // removal of the match's units, and after those events every system of the match is dropped.
    if gg.ending != 0 && view == 0 {
        d::match_end();
        gg.ending = 0;
    }
    if gg.match_event == 2 && gg.left == 0 {
        gg.ending = 1;
        crate::fe_end::ended();
    }
    if view != 0 {
        crate::fe::match_frame();
    }
}
