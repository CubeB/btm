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
    let left = g.input(&[[4, 50, 60], [1, 16, 0], [1, 84, 0], [3, 116, 0], [1, 84, 0], [3, 116, 0], [2, 84, 0], [1, 65, 0], [3, 97, 0], [2, 65, 0], [2, 16, 0], [5, 51, 60], [6, 52, 60], [7, 52, 60], [8, 52, 60], [64, 1, 0], [65, 0, 0], [66, 0, 0], [11, 0, 0]]);
    assert_eq!(left, [[4, 50, 60], [1, 16, 0], [2, 84, 0], [1, 65, 0], [3, 97, 0], [2, 65, 0], [2, 16, 0], [7, 52, 60], [8, 52, 60], [11, 0, 0]]);
    assert_eq!(g.said(1), ["move@50 keydown16s@50 keyup84s@50 keydown65s@50 char97s@50 keyup65s@50 keyup16@50 up1@52 down2@52 up2@52 down3@52 up3@52"]);
    // the console's music commands are the presentation's
    assert_eq!(g.input(&[[13, 1, 0], [14, 2, 0], [15, 0, 0]]), [[13, 1, 0], [14, 2, 0], [15, 0, 0]]);
    // a press taken in one frame takes its release in a later one; one that was let through doesn't
    assert_eq!(g.input(&[[5, 1, 1], [7, 1, 1]]), [[7, 1, 1]]);
    assert_eq!(g.input(&[[6, 1, 1], [8, 1, 1]]), [[8, 1, 1]]);
    // a text field has the keyboard, then a dialog is open
    let state = |g: &mut Game, flags: i32| g.m.store.data().mem.w32(STATE + 4 * word::FLAGS as u32, flags as u32);
    state(&mut g, TYPING);
    assert_eq!(g.input(&[[1, 84, 0], [3, 116, 0], [2, 84, 0]]), [[1, 84, 0], [3, 116, 0], [2, 84, 0]]);
    state(&mut g, DIALOG);
    assert_eq!(g.input(&[[1, 84, 0], [5, 1, 1], [6, 1, 1], [64, 1, 0]]), [[1, 84, 0], [5, 1, 1], [6, 1, 1]]);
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

#[test]
fn the_layers_under_the_fog_have_callbacks_of_their_own() {
    let _one = lock();
    let mut g = Game::new(&["for i, name in ipairs({'draw', 'drawscreen', 'drawground', 'drawworld'}) do
           Client.on(name, function() Draw.fill(-9, -9, 9999, 9999, i) end)
         end"]);
    let mem = g.m.store.data().mem;
    for (i, v) in [640, 480, 128, 32, 512, 416].into_iter().enumerate() {
        mem.w32(STATE + 4 * (word::SCREEN + i) as u32, v);
    }
    g.input(&[]);
    let mut drawn = |layer: i32| {
        let d = &mut g.m.store.data_mut().present.as_deref_mut().unwrap().disp;
        d.ensure();
        d.live = Some(Vec::new());
        draw_layer(&mut g.m.store, STATE, layer).unwrap();
        lines(&mut g)
    };
    assert_eq!(drawn(1), ["fill screen 128 32 640 448 1"]);
    assert_eq!(drawn(2), ["fill screen 0 0 640 480 2"]);
    assert_eq!(drawn(3), ["fill screen 128 32 640 448 3"]);
    assert_eq!(drawn(4), ["fill screen 128 32 640 448 4"]);
    assert!(drawn(5).is_empty());
}

fn lines(g: &mut Game) -> Vec<String> {
    let d = &mut g.m.store.data_mut().present.as_deref_mut().unwrap().disp;
    let all = d.live.replace(Vec::new()).unwrap_or_default();
    all.into_iter().filter_map(|o| if let crate::play::present::display::LiveOp::Line(l) = o { Some(l) } else { None }).collect()
}

#[test]
fn a_mod_can_stand_for_a_selection_box() {
    let _one = lock();
    let mut g = Game::new(&[
        "Client.on('selection', function(b) Draw.circle(b.x, b.y, b.radius, 7) return b.unit == 2 end)",
        "Client.on('selection', function(b) if b.unit == 3 then error('three', 0) end Draw.line(b.corners[1], b.corners[2], b.corners[3], b.corners[4], 8) end)",
        "Client.on('frame', function() end)",
    ]);
    let mem = g.m.store.data().mem;
    for (i, v) in [640, 480, 128, 32, 512, 416].into_iter().enumerate() {
        mem.w32(STATE + 4 * (word::SCREEN + i) as u32, v);
    }
    let record = BUFFER;
    let offer = |g: &mut Game, unit: u32| {
        for (i, v) in [unit, 280, 200, 300, 180, 320, 200, 300, 220].into_iter().enumerate() {
            mem.w32(record + 4 * i as u32, v);
        }
        let d = &mut g.m.store.data_mut().present.as_deref_mut().unwrap().disp;
        d.ensure();
        d.live = Some(Vec::new());
        let stands = selection(&mut g.m.store, record).unwrap();
        (stands, lines(g))
    };
    // before the mods run, the game's own box is drawn
    assert_eq!(offer(&mut g, 1), (false, vec![]));
    g.input(&[]);
    let circle = "circle screen 280 180 321 221 300 200 20 7".to_string();
    let line = "line screen 280 180 301 201 280 200 300 180 8".to_string();
    assert_eq!(offer(&mut g, 1), (false, vec![circle.clone(), line.clone()]));
    assert_eq!(offer(&mut g, 2), (true, vec![circle.clone(), line]));
    assert_eq!(offer(&mut g, 3), (false, vec![circle]));
    assert_eq!(g.said(1), ["three"]);
}

#[test]
fn a_failing_selection_callback_counts_one_error_a_frame() {
    let _one = lock();
    let mut g = Game::new(&[
        "Client.on('selection', function() error('always', 0) end)",
        "Client.on('selection', function() local n = 0 for i = 1, 400000 do n = n + i end return true end)",
        "Client.on('selection', function() return true end)",
    ]);
    g.m.store.data_mut().present.as_deref_mut().unwrap().disp.ensure();
    for frame in 1..=2 {
        g.input(&[]);
        for _ in 0..30 {
            assert!(selection(&mut g.m.store, BUFFER).unwrap());
        }
        assert_eq!([0, 1, 2].map(|i| g.client().mods[i].errors), [frame, frame, 0]);
    }
    assert!((0..3).all(|i| g.runs(i)));
    assert_eq!(g.said(0), ["always"]);
    assert!(g.said(1)[0].contains("instruction limit reached"));
}

#[test]
fn nano_particles_take_the_colours_given_last() {
    let _one = lock();
    let mut g = Game::new(&[
        "Draw.nano({5}) local n = 0 Client.on('frame', function() n = n + 1 if n == 4 then Draw.nano({}) end end)",
        "Draw.nano({1, 2, 3}) local n = 0 Client.on('frame', function() n = n + 1 if n == 2 then Draw.nano() elseif n == 3 then Draw.nano({9}) end end)",
        "Client.on('frame', function() if not pcall(Draw.nano, {256}) and not pcall(Draw.nano, {1, 2, 3, 4, 5, 6, 7, 8}) then error('no', 0) end end)",
    ]);
    let colours = |g: &mut Game| -> Vec<i32> { (161..165).map(|c| nano(g.m.store.data(), c)).collect() };
    assert_eq!(colours(&mut g), [161, 162, 163, 164]);
    g.input(&[]);
    assert_eq!(colours(&mut g), [1, 2, 3, 1]);
    assert_eq!(g.said(2), ["no"]);
    // the second gives its own up, and the first's are back
    g.input(&[]);
    assert_eq!(colours(&mut g), [5, 5, 5, 5]);
    g.input(&[]);
    assert_eq!(colours(&mut g), [9, 9, 9, 9]);
    drop_mod(g.m.store.data_mut(), 1, "a test");
    assert_eq!(colours(&mut g), [5, 5, 5, 5]);
    g.input(&[]);
    assert_eq!(colours(&mut g), [161, 162, 163, 164]);
}

/// Calls the presentation's own fuel export.
fn fuel(g: &mut Game, set: Option<i64>) -> i64 {
    let i = g.m.store.data().mods[Module::Presentation as usize].instance.unwrap();
    let mut f = |name: &str| i.get_export(&mut g.m.store, name).and_then(Extern::into_func).unwrap();
    let (put, left) = (f("__fuel_set"), f("__fuel_get"));
    if let Some(n) = set {
        put.call(&mut g.m.store, &[Val::I64(n)], &mut []).unwrap();
    }
    let mut r = [Val::I64(0)];
    left.call(&mut g.m.store, &[], &mut r).unwrap();
    match r[0] {
        Val::I64(n) => n,
        _ => unreachable!(),
    }
}

#[test]
fn what_a_mod_asks_the_presentation_is_not_the_frames_cost() {
    let _one = lock();
    let mut g = Game::new(&["Client.on('frame', function() Site.test(1, {5, 5}) error('tested', 0) end)"]);
    g.m.store.data_mut().gw32(L::Game::unitDefCount, 2);
    fuel(&mut g, Some(0));
    g.input(&[]);
    assert_eq!((g.said(0), fuel(&mut g, None)), (vec!["tested".to_string()], 0));
    // a failure of the presentation in such a call ends no match
    assert!(ask(&mut g.m.store, "NoSlot", &[]).is_err());
    assert!(g.m.store.data().fatal.is_none());
}

#[test]
fn files_read_have_a_cap_though_none_is_found() {
    let _one = lock();
    let mut g = Game::new(&["Client.on('frame', function()
           local n = 0
           local function more(f, ...) while n < 2000 and pcall(f, ...) do n = n + 1 end end
           more(Image.gaf, 'none.gaf', 'x', 0)
           local once = n
           n = 0
           local function each() return Image.gaf('none' .. n .. '.gaf', 'x', 0) end
           more(each)
           local gaf = pcall(each)
           local pcx, file = pcall(Image.pcx, 'none.pcx'), pcall(Client.file, 'none')
           error(once .. ' ' .. n .. ' ' .. tostring(gaf or pcx or file), 0)
         end)"]);
    g.input(&[]);
    assert_eq!(g.said(0), ["2000 1023 false"]);
}

#[test]
fn the_costs_of_a_frame_have_caps() {
    let _one = lock();
    let mut g = Game::new(&[
        "local s = {} for i = 1, 512 do s[i] = 5 end
         Client.on('frame', function() local n = 0 while pcall(Site.test, 1, s) do n = n + 1 end error(n .. ' ' .. select(2, pcall(Site.test, 1, s)), 0) end)",
        "local u = {} for i = 1, 5000 do u[i] = i end
         Client.on('frame', function() local n = 0 while pcall(UI.select, u) do n = n + 1 end error(n .. ' ' .. select(2, pcall(UI.select, u)), 0) end)",
    ]);
    g.m.store.data_mut().gw32(L::Game::unitDefCount, 2);
    for _ in 0..2 {
        g.input(&[]);
        while !g.action().is_empty() {}
    }
    assert_eq!(g.said(0), ["64 Site.test: more than 16384 sites are tested in a frame"]);
    assert_eq!(g.said(1), ["13 UI.select: more than 65536 numbers are queued in actions"]);
}

#[test]
fn another_players_units_show_what_the_panel_does() {
    let _one = lock();
    let mut g = Game::new(&["Client.on('frame', function()
        local u, p = View.units({'health', 'kills', 'order'}), View.players({'metal', 'energy'})
        local t = {}
        for i = 1, u.n do t[i] = u.health[i] .. ',' .. u.kills[i] .. ',' .. u.order[i] end
        for i = 1, p.n do t[#t + 1] = p.metal[i] .. ',' .. p.energy[i] end
        error(table.concat(t, ' '), 0)
    end)"]);
    const DEFS: u32 = 0x40_0000;
    let h = g.m.store.data_mut();
    h.gw32(L::Game::unitDefCount, 3);
    h.gw32(L::Game::defs, DEFS);
    for ty in 0..3u32 {
        h.mem.w32(h.blk(DEFS) + L::UnitDef::SIZE * ty + L::UnitDef::flags1, if ty == 2 { 1 << 14 } else { 0 });
    }
    // the player's own, one it controls, and two others', of which the second's type hides its health
    h.mem.w32(VIEW_BASE + PV::unitCount as u32, 4);
    for (i, (relation, ty)) in (0u32..).zip([(1u8, 2u16), (4, 2), (2, 1), (8, 2)]) {
        let u = VIEW_BASE + PV::units as u32 + ViewUnit::SIZE as u32 * i;
        h.mem.w8(u + ViewUnit::relation as u32, relation);
        h.mem.w16(u + ViewUnit::unitDefIndex as u32, ty);
        h.mem.w16(u + ViewUnit::health as u32, 90);
        h.mem.w16(u + ViewUnit::killCount as u32, 5);
        h.mem.w8(u + ViewUnit::orderKind as u32, 26);
    }
    for i in 0..3u32 {
        let p = VIEW_BASE + PV::players as u32 + ViewPlayer::SIZE as u32 * i;
        h.mem.w8(p + ViewPlayer::active as u32, 1);
        h.mem.w8(p + ViewPlayer::allied as u32, (i < 2) as u8);
        h.gw32(L::Game::players + L::Player::SIZE * i + L::Player::metal, 70f32.to_bits());
    }
    h.mem.wf32(VIEW_BASE + (PV::players + ViewPlayer::metal) as u32, 70.0);
    g.input(&[]);
    assert_eq!(g.said(0), ["90,5,26 90,5,26 90,0,0 -1,0,0 70,0 0,0 0,0"]);
}

#[test]
fn a_view_above_the_stock_limit_is_read_where_its_tables_are() {
    use crate::play::view::layout::{ViewBlip, ViewOrder};
    use crate::play::view::tables::{Tables, RECORD};
    let _one = lock();
    let mut g = Game::new(&["Client.on('frame', function()
        local u, o, c = View.units({'id'}), View.orders(9001, {'kind'}), View.contacts({'id'})
        Order.give({3, 700, 701, 1200}, 1, 40, 0, 40)
        error(u.n .. ',' .. u.id[u.n] .. ' ' .. o.n .. ',' .. o.kind[1] .. ' ' .. c.n .. ',' .. c.id[1], 0)
    end)"]);
    let t = Tables::of_limit(1500);
    let h = g.m.store.data_mut();
    for (i, w) in t.record().iter().enumerate() {
        h.mem.w32(VIEW_BASE + (RECORD + 4 * i) as u32, *w);
    }
    h.mem.w32(VIEW_BASE + PV::unitCount as u32, 9001);
    for i in 0..9001 {
        let u = VIEW_BASE + (t.units + ViewUnit::SIZE * i) as u32;
        h.mem.w16(u + ViewUnit::id as u32, i as u16 + 1);
        h.mem.w8(u + ViewUnit::relation as u32, 1 | 4 | 8);
    }
    let last = VIEW_BASE + (t.units + ViewUnit::SIZE * 9000) as u32;
    let order = PV::orders_N + 5;
    h.mem.w32(last + ViewUnit::firstOrder as u32, order as u32);
    h.mem.w32(last + ViewUnit::orderCount as u32, 1);
    h.mem.w8(VIEW_BASE + (t.orders + ViewOrder::SIZE * order + ViewOrder::kind) as u32, 13);
    h.mem.w32(VIEW_BASE + PV::blipCount as u32, 1);
    let blip = VIEW_BASE + t.blips as u32;
    h.mem.w16(blip + ViewBlip::id as u32, 12000);
    h.mem.w8(blip + ViewBlip::flags as u32, 1);
    g.input(&[]);
    assert_eq!(g.said(0), ["9001,9001 1,13 1,12000"]);
    assert_eq!(g.sent(), 3);
}
