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
use super::{cmds, iface_cmds, load, removal, tick};
use std::cell::Cell;
use wasmi::AsContextMut;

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
        _ => return None,
    })
}

struct Sess<'a> {
    sc: &'a Scenario,
    st: &'a Setup,
    view: ViewCtl,
    frame: u32,
    paused: bool,
    pending_inputs: Vec<FInput>,
    /// frames drawn since the tick counter last changed
    since_tick: u32,
    last_tick_seen: u32,
    match_over: bool,
    ended_frames: u32,
    leave: bool,
    first_view: bool,
    /// events raised outside a tick not yet drained
    host_events: Vec<FInput>,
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

fn err<C: AsContextMut<Data = Host>>(c: &mut C, e: wasmi::Error) -> String {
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
        let mut inputs = std::mem::take(&mut self.pending_inputs);
        inputs.append(&mut self.host_events);
        let out = present::frame(c, &FrameInput { frame: self.frame, tick, steps, view: with_view, match_event, frame_time: 0, inputs, parts })?;
        if with_view {
            self.view.after_draw(c);
        }
        // the input lines of this frame, queued after it
        let (t, f) = (tick, self.since_tick);
        for l in self.sc.inputs.iter().filter(|l| l.frame == Some(f) && l.tick == t) {
            if let Some(ev) = parse_input(&l.text) {
                self.pending_inputs.push(ev);
            }
        }
        Ok(out)
    }

    fn apply_requests<C: AsContextMut<Data = Host>>(&mut self, c: &mut C, out: &present::FrameOutcome) -> Result<(), String> {
        for r in &out.requests {
            match r {
                Request::Pause(p) => self.paused = *p,
                Request::Speed(s) | Request::RestoreSpeed(s) => {
                    let h = host(c);
                    h.gw16(L::Game::gameSpeed, *s as u16);
                    h.gw16(L::Game::effectiveGameSpeed, *s as u16);
                }
                Request::Console(line) => {
                    let t = line.strip_prefix(b"+").unwrap_or(line);
                    let before = host(c).g16(L::Game::uiOptionFlags);
                    cmds::console_line(c, t)?;
                    let after = host(c).g16(L::Game::uiOptionFlags);
                    if (before ^ after) & 2 != 0 {
                        self.host_events.push(FInput { kind: 10, a: (after & 2 != 0) as i32, b: 0 });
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

/// Plays the match: frames 1 to 3, the passes, the end. Returns the last message.
pub fn play<C: AsContextMut<Data = Host>>(c: &mut C, sc: &Scenario, st: &Setup, digest: &mut Digest, trace: &mut String) -> Result<String, String> {
    let mut s = Sess {
        sc,
        st,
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
    };
    let _ = s.st;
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
    let mut last_msg = String::new();
    let mut n = 0u32;
    let mut end: Option<bool> = None; // Some(match over)
    loop {
        // events raised outside a tick since the last drain are drained once
        tick::drain(c, digest, "outside");
        s.push_outside(c, Outside::Deferred);
        let steps = if s.paused { 0 } else { sc.steps_per_frame };
        for _ in 0..steps {
            n += 1;
            {
                let h = host(c);
                h.set_game_tick(n);
                h.in_tick = false;
            }
            tick::before_step(c, sc, st.game_type, n);
            run_scripted(c, sc, n, &mut s)?;
            tick::logic(c, digest).map_err(|e| err(c, e))?;
            tick::drain(c, digest, "sharing");
            let rows = super::run::rows_for(c)?;
            trace.push_str(&format!("{} tick {:016x}\n", n, rows.tick));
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
            Some(over) if !(over && sc.after_end.is_some()) => break,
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
        let out = s.draw(c, n, steps, true, me)?;
        s.apply_requests(c, &out)?;
        host(c).present.get_or_insert_with(Default::default).set_end(n);
        if out.ret != 0 {
            return Ok(String::new());
        }
        if host(c).g16(L::Game::endGameFlags) & 4 != 0 && sc.after_end.is_none() {
            // the module's leave command: the match ends by the ordinary end test
            n_check_leave(&mut last_msg, n);
            break;
        }
        let maxl = sc.inputs.iter().filter(|l| l.tick == n).filter_map(|l| l.frame).max().unwrap_or(0);
        if s.since_tick > maxl + 300 {
            return Err(format!("testmode: no tick ran for 300 frames after tick {n}"));
        }
    }
    Ok(last_msg)
}

fn n_check_leave(msg: &mut String, n: u32) {
    *msg = format!("testmode: game over at tick {n}");
}

fn run_scripted<C: AsContextMut<Data = Host>>(c: &mut C, sc: &Scenario, n: u32, s: &mut Sess) -> Result<(), String> {
    for l in sc.spawns.iter().filter(|l| l.tick == n) {
        cmds::spawn(c, &l.text).map_err(|e| format!("scenario line {}: {e}", l.line))?;
    }
    for l in sc.orders.iter().filter(|l| l.tick == n) {
        cmds::order(c, &l.text).map_err(|e| format!("scenario line {}: {e}", l.line))?;
    }
    for l in sc.consoles.iter().filter(|l| l.tick == n) {
        let t = l.text.strip_prefix('+').unwrap_or(&l.text);
        let before = host(c).g16(L::Game::uiOptionFlags);
        cmds::console_line(c, t.as_bytes()).map_err(|e| format!("scenario line {}: {e}", l.line))?;
        let after = host(c).g16(L::Game::uiOptionFlags);
        if (before ^ after) & 2 != 0 {
            s.host_events.push(FInput { kind: 10, a: (after & 2 != 0) as i32, b: 0 });
        }
    }
    for l in sc.inputs.iter().filter(|l| l.tick == n && l.frame.is_none()) {
        if let Some(ev) = parse_input(&l.text) {
            s.pending_inputs.push(ev);
        }
    }
    if let Some(e) = host(c).fatal.clone() {
        return Err(e);
    }
    Ok(())
}

pub fn _unused(_: &Line, _: &mut Setup) {}
