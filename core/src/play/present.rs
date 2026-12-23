//! The presentation module's host: the imports of the groups `display`, `sound`, `interface` and `commands`, the load and frame calls and
//! the logs (display.txt, sound.txt, ui.txt, commands.txt, setup.txt). Owned by the presentation host author.
//!
//! Public API (see the end of each item's doc for who calls it):
//! * `PresentState` (in `Host.present`): the logs, the pending requests and the hook that decides `StartMatch`.
//! * `load(c, &LoadRecord)`: writes `PresentationLoad` to the scratch area and calls the module's `Load`.
//! * `frame(c, &FrameInput) -> FrameOutcome`: lays the frame input out, calls `Frame`, closes the frame's records in every log and hands back
//!   the requests the module made, in order.
//! * `texts(&PresentState) -> Logs`: the text of the five files.
//! * `resolve(group, name)`: the host function of an import.
use super::frame_types::*;
use super::host::*;
use super::machine::*;
use super::routes::Module;
use super::view::tables;
use crate::wasm::{AsContextMut, Val};

mod dispimp;
pub mod display;
pub(crate) mod otherimp;
pub mod test;

pub use test::prestest;

#[allow(unused_imports)]
pub use display::{fnv1a, hb};

/// What the core sets in the `PresentationLoad` record (presentation.h).
#[derive(Clone, Debug, Default)]
pub struct LoadRecord {
    pub view_seed: i32,
    pub width: i32,
    pub height: i32,
    pub crt_seed: i32,
    pub from_save: i32,
    pub camera_x: i32,
    pub camera_z: i32,
    /// the map's name as the scenario spells it (at most 255 bytes; empty for a session at the menus)
    pub map: Vec<u8>,
    pub interface_type: i32,
    /// `PresentationPageBits`: (unit index, bits)
    pub page_bits: Vec<(i32, i32)>,
    pub difficulty: i32,
    pub side: i32,
    pub debug_keys: i32,
}

/// What the core gives one frame (4.6). The view, when `view` is true, has been written to the view region (`VIEW_BASE`) by the caller.
#[derive(Clone, Debug, Default)]
pub struct FrameInput {
    pub frame: u32,
    pub tick: u32,
    pub steps: u32,
    pub view: bool,
    /// a `PresentationMatchEvent`: 0 none, 1 loaded, 2 ended
    pub match_event: i32,
    pub frame_time: i32,
    pub inputs: Vec<FInput>,
    /// The tick of the scenario line that made each input, parallel to `inputs` (0: the frame's own).
    pub input_ticks: Vec<i32>,
    pub parts: FrameParts,
}

/// A slot of the `PresentationMatch` of a `StartMatch` call.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MatchPlayer {
    /// 0 open, 1 AI, 2 human
    pub controller: i32,
    /// None for a null pointer (the default side)
    pub side: Option<String>,
    pub team: i32,
    pub color: i32,
    pub metal: i32,
    pub energy: i32,
}

/// The `PresentationMatch` the module passes to `StartMatch`, with the setup log written from it (4.7).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MatchRecord {
    pub game_type: i32,
    pub campaign: Option<String>,
    pub map: Option<String>,
    pub difficulty: i32,
    pub commander_death: i32,
    pub mapping: i32,
    pub line_of_sight: i32,
    pub los_type: i32,
    pub start_positions: i32,
    pub player_slots: i32,
    pub local_player: i32,
    /// the ten slots (all ten are read from the module's memory; only the first `player_slots` count)
    pub players: Vec<MatchPlayer>,
    /// the text of `setup.txt` for this record (sides spelled by `PresentState.sides`)
    pub setup: String,
}

/// One request of the module, in the order it made them during one `Frame`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Request {
    /// `Pause(paused != 0)`: the paused request.
    Pause(bool),
    /// `Speed`, with the speed after the clamp to 1..=20 (the `speed` record of ui.txt carries the same value).
    Speed(i32),
    /// `RestoreSpeed(speed)`: both speeds set to `speed`, no record.
    RestoreSpeed(i32),
    /// `Console(line)` of a line that starts with `+` (any other chat line is dropped here: it is not sent).
    Console(Vec<u8>),
    /// `Send(event, size)`: `kind` is the first word of the payload (the `PresentationCommandKind` value), `payload` the `size` bytes
    /// exactly as the module wrote them: a unit field is `3315584 + 280 * id` or 0 (see `unit_id_of_ref`).
    Send { kind: u32, payload: Vec<u8> },
    /// An accepted `StartMatch`: the core builds the match from the record and runs the load right after this frame.
    StartMatch(MatchRecord),
    /// `LeaveMatch` while a match is loaded: a live session removes the match after this frame.
    LeaveMatch,
    Scroll { tick: i32, x: i32, z: i32 },
    View { tick: i32, draws: i32 },
    /// The selected units, ascending.
    Select(Vec<i32>),
    Group { n: i32, units: Vec<i32> },
    Groupsel { n: i32, units: Vec<i32> },
}

/// What a `Frame` call gave back.
#[derive(Clone, Debug, Default)]
pub struct FrameOutcome {
    /// `Frame`'s return value (1: the module is done, the run ends after this frame).
    pub ret: i32,
    pub requests: Vec<Request>,
    /// The unit slots of the `model` items that kept a picture in this frame.
    pub drawn_units: Vec<u32>,
}

/// The exact text of the five files a presentation run writes.
#[derive(Clone, Debug, Default)]
pub struct Logs {
    pub display: String,
    pub sound: String,
    pub ui: String,
    pub commands: String,
    pub setup: Option<String>,
}

/// The ref the module writes for unit `id` (`ViewUnit.id`) in a command payload, and back.
pub const UNIT_REF_BASE: u32 = 3315584;
pub const UNIT_REF_STRIDE: u32 = 280;
pub fn unit_ref(id: u32) -> u32 {
    if id == 0 {
        0
    } else {
        UNIT_REF_BASE + UNIT_REF_STRIDE * id
    }
}
/// The unit id a ref of a payload names (None for 0 and for a value that is not a ref of the encoding).
pub fn unit_id_of_ref(r: u32) -> Option<u32> {
    if r >= UNIT_REF_BASE + UNIT_REF_STRIDE && (r - UNIT_REF_BASE) % UNIT_REF_STRIDE == 0 {
        Some((r - UNIT_REF_BASE) / UNIT_REF_STRIDE)
    } else {
        None
    }
}

/// The host's music player (host-display.md, 4.8, "Music"), which plays a live session's music requests.
pub trait MusicPlayer: Send {
    /// The tracks it plays, for a session that starts at the menus.
    fn track_count(&mut self) -> i32;
    fn playing(&mut self) -> bool;
    fn set_category(&mut self, category: i32, fade: bool);
    fn play_track(&mut self, track: i32);
    /// `path` as the module gave it, with its directories.
    fn start_narration(&mut self, path: &str);
    /// A `StopStream`: a narration that has not started does not start. The stream itself is stopped by the sound request.
    fn cancel_narration(&mut self);
    fn stop(&mut self);
    fn pause(&mut self);
    fn resume(&mut self);
    fn set_volume(&mut self, volume: i32);
    /// The ends since the last call, in order: the track's number, 0 after a fade that ended none.
    fn take_ends(&mut self) -> Vec<i32>;
}

/// What the host keeps for the presentation module between calls (the logs, the frame counter, the pending requests).
#[derive(Default)]
pub struct PresentState {
    pub(crate) disp: display::Display,
    /// the digest lines of the frames
    pub display: Vec<String>,
    /// the lines of sound.txt (without the header)
    pub sound: Vec<String>,
    /// the lines of ui.txt (without the header)
    pub ui: Vec<String>,
    /// the `interface` lines of commands.txt
    pub commands: Vec<String>,
    /// setup.txt, written by an accepted `StartMatch`
    pub setup: Option<String>,
    /// the last tick played (the `end` line)
    pub end_tick: u32,
    /// the names of the game's sides in the game's own spelling (side data order); empty: `["Arm", "Core"]`
    pub sides: Vec<String>,
    /// Decides whether the core accepts a `StartMatch` whose basic checks (4.7: null names, bytes, slot count, side names, not while a
    /// match is loaded or pending) passed. The lead supplies the data checks (the map, the mission and the campaign exist, enough start
    /// positions) and, for the gate, the comparison of `MatchRecord.setup` with the scenario's. None: accept.
    pub start_match_hook: Option<Box<dyn FnMut(&MatchRecord) -> bool>>,
    /// the lines of scopes.txt (a diagnostic, see `test`)
    pub scopes: Vec<String>,
    /// a match is loaded (from the frame whose `matchEvent` is LOADED to the one that ends it)
    pub match_loaded: bool,
    /// a `StartMatch` was accepted and the core has not loaded the match yet; the core clears it with `match_started()`
    pub start_pending: bool,
    // the frame being run
    pub(crate) cur_frame: i32,
    pub(crate) cur_tick: i32,
    pub(crate) cur_steps: i32,
    pub(crate) cur_match_event: i32,
    pub(crate) cur_view: bool,
    pub(crate) in_frame: bool,
    pub(crate) requests: Vec<Request>,
    pub(crate) closed: Option<display::Closed>,
    pub(crate) sound_lines_at_start: usize,
    pub(crate) last_model: bool,
    pub(crate) drawn_units: Vec<u32>,
    /// `TrackCount`'s answer: the player's (with none, 16) in a session that starts at the menus, 0 in one that starts in a match
    /// (fixed by the session's first load)
    pub(crate) track_count: Option<i32>,
    /// None: the gate's host answers the music requests, and nothing plays.
    pub music: Option<Box<dyn MusicPlayer>>,
    /// the frame at which the gate's host sends the end of the fade it was asked for last (host-display.md, "The gate's host")
    pub(crate) fade_end: Option<i32>,
}

impl PresentState {
    pub fn new() -> PresentState {
        PresentState::default()
    }
    /// The lead sets the last tick played.
    pub fn set_end(&mut self, tick: u32) {
        self.end_tick = tick;
    }
    /// The core calls it once the match of an accepted `StartMatch` is loaded (the next accepted call is judged against a loaded match).
    pub fn match_started(&mut self) {
        self.start_pending = false;
    }
    /// The core calls it once it has removed a match the player left: no frame says ENDED for a leave, so none clears `match_loaded`.
    pub fn match_left(&mut self) {
        self.match_loaded = false;
    }
    /// `CORE_DISPLAYLIST`-style dump: from now on the display list text (frame lines, items, cursor lines) is kept in `display_list()`.
    pub fn keep_display_list(&mut self) {
        self.disp.list = Some(String::new());
    }
    pub fn display_list(&self) -> &str {
        self.disp.list.as_deref().unwrap_or("")
    }
}

/// The text of the five files.
pub fn texts(st: &PresentState) -> Logs {
    let mut display = String::from("bt-display-digest 1\nlog bt-display 1.2\n");
    for l in &st.display {
        display.push_str(l);
        display.push('\n');
    }
    let mut sound = String::from("bt-sound 1\n");
    for l in &st.sound {
        sound.push_str(l);
        sound.push('\n');
    }
    let mut ui = String::from("bt-ui 2\n");
    for l in &st.ui {
        ui.push_str(l);
        ui.push('\n');
    }
    let mut commands = format!("bt-commands 3\nunits {UNIT_REF_BASE} {UNIT_REF_STRIDE}\n");
    for l in &st.commands {
        commands.push_str(l);
        commands.push('\n');
    }
    commands.push_str(&format!("end {}\n", st.end_tick));
    Logs { display, sound, ui, commands, setup: st.setup.clone() }
}

/// The host function of an import of the groups `display`, `sound`, `music`, `interface` and `commands` of the presentation module.
pub fn resolve(group: &str, name: &str) -> Option<Native> {
    match group {
        "display" => dispimp::resolve(name),
        "sound" | "music" | "interface" | "commands" => otherimp::resolve(group, name),
        _ => None,
    }
}

pub(crate) fn state<'a>(h: &'a mut Host) -> &'a mut PresentState {
    let st = h.present.get_or_insert_with(Default::default);
    if st.disp.list.is_none() && std::env::var_os("CORE_DISPLAYLIST").is_some() {
        st.keep_display_list();
    }
    st
}

fn failure<C: AsContextMut<Data = Host>>(c: &mut C, e: crate::wasm::Error) -> String {
    host(c).fatal.clone().unwrap_or_else(|| e.to_string())
}

pub(super) fn set_fuel<C: AsContextMut<Data = Host>>(c: &mut C) {
    let f = host(c).mods[Module::Presentation as usize].fuel_set;
    if let Some(f) = f {
        let _ = f.call(&mut *c, &[Val::I64(2147483647)], &mut []);
    }
}

fn wr32(h: &Host, a: u32, v: i32) {
    h.mem.w32(a, v as u32)
}

/// Writes the `PresentationLoad` record to the scratch area and calls the module's `Load` (4.6, "The load record").
pub fn load<C: AsContextMut<Data = Host>>(c: &mut C, rec: &LoadRecord) -> Result<(), String> {
    let h = host(c);
    if h.mods[Module::Presentation as usize].instance.is_none() {
        return Err("the presentation module is not loaded".to_string());
    }
    let st = state(h);
    st.in_frame = false;
    if st.track_count.is_none() {
        st.track_count = Some(match &mut st.music {
            _ if !rec.map.is_empty() => 0,
            Some(m) => m.track_count(),
            None => 16,
        });
    }
    let base = SCRATCH_BASE;
    let end = base + 308 + 8 * rec.page_bits.len() as u32;
    if end > SCRATCH_BASE + SCRATCH_SIZE {
        return Err("Load: the record does not fit the scratch area".to_string());
    }
    h.mem.fill(base, 308, 0);
    wr32(h, base, rec.view_seed);
    wr32(h, base + 4, rec.width);
    wr32(h, base + 8, rec.height);
    wr32(h, base + 12, rec.crt_seed);
    wr32(h, base + 16, rec.from_save);
    wr32(h, base + 20, rec.camera_x);
    wr32(h, base + 24, rec.camera_z);
    let n = rec.map.len().min(255);
    h.mem.write(base + 28, &rec.map[..n]);
    wr32(h, base + 284, rec.interface_type);
    wr32(h, base + 288, rec.page_bits.len() as i32);
    if rec.page_bits.is_empty() {
        wr32(h, base + 292, 0);
    } else {
        let pb = base + 308;
        wr32(h, base + 292, pb as i32);
        for (i, (u, b)) in rec.page_bits.iter().enumerate() {
            wr32(h, pb + 8 * i as u32, *u);
            wr32(h, pb + 8 * i as u32 + 4, *b);
        }
    }
    wr32(h, base + 296, rec.difficulty);
    wr32(h, base + 300, rec.side);
    wr32(h, base + 304, rec.debug_keys);
    let saved_top = h.scratch_top;
    h.scratch_top = end;
    set_fuel(c);
    let mut r = [Val::I32(0)];
    let res = invoke_raw(c, Module::Presentation, "Load", &[Val::I32(base as i32)], &mut r);
    host(c).scratch_top = saved_top;
    if let Err(e) = res {
        return Err(failure(c, e));
    }
    match r[0] {
        Val::I32(0) => Ok(()),
        Val::I32(n) => Err(format!("Load returned {n}")),
        _ => Err("Load returned a value that is not an integer".to_string()),
    }
}

fn align8(n: u32) -> u32 {
    (n + 7) & !7
}

/// Writes one frame's input to the scratch area, calls `Frame` and closes the frame's records (4.6).
pub fn frame<C: AsContextMut<Data = Host>>(c: &mut C, input: &FrameInput) -> Result<FrameOutcome, String> {
    let h = host(c);
    if h.mods[Module::Presentation as usize].instance.is_none() {
        return Err("the presentation module is not loaded".to_string());
    }
    // the layout: the record, then the arrays
    let p = &input.parts;
    // the music's ends come last among the frame's inputs
    let mut inputs = input.inputs.clone();
    #[cfg(feature = "mods")]
    let offered = h.client.is_some() && input.view;
    #[cfg(not(feature = "mods"))]
    let offered = false;
    if !offered {
        // the wheel and the middle button are the client scripts' alone (specs/client-lua.md, section 2)
        inputs.retain(|e| !super::client_kind::is(e.kind));
    }
    let st = state(h);
    if st.fade_end.is_some_and(|f| f <= input.frame as i32) {
        st.fade_end = None;
        inputs.push(FInput { kind: 12, a: 0, b: 0 });
    }
    if let Some(m) = &mut st.music {
        inputs.extend(m.take_ends().into_iter().map(|a| FInput { kind: 12, a, b: 0 }));
    }
    let (n_in, n_ev, n_ra, n_po) = (inputs.len() as u32, p.events.len() as u32, p.radar.len() as u32, p.poses.len() as u32);
    let rbytes: u32 = p.radar.iter().map(|r| align8(r.bytes.len() as u32)).sum();
    // the record and the arrays are in the scratch area, or in an area of their own when they are too long for it: a snapshot of
    // the radar's cells has a byte for each, and on the largest maps that is more than the scratch area
    let bytes = align8(56) as u64 + align8(12 * n_in) as u64 + 32 * n_ev as u64 + 16 * n_ra as u64 + rbytes as u64 + 16 * n_po as u64;
    let (base, room) = if bytes > SCRATCH_SIZE as u64 { (tables::frame_area(h.far_base), tables::FRAME_BYTES) } else { (SCRATCH_BASE, SCRATCH_SIZE) };
    if bytes > room as u64 {
        return Err(format!("frame {}: the input arrays take {} bytes and their area holds {}", input.frame, bytes, room));
    }
    let in_at = align8(base + 56);
    let ev_at = align8(in_at + 12 * n_in);
    let ra_at = align8(ev_at + 32 * n_ev);
    let rb_at = align8(ra_at + 16 * n_ra);
    let po_at = align8(rb_at + rbytes);
    let end = po_at + 16 * n_po;
    h.mem.fill(base, 56, 0);
    wr32(h, base, input.frame as i32);
    wr32(h, base + 4, input.tick as i32);
    wr32(h, base + 8, input.steps as i32);
    wr32(h, base + 12, n_in as i32);
    wr32(h, base + 16, if n_in > 0 { in_at as i32 } else { 0 });
    wr32(h, base + 20, n_ev as i32);
    wr32(h, base + 24, if n_ev > 0 { ev_at as i32 } else { 0 });
    wr32(h, base + 28, if input.view { VIEW_BASE as i32 } else { 0 });
    wr32(h, base + 32, input.match_event);
    wr32(h, base + 36, n_ra as i32);
    wr32(h, base + 40, if n_ra > 0 { ra_at as i32 } else { 0 });
    wr32(h, base + 44, n_po as i32);
    wr32(h, base + 48, if n_po > 0 { po_at as i32 } else { 0 });
    wr32(h, base + 52, input.frame_time);
    for (i, e) in inputs.iter().enumerate() {
        let a = in_at + 12 * i as u32;
        wr32(h, a, e.kind);
        wr32(h, a + 4, e.a);
        wr32(h, a + 8, e.b);
    }
    for (i, e) in p.events.iter().enumerate() {
        let a = ev_at + 32 * i as u32;
        wr32(h, a, e.tick);
        h.mem.write(a + 4, &e.msg);
    }
    let mut at = rb_at;
    for (i, r) in p.radar.iter().enumerate() {
        let a = ra_at + 16 * i as u32;
        wr32(h, a, r.tick);
        wr32(h, a + 4, r.kind);
        wr32(h, a + 8, r.bytes.len() as i32);
        wr32(h, a + 12, if r.bytes.is_empty() { 0 } else { at as i32 });
        h.mem.write(at, &r.bytes);
        at += align8(r.bytes.len() as u32);
    }
    for (i, e) in p.poses.iter().enumerate() {
        let a = po_at + 16 * i as u32;
        wr32(h, a, e.tick);
        wr32(h, a + 4, e.unit);
        h.mem.w16(a + 8, e.bank as u16);
        h.mem.w16(a + 10, e.heading as u16);
        h.mem.w16(a + 12, e.pitch as u16);
        h.mem.w16(a + 14, e.dropped as u16);
    }
    // the state of the frame
    let st = state(h);
    st.cur_frame = input.frame as i32;
    st.cur_tick = input.tick as i32;
    st.cur_steps = input.steps as i32;
    st.cur_match_event = input.match_event;
    st.cur_view = input.view;
    st.requests.clear();
    st.closed = None;
    st.in_frame = true;
    st.last_model = false;
    st.sound_lines_at_start = st.sound.len();
    if input.match_event == 1 {
        st.match_loaded = true;
    }
    // the delivered input comes first in ui.txt (a host event, kinds 9 and 10, makes no record)
    for (i, e) in input.inputs.iter().enumerate() {
        let t = match input.input_ticks.get(i) {
            Some(&t) if t > 0 => t as u32,
            _ => input.tick,
        };
        let line = match e.kind {
            1 => format!("{t} input key down {}", e.a),
            2 => format!("{t} input key up {}", e.a),
            3 => format!("{t} input char {}", e.a),
            4 => format!("{t} input mouse move {} {}", e.a, e.b),
            5 => format!("{t} input mouse left down {} {}", e.a, e.b),
            6 => format!("{t} input mouse left up {} {}", e.a, e.b),
            7 => format!("{t} input mouse right down {} {}", e.a, e.b),
            8 => format!("{t} input mouse right up {} {}", e.a, e.b),
            _ => continue,
        };
        st.ui.push(line);
    }
    let saved_top = h.scratch_top;
    if base == SCRATCH_BASE {
        h.scratch_top = end;
    }
    set_fuel(c);
    let mut r = [Val::I32(0)];
    let res = invoke_raw(c, Module::Presentation, "Frame", &[Val::I32(base as i32)], &mut r);
    let h = host(c);
    h.scratch_top = saved_top;
    if let Err(e) = res {
        return Err(failure(c, e));
    }
    let ret = match r[0] {
        Val::I32(n) => n,
        _ => 0,
    };
    let st = state(h);
    st.in_frame = false;
    if input.match_event == 2 {
        st.match_loaded = false;
    }
    let closed = match st.closed.take() {
        Some(cl) => cl,
        None => return Err(format!("frame {}: the module made no FrameBegin and FrameEnd", input.frame)),
    };
    st.display.push(closed.digest);
    let sc = (st.sound.len() - st.sound_lines_at_start) as u32;
    let mut sh = Vec::new();
    for l in &st.sound[st.sound_lines_at_start..] {
        sh.extend_from_slice(l.as_bytes());
        sh.push(b'\n');
    }
    let s = &closed.scopes;
    st.scopes.push(format!(
        "{} {} {} {:016x} {:016x} {} {:016x} {:016x} {} {:016x} {:016x} {} {:016x}",
        input.frame, input.tick, s[0].0, s[0].1, s[0].2, s[1].0, s[1].1, s[1].2, s[2].0, s[2].1, s[2].2, sc, fnv1a(&sh)
    ));
    // after the counts above, which are of the presentation's own requests
    #[cfg(feature = "mods")]
    let st = {
        let lines = super::client::sound_lines(h);
        let st = state(h);
        st.sound.extend(lines);
        st
    };
    Ok(FrameOutcome { ret, requests: std::mem::take(&mut st.requests), drawn_units: std::mem::take(&mut st.drawn_units) })
}
