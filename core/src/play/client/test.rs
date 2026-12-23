//! The group's calls as the presentation makes them, over a view written by hand.
use super::*;
use crate::mods::machine_test::ONE_AT_A_TIME;
use crate::mods::session::{activate, Session};
use crate::play::machine::Machine;
use crate::play::present::Request;
use crate::play::view::layout::{ViewPlayer, ViewUnit};

const STATE: u32 = super::super::host::SCRATCH_BASE as u32;
const EVENTS: u32 = STATE + 4096;
const BUFFER: u32 = STATE + 8192;
const BUFFER_SIZE: i32 = 24576;

struct Game {
    m: Machine,
}

impl Game {
    /// A match of the scripts, a mod each, on a map of 64 by 64 cells with the player's units 1 to 3 in sight.
    fn new(scripts: &[&str]) -> Game {
        let running = scripts.iter().enumerate().map(|(i, s)| Running { name: format!("M{i}"), scripts: vec![("main.lua".into(), Arc::new(s.as_bytes().to_vec()))], settings: vec![1, 7] }).collect();
        activate(Some(Session { running, ..Default::default() }));
        let m = Machine::new_live();
        activate(None);
        let mut g = Game { m: m.expect("the machine") };
        g.m.init_state();
        let h = g.m.store.data_mut();
        h.present = Some(Default::default());
        let put = |at: usize, v: u32| h.mem.w32(VIEW_BASE + at as u32, v);
        put(PV::tick, 1);
        put(PV::mapWidth, 64);
        put(PV::mapHeight, 64);
        put(PV::unitCount, 3);
        h.mem.w16(VIEW_BASE + (PV::players + ViewPlayer::firstUnit) as u32, 1);
        for i in 0..3u32 {
            let u = VIEW_BASE + PV::units as u32 + ViewUnit::SIZE as u32 * i;
            h.mem.w16(u + ViewUnit::id as u32, i as u16 + 1);
            h.mem.w8(u + ViewUnit::relation as u32, 1 | 4 | 8);
            h.mem.w32(u + ViewUnit::x as u32, (100 + i) << 16);
        }
        h.mem.w32(STATE + 4 * word::BUFFER as u32, BUFFER);
        h.mem.w32(STATE + 4 * word::BUFFER as u32 + 4, BUFFER_SIZE as u32);
        begin_match(h, "Nowhere");
        g
    }
    /// A frame's `Input`: the events the presentation is left with.
    fn input(&mut self, events: &[[i32; 3]]) -> Vec<[i32; 3]> {
        let mem = self.m.store.data().mem;
        for (i, w) in events.iter().flatten().enumerate() {
            mem.w32(EVENTS + 4 * i as u32, *w as u32);
        }
        let n = input(&mut self.m.store, STATE, EVENTS, events.len() as i32).unwrap();
        (0..n as u32).map(|i| [0, 4, 8].map(|w| mem.r32(EVENTS + 12 * i + w) as i32)).collect()
    }
    fn client(&mut self) -> &mut Client {
        self.m.store.data_mut().client.as_deref_mut().unwrap()
    }
    fn runs(&mut self, i: usize) -> bool {
        self.client().mods[i].inst.is_some()
    }
    fn said(&mut self, i: usize) -> Vec<String> {
        self.client().mods[i].said.iter().cloned().collect()
    }
    fn action(&mut self) -> Vec<i32> {
        let h = self.m.store.data_mut();
        let n = action(h, BUFFER, BUFFER_SIZE);
        (0..n as u32 / 4).map(|i| h.mem.r32(BUFFER + 4 * i) as i32).collect()
    }
    fn sent(&mut self) -> usize {
        let p = self.m.store.data_mut().present.as_deref_mut().unwrap();
        std::mem::take(&mut p.requests).iter().filter(|r| matches!(r, Request::Send { .. })).count()
    }
}

fn lock() -> std::sync::MutexGuard<'static, ()> {
    ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner())
}

#[test]
fn input_is_offered_in_order_and_consumed() {
    let _one = lock();
    // the first mod takes the key T, the left button and the wheel; the second notes what it is offered
    let mut g = Game::new(&[
        "Client.on('input', function(e) return e.key == 84 or e.char == 116 or e.button == 1 or e.type == 'wheel' or e.type == 'move' end)",
        "local seen = {} Client.on('input', function(e) seen[#seen + 1] = e.type .. (e.key or e.button or e.char or '') .. (e.shift and 's' or '') .. (e.repeated and 'r' or '') .. '@' .. e.x end)
         Client.on('frame', function() local s = table.concat(seen, ' ') seen = {} if s ~= '' then error(s, 0) end end)",
    ]);
    let left = g.input(&[[4, 50, 60], [1, 16, 0], [1, 84, 0], [3, 116, 0], [1, 84, 0], [3, 116, 0], [2, 84, 0], [1, 65, 0], [3, 97, 0], [2, 65, 0], [2, 16, 0], [5, 51, 60], [6, 52, 60], [7, 52, 60], [8, 52, 60], [13, 1, 0], [14, 0, 0], [15, 0, 0], [11, 0, 0]]);
    assert_eq!(left, [[4, 50, 60], [1, 16, 0], [2, 84, 0], [1, 65, 0], [3, 97, 0], [2, 65, 0], [2, 16, 0], [7, 52, 60], [8, 52, 60], [11, 0, 0]]);
    assert_eq!(g.said(1), ["move@50 keydown16s@50 keyup84s@50 keydown65s@50 char97s@50 keyup65s@50 keyup16@50 up1@52 down2@52 up2@52 down3@52 up3@52"]);
    // a press taken in one frame takes its release in a later one; one that was let through doesn't
    assert_eq!(g.input(&[[5, 1, 1], [7, 1, 1]]), [[7, 1, 1]]);
    assert_eq!(g.input(&[[6, 1, 1], [8, 1, 1]]), [[8, 1, 1]]);
    // a text field has the keyboard, then a dialog is open
    let state = |g: &mut Game, flags: i32| g.m.store.data().mem.w32(STATE + 4 * word::FLAGS as u32, flags as u32);
    state(&mut g, TYPING);
    assert_eq!(g.input(&[[1, 84, 0], [3, 116, 0], [2, 84, 0]]), [[1, 84, 0], [3, 116, 0], [2, 84, 0]]);
    state(&mut g, DIALOG);
    assert_eq!(g.input(&[[1, 84, 0], [5, 1, 1], [6, 1, 1], [13, 1, 0]]), [[1, 84, 0], [5, 1, 1], [6, 1, 1]]);
}

#[test]
fn actions_come_in_the_order_they_were_queued() {
    let _one = lock();
    let mut g = Game::new(&["Client.on('frame', function() UI.select({3, 1}) UI.camera(5, 6) UI.mode(2) UI.pointAt(1, 2, 3) UI.pointAt() UI.select({}) end)", "Client.on('frame', function() UI.camera(7, 8) end)"]);
    g.input(&[]);
    let all: Vec<Vec<i32>> = std::iter::from_fn(|| Some(g.action()).filter(|a| !a.is_empty())).collect();
    assert_eq!(all, [vec![1, 2, 3, 1], vec![2, 2, 5, 6], vec![3, 2, 2, 0], vec![4, 4, 1 << 16, 2 << 16, 3 << 16, -1], vec![5, 0], vec![1, 0], vec![2, 2, 7, 8]]);
}

#[test]
fn a_failing_mod_is_dropped_and_the_others_run_on() {
    let _one = lock();
    let mut g = Game::new(&[
        "this is no Lua",
        "local n = 0 Client.on('frame', function() n = n + 1 error('no ' .. n % 2, 0) end)",
        "Client.on('frame', function() string.find(('a'):rep(5000), ('a*'):rep(20) .. 'b') end)",
        "Client.on('frame', function() while true do end end)",
        "Client.on('frame', function() UI.camera(1, 1) end)",
    ]);
    g.input(&[]);
    assert_eq!([0, 1, 2, 3, 4].map(|i| g.runs(i)), [false, true, false, true, true]);
    assert!(g.said(3)[0].contains("instruction limit reached"), "{:?}", g.said(3));
    for _ in 0..18 {
        g.input(&[]);
    }
    assert!(g.runs(1));
    assert_eq!(g.said(1).len(), 2);
    g.input(&[]);
    assert_eq!([1, 3, 4].map(|i| g.runs(i)), [false, false, true]);
    assert_eq!(g.client().actions.len(), 20);
}

#[test]
fn commands_stop_at_the_cap_and_at_locksteps_room() {
    let _one = lock();
    let mut g = Game::new(&["Client.on('frame', function() local n = 0 for i = 1, 600 do if Order.give({1, 2, 3, 9}, 1, 40, 0, 40) then n = n + 1 end end error(n .. ' ' .. tostring(Order.give({9}, 1, 40, 0, 40)), 0) end)"]);
    g.input(&[]);
    assert_eq!((g.sent(), g.said(0)), (512, vec!["512 false".to_string()]));
    g.client().room = Some(10);
    g.input(&[]);
    assert_eq!(g.sent(), 10);
}

#[test]
fn hooks_change_the_site_and_the_point_in_turn() {
    let _one = lock();
    let mut g = Game::new(&["Client.on('site', function(t) return t.cx + 1, t.cz end) Client.on('count', function(t) return t.count * 2 end)", "Client.on('site', function(t) return t.cx + 1, 99 end) Client.on('count', function(t) return t.count + 1 end)", "Client.on('site', function(t) return t.cx, t.cz + 5 end)"]);
    g.input(&[]);
    let mem = g.m.store.data().mem;
    mem.w32(BUFFER, 10);
    mem.w32(BUFFER + 4, 20);
    assert_eq!(build_site(&mut g.m.store, STATE, 1, BUFFER).unwrap(), 1);
    assert_eq!([mem.r32(BUFFER), mem.r32(BUFFER + 4)], [11, 25]);
    assert_eq!(g.client().mods[1].errors, 1);
    assert_eq!(build_count(&mut g.m.store, STATE, 1, 5).unwrap(), 11);
}

#[test]
fn a_match_after_the_first_starts_the_mods_anew() {
    let _one = lock();
    let mut g = Game::new(&["count = (count or 0) + 1 Client.on('frame', function() UI.camera(count, Client.setting(2)) end)"]);
    for _ in 0..2 {
        g.input(&[]);
        assert_eq!(g.action(), [2, 2, 1, 7]);
        let h = g.m.store.data_mut();
        begin_match(h, "Nowhere");
    }
}

#[test]
fn the_covering_mod_draws_first() {
    let _one = lock();
    let mark = |n: i32, more: &str| format!("Client.on('draw', function() UI.camera({n}, 1) end) Client.on('drawscreen', function() UI.camera({n}, 2) end) {more}");
    let mods = [mark(1, ""), mark(2, ""), mark(3, "Client.on('frame', function() n = (n or 0) + 1 UI.cover(n == 1) end)"), mark(4, "")];
    let mut g = Game::new(&mods.each_ref().map(String::as_str));
    let drawn = |g: &mut Game, layer: i32| -> Vec<i32> {
        g.m.store.data_mut().present.as_deref_mut().unwrap().disp.ensure();
        draw_layer(&mut g.m.store, STATE, layer).unwrap();
        std::iter::from_fn(|| Some(g.action()).filter(|a| !a.is_empty())).map(|a| a[2]).collect()
    };
    g.input(&[]);
    assert_eq!((drawn(&mut g, 1), drawn(&mut g, 2)), (vec![3, 1, 2, 4], vec![1, 2, 3, 4]));
    g.input(&[]);
    assert_eq!(drawn(&mut g, 1), [1, 2, 3, 4]);
}
