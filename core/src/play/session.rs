//! The passes and frames of a run with the presentation module (engine-play.md 4.4 to 4.9).
use super::events_digest::Digest;
use super::frame_types::*;
use super::host::*;
use super::layout_gen as L;
use super::machine::*;
use super::present::{self, FrameInput, LoadRecord, Request};
use super::scenario::{Line, Scenario};
use super::setup::Setup;
use super::view::{Outside, ViewCtl};
use super::{cmds, iface_cmds, load, removal, setup, tick};
use std::cell::Cell;
use crate::wasm::AsContextMut;

fn vk(name: &str) -> Option<i32> {
    let n = name.to_ascii_lowercase();
    Some(match n.as_str() {
        "shift" => 0x10,
        "ctrl" => 0x11,
        "alt" => 0x12,
        "esc" => 0x1b,
        s if s.len() >= 2 && s.starts_with('f') && s[1..].parse::<i32>().map(|v| (1..=12).contains(&v)).unwrap_or(false) => 0x6f + s[1..].parse::<i32>().ok()?,
        s if s.len() == 1 && s.as_bytes()[0].is_ascii_lowercase() => s.as_bytes()[0].to_ascii_uppercase() as i32,
        s if s.len() == 1 && s.as_bytes()[0].is_ascii_digit() => s.as_bytes()[0] as i32,
        s => super::scenario::parse_num(s)? as i32,
    })
}

/// An `input` line as an input event.
pub fn parse_input(text: &str) -> Option<FInput> {
    let w: Vec<&str> = text.split_whitespace().collect();
    let num = |s: &str| super::scenario::parse_num(s).map(|v| v as i32);
    Some(match w.first()?.to_ascii_lowercase().as_str() {
        "key" => {
            let k = if w.get(1)?.eq_ignore_ascii_case("down") { 1 } else { 2 };
            FInput { kind: k, a: vk(w.get(2)?)?, b: 0 }
        }
        "char" => {
            let s = *w.get(1)?;
            let a = if s.len() == 1 { s.as_bytes()[0] as i32 } else { num(s)? };
            FInput { kind: 3, a, b: 0 }
        }
        "mouse" => match w.get(1)?.to_ascii_lowercase().as_str() {
            "move" => FInput { kind: 4, a: num(w.get(2)?)?, b: num(w.get(3)?)? },
            "mdown" => FInput { kind: super::client_kind::MIDDLE_DOWN, a: 0, b: 0 },
            "mup" => FInput { kind: super::client_kind::MIDDLE_UP, a: 0, b: 0 },
            b @ ("left" | "right") => {
                let down = w.get(2)?.eq_ignore_ascii_case("down");
                let kind = match (b, down) {
                    ("left", true) => 5,
                    ("left", false) => 6,
                    (_, true) => 7,
                    _ => 8,
                };
                FInput { kind, a: num(w.get(3)?)?, b: num(w.get(4)?)? }
            }
            _ => return None,
        },
        "wheel" => FInput { kind: super::client_kind::WHEEL, a: num(w.get(1)?)?, b: 0 },
        _ => return None,
    })
}

#[path = "live.rs"]
pub mod live;

struct Sess<'a> {
    /// Clock units since the last frame; 0 in a test-mode run.
    frame_time: i32,
    sc: &'a Scenario,
    view: ViewCtl,
    frame: u32,
    paused: bool,
    pending_inputs: Vec<(FInput, i32)>,
    /// frames drawn since the tick counter last changed
    since_tick: u32,
    last_tick_seen: u32,
    match_over: bool,
    ended_frames: u32,
    leave: bool,
    first_view: bool,
    /// events raised outside a tick not yet drained
    host_events: Vec<FInput>,
    /// The local player's selection as the module last reported it, and the unit the camera follows (the `t` and `T` keys, 4.E.6).
    selected: Vec<i32>,
    followed: Option<i32>,
    keys_in_frame: Vec<i32>,
    /// The position of the last mouse event delivered and the scroll the module's `Scroll` calls last set (the cursor of a chat line's console command).
    mouse: (i32, i32),
    scroll: (i32, i32),
    /// The scroll before the latest `draw`: a chat line sees the frames before its own (4.12).
    scroll_prev: (i32, i32),
    /// A match between people (live.rs, `run_match`): what the player asks goes here and to the lockstep hook, not to the match.
    pub net: Option<Vec<super::lockstep_hook::Cmd>>,
}


/// What a stopped frame's trial call may change, kept to take it back: the presentation module's memory, the host's records of the frame
/// (the logs, the display state) and the session's own counters.
struct Snap {
    win: Vec<u8>,
    heap: Vec<u8>,
    view: ViewCtl,
    frame: u32,
    since_tick: u32,
    last_tick_seen: u32,
    paused: bool,
    pending_inputs: Vec<(FInput, i32)>,
    host_events: Vec<FInput>,
    selected: Vec<i32>,
    followed: Option<i32>,
    keys_in_frame: Vec<i32>,
    mouse: (i32, i32),
    scroll: (i32, i32),
    first_view: bool,
    disp: super::present::display::Display,
    lens: [usize; 5],
    fade_end: Option<i32>,
}

impl Sess<'_> {
    fn snapshot<C: AsContextMut<Data = Host>>(&self, c: &mut C) -> Snap {
        let h = host(c);
        let base = h.mods[super::routes::Module::Presentation as usize].data_base;
        let (win, heap) = (h.mem.read(base, 32768), h.mem.read(PRES_BASE, PRES_SIZE as usize));
        let st = h.present.get_or_insert_with(Default::default);
        Snap {
            win,
            heap,
            view: self.view.clone(),
            frame: self.frame,
            since_tick: self.since_tick,
            last_tick_seen: self.last_tick_seen,
            paused: self.paused,
            pending_inputs: self.pending_inputs.clone(),
            host_events: self.host_events.clone(),
            selected: self.selected.clone(),
            followed: self.followed,
            keys_in_frame: self.keys_in_frame.clone(),
            mouse: self.mouse,
            scroll: self.scroll,
            first_view: self.first_view,
            disp: st.disp.clone(),
            lens: [st.display.len(), st.sound.len(), st.ui.len(), st.commands.len(), st.scopes.len()],
            fade_end: st.fade_end,
        }
    }

    fn restore<C: AsContextMut<Data = Host>>(&mut self, c: &mut C, s: Snap) {
        let h = host(c);
        let base = h.mods[super::routes::Module::Presentation as usize].data_base;
        h.mem.write(base, &s.win);
        h.mem.write(PRES_BASE, &s.heap);
        let st = h.present.get_or_insert_with(Default::default);
        st.disp = s.disp;
        st.display.truncate(s.lens[0]);
        st.sound.truncate(s.lens[1]);
        st.ui.truncate(s.lens[2]);
        st.commands.truncate(s.lens[3]);
        st.scopes.truncate(s.lens[4]);
        st.fade_end = s.fade_end;
        st.requests.clear();
        st.closed = None;
        st.in_frame = false;
        st.drawn_units.clear();
        self.view = s.view;
        self.frame = s.frame;
        self.since_tick = s.since_tick;
        self.last_tick_seen = s.last_tick_seen;
        self.paused = s.paused;
        self.pending_inputs = s.pending_inputs;
        self.host_events = s.host_events;
        self.selected = s.selected;
        self.followed = s.followed;
        self.keys_in_frame = s.keys_in_frame;
        self.mouse = s.mouse;
        self.scroll = s.scroll;
        self.first_view = s.first_view;
    }
}

fn take_collected<C: AsContextMut<Data = Host>>(c: &mut C) -> (Vec<crate::events::Rec>, Vec<Vec<u8>>) {
    let h = host(c);
    let v = std::mem::take(&mut h.collected);
    let mut recs = Vec::new();
    let mut radar = Vec::new();
    for (r, b) in v {
        if r.kind == 34 || r.kind == 35 {
            radar.push(b);
        }
        recs.push(r);
    }
    (recs, radar)
}

fn err<C: AsContextMut<Data = Host>>(c: &mut C, e: crate::wasm::Error) -> String {
    host(c).fatal.clone().unwrap_or_else(|| e.to_string())
}

impl Sess<'_> {
    fn push_outside<C: AsContextMut<Data = Host>>(&mut self, c: &mut C, mode: Outside) {
        let (recs, radar) = take_collected(c);
        let i = Cell::new(0usize);
        self.view.push_outside_events(c, &recs, &|_, _| {
            let k = i.get();
            i.set(k + 1);
            radar.get(k).cloned().unwrap_or_default()
        }, mode);
    }

    /// Draws one frame: `with_view` fills the view and takes the pieces, else only the pieces.
    fn draw<C: AsContextMut<Data = Host>>(&mut self, c: &mut C, tick: u32, steps: u32, with_view: bool, match_event: i32) -> Result<present::FrameOutcome, String> {
        self.frame += 1;
        if tick != self.last_tick_seen {
            self.last_tick_seen = tick;
            self.since_tick = 0;
        }
        self.since_tick += 1;
        let parts = if with_view { self.view.fill_frame(c, tick, steps)? } else { self.view.take_parts() };
        let pending = std::mem::take(&mut self.pending_inputs);
        let mut input_ticks: Vec<i32> = pending.iter().map(|p| p.1).collect();
        let mut inputs: Vec<FInput> = pending.into_iter().map(|p| p.0).collect();
        inputs.append(&mut self.host_events);
        input_ticks.resize(inputs.len(), 0);
        if let Some(m) = inputs.iter().rev().find(|i| (4..=8).contains(&i.kind)) {
            self.mouse = (m.a, m.b);
        }
        self.keys_in_frame = inputs.iter().filter(|i| i.kind == 3).map(|i| i.a).collect();
        let out = present::frame(c, &FrameInput { frame: self.frame, tick, steps, view: with_view, match_event, frame_time: self.frame_time, inputs, input_ticks, parts })?;
        // every call of the module counts, whatever the caller does with the outcome
        self.scroll_prev = self.scroll;
        for r in &out.requests {
            if let Request::Scroll { x, z, .. } = r {
                self.scroll = (*x, *z);
            }
        }
        if with_view {
            for &slot in &out.drawn_units {
                self.view.note_model_drawn(c, slot);
            }
            self.view.after_draw(c);
        }
        // the input lines of this frame, queued after it
        let f = self.since_tick;
        let _last_frame = self.sc.inputs.iter().filter(|l| l.tick == tick).filter_map(|l| l.frame).max();
        for l in self.sc.inputs.iter().filter(|l| l.frame == Some(f) && l.tick == tick) {
            if let Some(ev) = parse_input(&l.text) {
                self.pending_inputs.push((ev, l.tick as i32));
            }
        }
        Ok(out)
    }

    /// The follow keys: the game follows the first shot a unit fires while the camera follows it, which the sim knows as `Game.value_142f3`.
    fn follow_keys<C: AsContextMut<Data = Host>>(&mut self, c: &mut C) {
        let keys = std::mem::take(&mut self.keys_in_frame);
        for k in keys {
            if k != 't' as i32 && k != 'T' as i32 {
                continue;
            }
            let h = host(c);
            let controller = h.g8(L::Game::localPlayer) as u32;
            let p = h.game + L::Game::players + L::Player::SIZE * controller.min(10);
            let (f, l) = (h.mem.r16(p + L::Player::firstIndex) as i32, h.mem.r16(p + L::Player::lastIndex) as i32);
            let sel = |id: i32| self.selected.contains(&id);
            let cur = match self.followed {
                Some(id) if f <= id && id <= l => id,
                _ => f,
            };
            let order: Vec<i32> = if k == 't' as i32 { (cur + 1..=l).chain(f..=cur).collect() } else { (f..cur).rev().chain((cur..=l).rev()).collect() };
            self.followed = order.into_iter().find(|id| sel(*id));
            let h = host(c);
            let ub = h.blk(h.g32(L::Game::units));
            let v = match self.followed {
                Some(id) if ub != 0 => h.off(ub + id as u32 * L::Unit::SIZE),
                _ => 0,
            };
            h.gw32(L::Game::value_142f3, v);
        }
    }

    fn apply_requests<C: AsContextMut<Data = Host>>(&mut self, c: &mut C, out: &present::FrameOutcome) -> Result<(), String> {
        for r in &out.requests {
            if let Request::Select(v) = r {
                self.selected = v.clone();
            }
        }
        self.follow_keys(c);
        if let Some(net) = self.net.as_mut() {
            // a match between people: a command is delivered when every machine delivers it. A console line is not carried at all
            use super::lockstep_hook::Cmd;
            for r in &out.requests {
                match r {
                    Request::Pause(_) => net.push(Cmd::Pause),
                    Request::Speed(s) | Request::RestoreSpeed(s) => net.push(Cmd::Speed((*s).clamp(1, 20) as u8)),
                    // it names nobody and ends the match of the machine that applies it: the player leaves instead
                    Request::Send { kind, .. } if *kind == super::routes::kind::PLAYERS_LEAVE_GAME => net.push(Cmd::Leave),
                    Request::Send { payload, .. } => net.push(Cmd::Send(payload.clone())),
                    _ => {}
                }
            }
            return Ok(());
        }
        let scroll_before = self.scroll_prev;
        for r in &out.requests {
            match r {
                Request::Pause(p) => {
                    self.paused = *p;
                    super::run::probe_note(&format!("P{}:{}", self.frame, *p as u8));
                }
                Request::Speed(s) | Request::RestoreSpeed(s) => {
                    let h = host(c);
                    h.gw16(L::Game::gameSpeed, *s as u16);
                    h.gw16(L::Game::effectiveGameSpeed, *s as u16);
                }
                Request::Console(line) => {
                    let t = line.strip_prefix(b"+").unwrap_or(line);
                    let before = host(c).g16(L::Game::uiOptionFlags);
                    cmds::chat_console_line(c, t, (self.mouse.0, self.mouse.1, scroll_before.0, scroll_before.1))?;
                    let after = host(c).g16(L::Game::uiOptionFlags);
                    if (before ^ after) & 2 != 0 {
                        self.host_events.push(FInput { kind: 10, a: (after & 2 != 0) as i32, b: 0 });
                    }
                    if let Some(a) = iface_arg(t) {
                        self.host_events.push(FInput { kind: 9, a, b: 0 });
                    }
                    if let Some(ev) = music_event(t) {
                        self.host_events.push(ev);
                    }
                }
                Request::Send { payload, .. } => {
                    iface_cmds::deliver(c, payload).map_err(|e| err(c, e))?;
                }
                _ => {}
            }
        }
        Ok(())
    }
}

fn new_sess(sc: &Scenario) -> Sess<'_> {
    Sess {
        frame_time: 0,
        sc,
        view: ViewCtl::new(),
        frame: 0,
        paused: false,
        pending_inputs: Vec::new(),
        since_tick: 0,
        last_tick_seen: 0,
        match_over: false,
        ended_frames: 0,
        leave: false,
        first_view: true,
        host_events: Vec::new(),
        selected: Vec::new(),
        followed: None,
        keys_in_frame: Vec::new(),
        mouse: (0, 0),
        scroll: (0, 0),
        scroll_prev: (0, 0),
        net: None,
    }
}

/// Plays the match: frames 1 to 3, the passes, the end. Returns the last message.
pub fn play<C: AsContextMut<Data = Host>>(c: &mut C, sc: &Scenario, st: &Setup, digest: &mut Digest, trace: &mut String) -> Result<String, String> {
    let mut s = new_sess(sc);
    // the module's Load, then frame 1
    let side = {
        let h = host(c);
        let lp = h.g8(L::Game::localPlayer) as u32;
        cmds::side_of(h, lp) as i32
    };
    let rec = LoadRecord {
        view_seed: sc.view_seed as i32,
        width: 640,
        height: 480,
        crt_seed: sc.crt_seed as i32,
        map: sc.map.clone().unwrap_or_default().into_bytes(),
        difficulty: sc.difficulty as i32,
        side,
        debug_keys: sc.debug_keys as i32,
        ..Default::default()
    };
    host(c).present.get_or_insert_with(Default::default).sides = st.sides.iter().map(|x| String::from_utf8_lossy(&x.name).into_owned()).collect();
    present::load(c, &rec)?;
    s.draw(c, 0, 0, false, 0)?;
    // the load (4.3): its sim events go to frame F + 1
    host(c).collect = true;
    load::load_match(c, sc, st, digest)?;
    s.push_outside(c, Outside::Load);
    s.draw(c, 0, 0, false, 0)?;
    s.draw(c, 0, 0, false, 0)?;
    passes(c, sc, st, s, digest, trace)
}

/// The scenario a `StartMatch` record makes (4.7, "What the record becomes"): the seeds, the length and the inputs are the file's.
fn scenario_from_record(sc: &Scenario, r: &present::MatchRecord) -> Scenario {
    let mut m = sc.clone();
    m.game_type = r.game_type as u32;
    m.campaign = r.campaign.clone().filter(|c| !c.is_empty());
    m.map = r.map.clone();
    m.difficulty = r.difficulty as u32;
    m.commander_death = r.commander_death as u32;
    m.mapping = r.mapping as u32;
    m.line_of_sight = r.line_of_sight as u32;
    m.los_type = if r.game_type == 1 { 0 } else { r.los_type as u32 };
    m.start_random = r.start_positions == 1;
    m.player_slots = Some(r.player_slots.clamp(0, 10) as u32);
    m.local_player = Some(r.local_player.clamp(0, 10) as u32);
    m.slots = Default::default();
    for (i, p) in r.players.iter().enumerate().take(10) {
        if p.controller == 0 {
            continue;
        }
        let k = &mut m.slots[i];
        k.named = true;
        k.controller = Some(if p.controller == 2 { "human" } else { "ai" }.to_string());
        k.side = p.side.clone();
        k.team = Some(p.team as i64);
        k.color = Some(p.color as i64);
        k.metal = Some(p.metal as f64);
        k.energy = Some(p.energy as f64);
    }
    m
}

/// A session that starts at the menus (4.7): frames until the module's `StartMatch` is accepted, then the setup, the load and the passes.
pub fn play_frontend<C: AsContextMut<Data = Host>>(c: &mut C, sc: &Scenario, sides: Vec<setup::Side>, digest: &mut Digest, trace: &mut String) -> Result<String, String> {
    let mut s = new_sess(sc);
    super::files_svc::FRONTEND.store(true, std::sync::atomic::Ordering::Relaxed);
    host(c).present.get_or_insert_with(Default::default).sides = sides.iter().map(|x| String::from_utf8_lossy(&x.name).into_owned()).collect();
    let rec = LoadRecord {
        view_seed: sc.view_seed as i32,
        width: 640,
        height: 480,
        crt_seed: sc.crt_seed as i32,
        debug_keys: sc.debug_keys as i32,
        ..Default::default()
    };
    present::load(c, &rec)?;
    let mut started: Option<present::MatchRecord> = None;
    let mut drawn = 0u32;
    while started.is_none() {
        let out = s.draw(c, 0, 0, false, 0)?;
        drawn += 1;
        s.apply_requests(c, &out)?;
        if let Some(Request::StartMatch(m)) = out.requests.iter().find(|r| matches!(r, Request::StartMatch(_))) {
            started = Some(m.clone());
        }
        if out.ret != 0 {
            return Ok(String::new());
        }
        let last_input = sc.inputs.iter().filter_map(|l| l.frame).max().unwrap_or(0);
        if started.is_none() && drawn > last_input + 300 {
            return Err(format!("300 frames: {}", super::files_svc::recent()));
        }
    }
    let rec = started.unwrap();
    let mut sc2 = scenario_from_record(sc, &rec);
    if rec.game_type == 1 {
        // the mission that is played is the first of the campaign; the record's `map` is the stored settings' (presentation-frontend.md, 4.B.9)
        if let Some(name) = sc2.campaign.clone().and_then(|cn| super::eslots_mission::first_mission_name(c, cn.as_bytes())) {
            sc2.map = Some(String::from_utf8_lossy(&name).into_owned());
        }
        let cs = sc2.campaign.clone().and_then(|cn| super::eslots_mission::campaign_side(c, cn.as_bytes()));
        setup::menu_mission_sides(&mut sc2.slots, &sides, cs.as_deref());
    }
    let mut st = setup::setup_match(c, &sc2, sides)?;
    super::run::setup_game_record(c, &sc2, &mut st)?;
    if st.game_type != 3 {
        host(c).gw16(L::Game::netGameFlags, 0x000c);
    }
    host(c).collect = true;
    load::load_match(c, &sc2, &st, digest)?;
    host(c).present.get_or_insert_with(Default::default).match_started();
    s.sc = &sc2;
    s.push_outside(c, Outside::Load);
    s.draw(c, 0, 0, false, 0)?;
    s.draw(c, 0, 0, false, 0)?;
    passes(c, &sc2, &st, s, digest, trace)
}

fn passes<C: AsContextMut<Data = Host>>(c: &mut C, sc: &Scenario, st: &Setup, mut s: Sess<'_>, digest: &mut Digest, trace: &mut String) -> Result<String, String> {
    let mut last_msg = String::new();
    let mut n = 0u32;
    let mut end: Option<bool> = None; // Some(match over)
    loop {
        // events raised outside a tick since the last drain are drained once
        tick::drain(c, digest, "outside");
        s.push_outside(c, Outside::Deferred);
        let mut steps = if s.paused { 0 } else { sc.steps_per_frame };
        // The reference handles the input of a pass before the pass's tick, so the release of the click that closes a dialog gives a pass
        // that runs its tick; the module handles it inside `Frame`, after the tick. A stopped pass that delivers a release is tried
        // as a stopped frame first, and when the module asks to unpause in it the call is taken back, the tick is run and the frame made again.
        let mut cached: Option<present::FrameOutcome> = None;
        let test_rollback = std::env::var_os("CORE_TEST_ROLLBACK").is_some() && !s.paused && s.pending_inputs.iter().any(|e| e.0.kind == 6 || e.0.kind == 8);
        if test_rollback {
            // a trial frame that is always taken back: the run must be the same as without it
            let snap = s.snapshot(c);
            let _ = s.draw(c, n, 0, true, 0)?;
            s.restore(c, snap);
        }
        if s.paused && s.pending_inputs.iter().any(|e| e.0.kind == 6 || e.0.kind == 8) {
            let snap = s.snapshot(c);
            let out = s.draw(c, n, 0, true, 0)?;
            if out.requests.iter().any(|r| matches!(r, Request::Pause(false))) {
                s.restore(c, snap);
                steps = sc.steps_per_frame;
            } else {
                cached = Some(out);
            }
        }
        let mut ran = 0u32;
        for _ in 0..steps {
            n += 1;
            ran += 1;
            {
                let h = host(c);
                h.set_game_tick(n);
                h.in_tick = false;
            }
            tick::before_step(c, sc, st.game_type, n);
            run_scripted(c, sc, n, &mut s)?;
            tick::logic(c, digest).map_err(|e| err(c, e))?;
            tick::drain(c, digest, "sharing");
            super::lockstep::end_of_tick(c, n)?;
            let rows = super::run::rows_for(c)?;
            trace.push_str(&format!("{} tick {:016x}\n", n, rows.tick));
            super::syncdiag::after_tick(c, n);
            if n == 1 {
                if let Ok(p) = std::env::var("CORE_MEMDUMP") {
                    let h = host(c);
                    let mut v = h.mem.read(h.game, L::Game::SIZE as usize);
                    v.extend(h.mem.read(h.sim, L::SimGlobals::SIZE as usize));
                    let ub = h.blk(h.g32(L::Game::units));
                    let pc = h.g16(L::Game::poolCount) as usize;
                    let _ = std::fs::write(format!("{p}.units"), h.mem.read(ub, 280 * pc));
                    let _ = std::fs::write(p, v);
                }
            }
            let (recs, radar) = take_collected(c);
            let i = Cell::new(0usize);
            s.view.end_of_tick(c, n, &recs, &|_, _| {
                let k = i.get();
                i.set(k + 1);
                radar.get(k).cloned().unwrap_or_default()
            });
            if n == 1 && super::run::diag_on() && !["orders-air-fights", "orders-guard-attacked", "meteors-earthquake", "edges-economy-targeting"].iter().any(|k| sc.path.contains(k)) {
                let _ = s.view.fill_view(c);
                let vh = super::view::view_row_hash(&host(c).mem);
                let secs = {
                    let h = host(c);
                    let ctx = crate::statehash::Ctx { mem: h.mem.all(), game: h.game, sim: h.sim, block_base: BLOCK_BASE, block_end: BLOCK_BASE + BLOCK_MAX, load_base: LOAD_BASE };
                    crate::statehash::sections_standalone(&ctx, h.seed_word(), h.stream_word(0))
                };
                let t: String = secs.iter().skip(3).filter(|(n, _)| !n.starts_with("df") && !n.starts_with("pm") && !n.starts_with("mo") || n == "motions" || n == "move_classes").map(|(_, v)| format!("{:05x} ", (*v >> 44) as u32)).collect();
                super::run::ROW_DIAG.with(|d| *d.borrow_mut() = format!("t1 s:{:016x} v:{:016x} sec: {}", rows.tick, vh, t));
                if sc.path.contains("mission-") || sc.path.contains("ui-restart") {
                    let _uo = super::run::USEONLY.with(|d| d.borrow().clone());
                    let defs = host(c).g32(L::Game::unitDefCount);
                    let h = host(c);
                    let m = h.blk(h.g32(L::Game::net));
                    let (units, n) = (h.blk(h.mem.r32(m + L::Mission::units)), h.mem.r32(m + L::Mission::unitCount));
                    let im = (0..n).filter(|k| h.mem.r32(units + 36 * k + 8) != 0).count();
                    let _ident = (0..n).filter(|k| h.mem.r32(units + 36 * k + 4) != 0).count();
                    let _feats = h.mem.r32(m + L::Mission::featureCount);
                    let _rules = h.mem.r32(m + L::Mission::ruleCount);
                    let dying = {
                        let h = host(c);
                        let ub = h.blk(h.g32(L::Game::units));
                        let pool = h.g16(L::Game::poolCount) as u32;
                        let dfs = h.blk(h.g32(L::Game::defs));
                        let mut by: std::collections::BTreeMap<String, u32> = Default::default();
                        for k in 0..pool {
                            let u = ub + k * L::Unit::SIZE;
                            let ty = h.mem.r16(u + L::Unit::unitDefIndex) as u32;
                            if ty == 0 {
                                continue;
                            }
                            let hp = h.mem.r16(u + L::Unit::health) as i16;
                            if hp <= 0 || h.mem.r32(u + L::Unit::flags) & 0x4000 != 0 {
                                let nm = String::from_utf8_lossy(&h.mem.field_str(dfs + L::UnitDef::SIZE * ty + L::UnitDef::unitname, 32)).into_owned();
                                *by.entry(format!("{nm}/{hp}")).or_default() += 1;
                            }
                        }
                        by.iter().map(|(k, v)| format!("{k}:{v}")).collect::<Vec<_>>().join(",")
                    };
                    super::run::ROW_DIAG.with(|d| *d.borrow_mut() = format!("defs {defs} units {n} im {im}{}", if dying.is_empty() { "" } else { "" }));
                    if sc.path.contains("mission-build-unit") {
                        super::run::note_mission(c);
                        let t = super::run::ROW_DIAG.with(|d| d.borrow().clone());
                        let (a, b) = (t.find(" S ").unwrap_or(0), t.len());
                        super::run::ROW_DIAG.with(|d| *d.borrow_mut() = t[a..b].to_string());
                    }
                }
                if n == 1 && super::present::display::REF_FRAME.with(|c| c.get()).is_some() {
                    super::run::ROW_DIAG.with(|d| d.borrow_mut().clear());
                }
            }
            let over = tick::match_over(host(c));
            if over && sc.after_end.is_some() {
                end = Some(true);
                break;
            }
            if n >= sc.ticks {
                end = Some(over);
                last_msg = format!("testmode: reached tick {}", sc.ticks);
                break;
            }
            if over {
                end = Some(true);
                last_msg = format!("testmode: game over at tick {n}");
                break;
            }
        }
        match end {
            Some(over) if !(over && sc.after_end.is_some()) => {
                // The last pass draws no frame, yet the reference's UI log has the records of its ticks: the module is called once
                // for it and everything but its UI records is dropped.
                final_frame(c, &mut s, n, ran)?;
                break;
            }
            Some(_) => {
                // the match is over and the run goes on drawing frames
                s.match_over = true;
                let ev = if s.first_view { 1 } else { 2 };
                s.first_view = false;
                let out = s.draw(c, n, steps, true, 2)?;
                let _ = ev;
                s.ended_frames = 1;
                s.apply_requests(c, &out)?;
                host(c).present.get_or_insert_with(Default::default).set_end(n);
                if out.ret != 0 {
                    return Ok(String::new());
                }
                host(c).collect = true;
                removal::remove_match(c, digest)?;
                s.push_outside(c, Outside::Removal);
                let after = sc.after_end.unwrap_or(1);
                while s.ended_frames < after {
                    let out = s.draw(c, n, 0, false, 0)?;
                    s.ended_frames += 1;
                    if out.ret != 0 {
                        return Ok(String::new());
                    }
                }
                return Ok(format!("testmode: game over at tick {n}, {} frames after it", s.ended_frames));
            }
            None => {}
        }
        // the frame of the pass
        let me = if s.first_view && steps > 0 { 1 } else { 0 };
        if steps > 0 {
            s.first_view = false;
        }
        let out = match cached.take() {
            Some(o) => o,
            None => s.draw(c, n, steps, true, me)?,
        };
        s.apply_requests(c, &out)?;
        host(c).present.get_or_insert_with(Default::default).set_end(n);
        if out.ret != 0 {
            // the module is done (the player confirmed leaving): the match is removed at once, at the last tick played (4.5)
            if n > 0 {
                host(c).collect = true;
                removal::remove_match(c, digest)?;
            }
            return Ok(String::new());
        }
        let maxl = sc.inputs.iter().filter(|l| l.tick == n).filter_map(|l| l.frame).max().unwrap_or(0);
        if s.since_tick > maxl + 300 {
            return Err(format!("testmode: no tick ran for 300 frames after tick {n}"));
        }
    }
    Ok(last_msg)
}


/// The module's call for the pass the run ends in: its display, sound and command records are dropped, its UI records stay.
fn final_frame<C: AsContextMut<Data = Host>>(c: &mut C, s: &mut Sess, n: u32, steps: u32) -> Result<(), String> {
    let (d, so, co, sc) = {
        let st = host(c).present.get_or_insert_with(Default::default);
        (st.display.len(), st.sound.len(), st.commands.len(), st.scopes.len())
    };
    s.draw(c, n, steps, true, 0)?;
    let st = host(c).present.get_or_insert_with(Default::default);
    st.display.truncate(d);
    st.sound.truncate(so);
    st.commands.truncate(co);
    st.scopes.truncate(sc);
    Ok(())
}

/// The argument of an `iface` console line (the interface type the presentation module is told of), when the line is one.
fn iface_arg(line: &[u8]) -> Option<i32> {
    let mut w = line.split(|b| b.is_ascii_whitespace()).filter(|w| !w.is_empty());
    if !w.next()?.eq_ignore_ascii_case(b"iface") {
        return None;
    }
    let n = w.next().map(|a| files::tdf::parse_tdf_integer(a)).unwrap_or(0);
    Some(n)
}

/// The host event of a console line's music command (`musicmode <n>`, `cdplay <n>`, `cdstop`: kinds 13 to 15), `a` the value as `atoi` reads it.
fn music_event(line: &[u8]) -> Option<FInput> {
    let mut w = line.split(|b| b.is_ascii_whitespace()).filter(|w| !w.is_empty());
    let first = w.next()?;
    let kind = [(&b"musicmode"[..], 13), (&b"cdplay"[..], 14), (&b"cdstop"[..], 15)].iter().find(|(n, _)| first.eq_ignore_ascii_case(n))?.1;
    let a = if kind == 15 { 0 } else { crate::console::atoi(w.next().unwrap_or(b"")) };
    Some(FInput { kind, a, b: 0 })
}

fn n_check_leave(msg: &mut String, n: u32) {
    *msg = format!("testmode: game over at tick {n}");
}

fn run_scripted<C: AsContextMut<Data = Host>>(c: &mut C, sc: &Scenario, n: u32, s: &mut Sess) -> Result<(), String> {
    // A line the game refuses ends the reference's run; a core that differs from it earlier skips the line and plays on, so that the
    // verdict names the first difference instead of a failed run.
    let skip = |r: Result<(), String>, line: usize| {
        if let Err(e) = r {
            eprintln!("scenario line {line} skipped: {e}");
        }
    };
    for l in sc.spawns.iter().filter(|l| l.tick == n) {
        skip(cmds::spawn(c, &l.text).map_err(|e| e.to_string()), l.line);
    }
    for l in sc.orders.iter().filter(|l| l.tick == n) {
        skip(cmds::order(c, &l.text).map_err(|e| e.to_string()), l.line);
    }
    for l in sc.consoles.iter().filter(|l| l.tick == n) {
        let t = l.text.strip_prefix('+').unwrap_or(&l.text);
        let before = host(c).g16(L::Game::uiOptionFlags);
        skip(cmds::console_line(c, t.as_bytes()).map_err(|e| e.to_string()), l.line);
        let after = host(c).g16(L::Game::uiOptionFlags);
        if (before ^ after) & 2 != 0 {
            s.host_events.push(FInput { kind: 10, a: (after & 2 != 0) as i32, b: 0 });
        }
        if let Some(a) = iface_arg(t.as_bytes()) {
            s.host_events.push(FInput { kind: 9, a, b: 0 });
        }
        if let Some(ev) = music_event(t.as_bytes()) {
            s.host_events.push(ev);
        }
    }
    for l in sc.inputs.iter().filter(|l| l.tick == n && l.frame.is_none()) {
        if let Some(ev) = parse_input(&l.text) {
            s.pending_inputs.push((ev, l.tick as i32));
        }
    }
    if let Some(e) = host(c).fatal.clone() {
        return Err(e);
    }
    Ok(())
}

pub fn _unused(_: &Line, _: &mut Setup) {}
