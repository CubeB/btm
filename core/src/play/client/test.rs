//! The group's calls as the presentation makes them, over a view written by hand.
use super::*;
use crate::mods::machine_test::ONE_AT_A_TIME;
use crate::mods::manifest::SettingKind;
use crate::mods::session::{activate, Change, Script, Session, Setting};
use crate::play::machine::Machine;
use crate::play::present::display::LiveOp;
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
        let int = |word| setting("n", SettingKind::Int { default: 0, min: 0, max: 9 }, word);
        Game::of(scripts.iter().enumerate().map(|(i, s)| ScriptMod { name: format!("M{i}"), on: true, scripts: vec![script(s, None)], settings: vec![int(1), int(7)], ..Default::default() }).collect())
    }
    fn of(script_mods: Vec<ScriptMod>) -> Game {
        activate(Some(Session { script_mods, ..Default::default() }));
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
        for (i, w) in [640, 480, 128, 32, 512, 416].into_iter().enumerate() {
            h.mem.w32(STATE + 4 * (word::SCREEN + i) as u32, w);
        }
        h.mem.w32(STATE + 4 * word::BUFFER as u32, BUFFER);
        h.mem.w32(STATE + 4 * word::BUFFER as u32 + 4, BUFFER_SIZE as u32);
        begin_match(h, "Nowhere", false);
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

fn script(text: &str, when: Option<usize>) -> Script {
    Script { name: "main.lua".into(), text: Arc::new(text.as_bytes().to_vec()), when }
}

fn setting(name: &str, kind: SettingKind, word: u32) -> Setting {
    Setting { name: name.into(), kind, word, change: Change::Any }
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
fn the_scales_are_queued_in_thousandths() {
    let _one = lock();
    let mut g = Game::new(&["Client.on('frame', function()
        UI.scale(1.5) UI.scale(2) UI.zoom(0.25) UI.zoom(1e9, 300, 200)
        for _, bad in ipairs({{0}, {-1}, {0 / 0}, {'x'}, {}}) do assert(not pcall(UI.scale, bad[1])) end
        assert(not pcall(UI.zoom, 1, 5))
        UI.camera(1, 1)
      end)"]);
    g.input(&[]);
    let all: Vec<Vec<i32>> = std::iter::from_fn(|| Some(g.action()).filter(|a| !a.is_empty())).collect();
    assert_eq!(all, [vec![6, 1, 1500], vec![6, 1, 2000], vec![7, 1, 250], vec![7, 3, 1_000_000, 300, 200], vec![2, 2, 1, 1]]);
}

#[test]
fn the_scales_end_with_the_mod_that_gave_them() {
    let _one = lock();
    let mut g = Game::new(&["UI.scale(2) UI.zoom(3)", "UI.zoom(4) Client.on('frame', function() error('no', 0) end)"]);
    let actions = |g: &mut Game| -> Vec<Vec<i32>> { std::iter::from_fn(|| Some(g.action()).filter(|a| !a.is_empty())).collect() };
    g.input(&[]);
    assert_eq!(actions(&mut g), [vec![6, 1, 2000], vec![7, 1, 3000], vec![7, 1, 4000]]);
    // the first mod is switched off, whose zoom was not the last
    g.client().defs[0].on = false;
    g.client().mods[0].stale = true;
    g.input(&[]);
    assert_eq!(actions(&mut g), [[6, 1, 1000]]);
    (0..MAX_ERRORS).for_each(|_| drop(g.input(&[])));
    assert_eq!(actions(&mut g), [[7, 1, 1000]]);
}

#[test]
fn the_pointer_follows_the_screen_to_another_size() {
    let _one = lock();
    let mut g = Game::new(&["Client.on('input', function(e) UI.camera(e.screenX, e.screenY) end)"]);
    let mem = g.m.store.data().mem;
    g.input(&[[4, 600, 400]]);
    for (at, v) in [(word::SCREEN, 1280), (word::SCREEN + 1, 960), (word::SCREEN_POINTER, 1200), (word::SCREEN_POINTER + 1, 800)] {
        mem.w32(STATE + 4 * at as u32, v);
    }
    g.input(&[[64, 1, 0]]);
    assert_eq!([g.action(), g.action()], [[2, 2, 600, 400], [2, 2, 1200, 800]]);
}

/// A screen of 640 by 480 whose battle rect shows a view of 1024 by 832, twice as many pixels each way.
#[test]
fn a_scaled_view_has_coordinates_and_a_surface_of_its_own() {
    let _one = lock();
    let mut g = Game::new(&["Client.on('input', function(e) UI.camera(e.x, e.y) UI.camera(e.screenX, e.screenY) end)
         Client.on('frame', function() local s = UI.state() UI.camera(s.scale * 100 // 1, s.zoom * 100 // 1) UI.camera(s.screenX, s.screenY) end)
         for i, name in ipairs({'draw', 'drawscreen'}) do Client.on(name, function() Draw.fill(-9, -9, 9999, 9999, i) end) end"]);
    let mem = g.m.store.data().mem;
    for (at, v) in [(word::RECT + 2, 1024), (word::RECT + 3, 832), (word::SCALE, 1500), (word::ZOOM, 500), (word::SCREEN_POINTER, 9), (word::SCREEN_POINTER + 1, 8)] {
        mem.w32(STATE + 4 * at as u32, v);
    }
    // in the view, the minimap's column, the bar over the view and the one under it
    g.input(&[[4, 128, 32, 0], [4, 639, 447, 0], [4, 100, 460, 0], [4, 300, 10, 0], [4, 300, 450, 0]].map(|[k, x, y, _]| [k, x, y]));
    let at: Vec<Vec<i32>> = std::iter::from_fn(|| Some(g.action()).filter(|a| !a.is_empty())).map(|a| a[2..].to_vec()).collect();
    let want = [[129, 33], [128, 32], [1151, 863], [639, 447], [100, 460], [100, 460], [300, 10], [300, 10], [300, 866], [300, 450], [150, 50], [9, 8]];
    assert_eq!(at, want);

    let h = g.m.store.data_mut();
    let d = &mut h.present.as_deref_mut().unwrap().disp;
    d.ensure();
    d.live = Some(Vec::new());
    view(h, 1152, 896);
    draw_layer(&mut g.m.store, STATE, 1).unwrap();
    view(g.m.store.data_mut(), 0, 0);
    draw_layer(&mut g.m.store, STATE, 2).unwrap();
    let ops = g.m.store.data_mut().present.as_deref_mut().unwrap().disp.live.take().unwrap();
    let ops: Vec<String> = ops.into_iter().map(|o| match o {
        LiveOp::Line(l) => l,
        LiveOp::View(name, w, h) => format!("view {name} {w} {h}"),
        LiveOp::ShowView { view, from, to } => format!("show {view} {from:?} {to:?}"),
        _ => "other".into(),
    }).collect();
    assert_eq!(ops, ["view BATTLEVIEW 1152 896", "fill BATTLEVIEW 128 32 1152 864 1", "show BATTLEVIEW [128, 32, 1152, 864] [128, 32, 640, 448]", "fill screen 0 0 640 480 2"]);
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
        begin_match(h, "Nowhere", false);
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
    all.into_iter().filter_map(|o| if let LiveOp::Line(l) = o { Some(l) } else { None }).collect()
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
    drop_mod(g.m.store.data_mut(), 1, "a test", false);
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

const F10: [i32; 3] = [1, 121, 0];

/// A click on line `line` of the open menu of `rows` rows, all shown, `x` pixels from its left edge.
fn click(rows: i32, line: i32, x: i32) -> [[i32; 3]; 2] {
    let top = (32 + 448 - (24 + 20 + 16 * rows)) / 2;
    let (x, y) = (128 + (512 - 360) / 2 + x, top + 24 + 16 * line + 8);
    [[5, x, y], [6, x, y]]
}

/// A mod that says its settings each frame and when it started, with a switch for a second script.
fn told(digest: u8) -> ScriptMod {
    let settings = vec![
        setting("extra", SettingKind::Bool { default: false }, 0),
        setting("size", SettingKind::Int { default: 8, min: 0, max: 9 }, 8),
        setting("key", SettingKind::Choice { default: 0, choices: vec!["x".into(), "c".into()] }, 0),
        Setting { change: Change::BeforeMatch, ..setting("snow", SettingKind::Bool { default: true }, 1) },
        Setting { change: Change::Never, ..setting("rules", SettingKind::Bool { default: true }, 1) },
    ];
    let main = "local size = Client.setting(2) Client.on('frame', function() n = (n or 0) + 1 UI.camera(size * 10 + Client.setting(3), extra or 0) UI.mode(n % 10 + 1) end)";
    ScriptMod { digest: [digest; 32], name: "Told".into(), on: true, scripts: vec![script(main, None), script("extra = 5", Some(0))], settings }
}

#[test]
fn the_menu_changes_a_setting_and_starts_its_mod_anew() {
    let _one = lock();
    let mut g = Game::of(vec![told(1), ScriptMod { digest: [2; 32], ..told(2) }]);
    let frame = |g: &mut Game, events: &[[i32; 3]]| -> (usize, Vec<i32>) {
        let left = g.input(events).len();
        let mut all: Vec<Vec<i32>> = std::iter::from_fn(|| Some(g.action()).filter(|a| !a.is_empty())).collect();
        all.truncate(2);
        (left, all.iter().flat_map(|a| a[2..4].to_vec()).collect())
    };
    // closed, the presses are the game's
    assert_eq!(frame(&mut g, &click(10, 1, 30)), (2, vec![80, 0, 2, 0]));
    assert_eq!(frame(&mut g, &[F10, [2, 121, 0]]), (1, vec![80, 0, 3, 0]));
    // the first mod's rows are its switch and four settings
    assert_eq!(frame(&mut g, &click(10, 1, 30)), (0, vec![80, 5, 2, 0]));
    assert_eq!(g.client().mods[1].start_tick, 1);
    assert_eq!(g.client().defs[1].settings[0].word, 0);
    // up to the limit, and not past it
    assert_eq!(frame(&mut g, &click(10, 2, 350)).1, [90, 5, 2, 0]);
    assert_eq!(frame(&mut g, &click(10, 2, 350)).1, [90, 5, 3, 0]);
    assert_eq!(frame(&mut g, &[&[[1, 16, 0]][..], &click(10, 2, 215), &[[2, 16, 0]]].concat()).1, [0, 5, 2, 0]);
    // a click beside the buttons changes no number
    assert_eq!(frame(&mut g, &click(10, 2, 100)).1, [0, 5, 3, 0]);
    assert_eq!(frame(&mut g, &click(10, 3, 215)).1, [1, 5, 2, 0]);
    // one that is for the next match
    assert_eq!(frame(&mut g, &click(10, 4, 30)).1, [1, 5, 3, 0]);
    // outside the panel, and with a dialog open, the presses are the game's
    assert_eq!(frame(&mut g, &[[5, 130, 40], [6, 130, 40]]).0, 2);
    let state = |g: &mut Game, flags: i32| g.m.store.data().mem.w32(STATE + 4 * word::FLAGS as u32, flags as u32);
    state(&mut g, DIALOG);
    assert_eq!(frame(&mut g, &click(10, 1, 30)).0, 2);
    state(&mut g, 0);
    // Escape closes it once, and the characters and repeats of that press go too
    assert_eq!(frame(&mut g, &[[1, 27, 0], [3, 27, 0], [1, 27, 0], [3, 27, 0]]).0, 0);
    assert_eq!(frame(&mut g, &[[1, 27, 0], [3, 27, 0], [2, 27, 0], [1, 27, 0], [3, 27, 0]]).0, 3);
    assert_eq!(frame(&mut g, &click(10, 1, 30)).0, 2);
    // the next match has what was set
    begin_match(g.m.store.data_mut(), "Nowhere", false);
    assert_eq!(frame(&mut g, &[]).1, [1, 5, 2, 0]);
}

#[test]
fn the_menu_switches_a_mod_off_and_starts_a_dropped_one() {
    let _one = lock();
    let broken = ScriptMod { digest: [3; 32], name: "Broken".into(), on: true, scripts: vec![script("error('no')", Some(0))], settings: vec![setting("run", SettingKind::Bool { default: true }, 1)] };
    let cover = ScriptMod { digest: [4; 32], name: "Cover".into(), on: true, scripts: vec![script("Client.on('frame', function() UI.cover(true) end)", None)], ..Default::default() };
    let mut g = Game::of(vec![broken, cover]);
    g.input(&[F10]);
    assert_eq!((g.runs(0), g.runs(1), covers(g.m.store.data_mut(), STATE)), (false, true, 1));
    g.input(&click(3, 2, 100));
    assert_eq!((g.runs(1), covers(g.m.store.data_mut(), STATE)), (false, 0));
    g.input(&click(3, 2, 100));
    assert_eq!((g.runs(1), covers(g.m.store.data_mut(), STATE)), (true, 1));
    // off and on again, it is tried again; with its script off, it has nothing to run
    let said = |g: &mut Game| (g.client().mods[0].def.used().count(), g.runs(0));
    g.input(&click(3, 1, 100));
    assert_eq!(said(&mut g), (0, false));
    g.client().defs[0].scripts[0] = script("", Some(0));
    g.input(&click(3, 1, 100));
    assert_eq!(said(&mut g), (1, true));
}

#[test]
fn a_mod_switched_off_gives_up_its_nano_colours() {
    let _one = lock();
    let mut g = Game::of(vec![ScriptMod { digest: [8; 32], name: "Nano".into(), on: true, scripts: vec![script("Draw.nano({5})", None)], ..Default::default() }]);
    g.input(&[F10]);
    assert_eq!(nano(g.m.store.data(), 161), 5);
    g.input(&click(1, 0, 100));
    assert_eq!(nano(g.m.store.data(), 161), 161);
    g.input(&click(1, 0, 100));
    assert_eq!(nano(g.m.store.data(), 161), 5);
}

#[test]
fn a_menu_longer_than_the_view_scrolls() {
    let _one = lock();
    let int = |i: usize| setting(&format!("s{i}"), SettingKind::Bool { default: false }, 0);
    let mut g = Game::of(vec![ScriptMod { digest: [5; 32], name: "Long".into(), on: true, scripts: vec![script("", None)], settings: (0..40).map(int).collect() }]);
    let on = |g: &mut Game| -> Vec<usize> { g.client().defs[0].settings.iter().enumerate().filter(|(_, s)| s.word != 0).map(|(i, _)| i).collect() };
    // 416 - 16 - 44 pixels show 22 rows of 41
    let at = |line: i32| click(22, line, 100);
    g.input(&[F10]);
    g.input(&at(1));
    g.input(&[[4, 400, 240], [64, -1000, 0]]);
    g.input(&at(21));
    g.input(&[[4, 400, 240], [64, 1, 0]]);
    g.input(&at(21));
    assert_eq!(on(&mut g), [0, 38, 39]);
}

#[test]
fn starting_failing_mods_again_uses_bounded_memory() {
    let _one = lock();
    let one = |digest: u8, text: &str| ScriptMod { digest: [digest; 32], name: "Fails".into(), on: true, scripts: vec![script(text, None)], ..Default::default() };
    let trap = "Client.on('frame', function() string.find(('a'):rep(5000), ('a*'):rep(20) .. 'b') end)";
    let mut g = Game::of(vec![one(6, "error('no')"), one(7, trap)]);
    g.input(&[F10]);
    // an instance that ended with an error is used again
    for _ in 0..12 {
        g.input(&click(2, 0, 100));
        assert!(g.client().spare.len() <= 1);
    }
    // each off and on is one more trap, up to the limit
    for _ in 0..12 {
        g.input(&click(2, 1, 100));
        g.input(&click(2, 1, 100));
    }
    assert_eq!((g.client().traps[1], g.runs(1)), (MAX_TRAPS, false));
}

#[test]
fn a_mod_keeps_no_text_in_a_run_without_a_player() {
    let _one = lock();
    let mut g = Game::new(&["Client.on('frame', function() error(tostring(Client.save('x')) .. tostring(Client.saved()), 0) end)"]);
    g.input(&[]);
    assert_eq!(g.said(0), ["falsenil"]);
}

#[test]
fn a_units_state_is_told() {
    let _one = lock();
    let mut g = Game::new(&["Client.on('frame', function()
        local u, t = View.units{'built', 'flying', 'speed', 'moving', 'pitch', 'bank', 'health'}, {}
        for i = 1, u.n do t[i] = table.concat({u.built[i], tostring(u.flying[i]), u.speed[i], tostring(u.moving[i]), u.pitch[i], u.bank[i], u.health[i]}, ',') end
        error(table.concat(t, ' '), 0)
    end)"]);
    let mem = g.m.store.data().mem;
    let unit = |i: usize, f: usize| VIEW_BASE + (PV::units + ViewUnit::SIZE * i + f) as u32;
    mem.w32(unit(1, ViewUnit::buildLeft), 0.25f32.to_bits());
    mem.w32(unit(2, ViewUnit::flags), 2);
    mem.w8(unit(2, ViewUnit::moved), 1);
    mem.w16(unit(2, ViewUnit::pitch), -5i16 as u16);
    mem.w16(unit(2, ViewUnit::bank), 7);
    mem.w16(unit(0, ViewUnit::health), 40);
    // one that is dying
    mem.w16(unit(1, ViewUnit::health), -3i16 as u16);
    g.input(&[]);
    // the first is another unit two ticks later, and the third went 3 by 4 pixels
    mem.w32(VIEW_BASE + PV::tick as u32, 3);
    mem.w16(unit(0, ViewUnit::id), 9);
    mem.w32(unit(2, ViewUnit::x), 105 << 16);
    mem.w32(unit(2, ViewUnit::z), 4 << 16);
    g.input(&[]);
    let first = "1000,false,0,false,0,0,40 750,false,0,false,0,0,0 1000,true,0,true,-5,7,0";
    let mut said = g.said(0);
    said.sort();
    assert_eq!(said, [first, "1000,false,0,false,0,0,40 750,false,0,false,0,0,0 1000,true,75,true,-5,7,0"]);
}

/// A sight grid of 32 by 32 squares, with line of sight on and only the west half in sight.
fn half_in_sight(h: &Host) {
    h.mem.w32(VIEW_BASE + PV::gridWidth as u32, 32);
    h.mem.w32(VIEW_BASE + PV::gridHeight as u32, 32);
    h.mem.w16(VIEW_BASE + PV::sightOptions as u32, 2);
    for i in 0..1024 {
        h.mem.w8(VIEW_BASE + PV::sight as u32 + i, if i % 32 < 16 { 2 } else { 1 });
    }
}

#[test]
fn a_shots_start_out_of_sight_is_not_told() {
    use crate::play::view::layout::ViewProjectile as P;
    let _one = lock();
    let mut g = Game::new(&["Client.on('frame', function()
        local p, t = View.projectiles({'kind', 'x', 'startX', 'startY', 'startZ', 'startSeen', 'tick', 'color'}), {}
        for i = 1, p.n do t[i] = table.concat({p.kind[i], p.x[i], p.startX[i], p.startY[i], p.startZ[i], tostring(p.startSeen[i]), p.tick[i], p.color[i]}, ',') end
        error(table.concat(t, ' ') .. ' ' .. tostring(Map.lava()), 0)
    end)"]);
    let h = g.m.store.data_mut();
    half_in_sight(h);
    for (k, kind, colour) in [(3u32, 0u8, 9u8), (4, 4, 1)] {
        let w = h.game + L::Game::weapons + L::WeaponDef::SIZE * k;
        h.mem.w8(w + L::WeaponDef::shotKind, kind);
        h.mem.w8(w + L::WeaponDef::colour, colour);
    }
    h.mem.w32(VIEW_BASE + PV::projectileCount as u32, 3);
    for (i, (weapon, start)) in (0u32..).zip([(3u16, 200), (3, 700), (4, 210)]) {
        let r = VIEW_BASE + PV::projectiles as u32 + P::SIZE as u32 * i;
        h.mem.w16(r + P::weaponIndex as u32, weapon);
        for (f, v) in [(P::x, 100), (P::y, 10), (P::z, 90), (P::startX, start), (P::startY, 20), (P::startZ, 80)] {
            h.mem.w32(r + f as u32, v << 16);
        }
        h.mem.w32(r + P::spawnTick as u32, 77);
    }
    g.input(&[]);
    assert_eq!(g.said(0), ["0,100,200,20,80,true,77,9 0,100,100,10,90,false,77,9 4,100,210,20,80,true,77,-1 false"]);
}

#[test]
fn explosions_keep_their_numbers_and_unseen_ones_are_left_out() {
    use crate::play::view::layout::ViewDebris as D;
    let _one = lock();
    let mut g = Game::new(&["Client.on('frame', function()
        local e, t = View.explosions({'id', 'x', 'frame', 'size', 'splash'}), {}
        for i = 1, e.n do t[i] = table.concat({e.id[i], e.x[i], e.frame[i], e.size[i], tostring(e.splash[i])}, ',') end
        error(table.concat(t, ' '), 0)
    end)"]);
    const SEQUENCE: u32 = 0x40_0000;
    let h = g.m.store.data_mut();
    half_in_sight(h);
    let (sequence, picture) = (h.blk(SEQUENCE), h.blk(SEQUENCE + 256));
    h.mem.w16(sequence, 20);
    for f in 0..20 {
        h.mem.w32(sequence + 40 + 8 * f, picture);
    }
    h.mem.w16(picture + L::GafFrame::width, 30);
    h.mem.w16(picture + L::GafFrame::height, 44);
    h.gw32(L::Game::src1 + 4 * 3, sequence);
    let w = h.game + L::Game::weapons + L::WeaponDef::SIZE * 2;
    h.mem.w32(w + L::WeaponDef::splash, sequence);
    let mut told = |tick: u32, rows: &[(u16, u16, u32)]| -> String {
        let h = g.m.store.data_mut();
        h.mem.w32(VIEW_BASE + PV::tick as u32, tick);
        h.mem.w32(VIEW_BASE + PV::debrisCount as u32, rows.len() as u32);
        for (i, (sprite, frame, x)) in (0u32..).zip(rows) {
            let r = VIEW_BASE + PV::debris as u32 + D::SIZE as u32 * i;
            h.mem.w16(r + D::sprite as u32, *sprite);
            h.mem.w16(r + D::frame as u32, *frame);
            h.mem.w32(r + D::x as u32, x << 16);
            h.mem.w32(r + D::z as u32, 100 << 16);
        }
        // the mod starts in the first of these frames
        if let Some(m) = g.client().mods.first_mut() {
            m.said.clear();
            m.errors = 0;
        }
        g.input(&[]);
        g.said(0).remove(0)
    };
    // the second has no picture, and the third is out of sight
    assert_eq!(told(1, &[(3, 15, 100), (0xffff, 0, 90), (3, 0, 700), (13, 2, 50)]), "1,100,15,44,false 2,50,2,44,true");
    assert_eq!(told(1, &[(3, 15, 100), (0xffff, 0, 90), (3, 0, 700), (13, 2, 50)]), "1,100,15,44,false 2,50,2,44,true");
    // one more on the place of the first, which goes on
    assert_eq!(told(2, &[(3, 16, 100), (13, 3, 50), (3, 0, 100)]), "1,100,16,44,false 2,50,3,44,true 3,100,0,44,false");
    // the first ended, and a new one started where it was
    assert_eq!(told(3, &[(3, 1, 100), (3, 0, 100)]), "3,100,1,44,false 4,100,0,44,false");
    // a picture goes on by a frame a tick at the most
    assert_eq!(told(5, &[(3, 4, 100)]), "5,100,4,44,false");
}

#[test]
fn a_type_tells_how_it_floats_and_its_models_size() {
    let _one = lock();
    let mut g = Game::new(&["Client.on('frame', function()
        local t = {}
        for k = 1, 2 do
          local d = UnitDefs[k]
          t[k] = table.concat({tostring(d.floater), tostring(d.canHover), tostring(d.amphibious), d.movementClass, d.waterline, d.minWaterDepth, d.modelHeight, d.modelWidth, d.modelLength}, ',')
        end
        error(table.concat(t, ' '), 0)
    end)"]);
    const DEFS: u32 = 0x40_0000;
    const TYPES: u32 = 0x41_0000;
    const MODEL: u32 = 0x42_0000;
    let h = g.m.store.data_mut();
    h.gw32(L::Game::unitDefCount, 3);
    h.gw32(L::Game::defs, DEFS);
    h.gw32(L::Game::types, TYPES);
    use L::UnitDef as U;
    for (ty, flags) in [(1, 1u32 << 19), (2, 1 << 12 | 1 << 21)] {
        let d = h.blk(DEFS) + U::SIZE * ty;
        h.mem.w32(d + U::flags1, flags);
        h.mem.w8(d + U::draft, 6);
        h.mem.w16(d + U::minwaterdepth, 12);
        h.mem.w16(d + U::modelMaxYHigh, 31);
        h.mem.w16(d + U::footprintx, 3);
        h.mem.w16(d + U::footprintz, 5);
    }
    h.mem.w32(h.blk(DEFS) + U::SIZE * 2 + U::movementclass, MODEL + 4096);
    let class = h.blk(MODEL + 4096);
    h.mem.w32(class + L::MovementClass::name, class + 64);
    h.mem.write(class + 64, b"TANKSH2\0");
    // the first type's model: a piece with a selection face, which doesn't count, and a child 10 to the east
    use L::{Object3do as O, PieceFrame as F};
    let at = h.blk(MODEL);
    h.mem.w32(h.blk(TYPES) + 4, at);
    for (i, (x, z)) in (0u32..).zip([(-90i32, -90i32), (90, -90), (0, 90), (-8, -20), (8, -20), (0, 20)]) {
        h.mem.w32(at + 512 + 12 * i, (x << 16) as u32);
        h.mem.w32(at + 512 + 12 * i + 8, (z << 16) as u32);
        h.mem.w16(at + 800 + 2 * i, i as u16);
    }
    for (node, first, east, faces, n, child) in [(at, 0u32, 0u32, 1024, 2, at + 64), (at + 64, u32::MAX, 10, 1056, 1, 0)] {
        for (f, v) in [(O::firstFace, first), (O::box_x, east << 16), (O::vertices, at + 512), (O::faces, at + faces), (O::faceCount, n), (O::child, child)] {
            h.mem.w32(node + f, v);
        }
    }
    for (face, corners) in [(at + 1024, at + 800), (at + 1056, at + 806)] {
        h.mem.w32(face + F::count, 3);
        h.mem.w32(face + F::indices, corners);
    }
    g.input(&[]);
    assert_eq!(g.said(0), ["true,false,false,,6,12,31,26,40 false,true,true,TANKSH2,6,12,31,48,80"]);
}

#[test]
fn a_mods_sound_is_placed_in_the_view_and_logged() {
    let _one = lock();
    let mut g = Game::new(&["Client.on('frame', function()
        local t = {}
        for i, v in ipairs{Client.sound('a.wav', 0.5), Client.sound('a.wav', 3, 700, 300), Client.sound('b.wav', 1)} do t[i] = tostring(v) end
        for i = 1, 7 do t[#t + 1] = tostring(Client.sound('a.wav', 1)) end
        t[#t + 1] = select(2, pcall(Client.sound, 'a.wav', 1, 5))
        error(table.concat(t, ' '), 0)
    end)"]);
    let pcm = Arc::new(crate::play::client_sound::Pcm { rate: 22050, channels: 1, data: vec![1] });
    for (at, v) in [(word::RECT + 2, 512), (word::RECT + 3, 416), (word::SCROLL, 100), (word::SCROLL + 1, 50)] {
        g.m.store.data().mem.w32(STATE + 4 * at as u32, v);
    }
    g.m.store.data().mem.w32(VIEW_BASE + PV::seaLevel as u32, 20);
    g.client().sounds.give(b"a.wav", Some(pcm.clone()));
    g.client().sounds.give(b"b.wav", None);
    g.input(&[]);
    assert_eq!(g.said(0), ["true true false true true true true true true false Client.sound: a place is both x and z"]);
    let h = g.m.store.data_mut();
    let (all, lines) = (sounds(h), sound_lines(h));
    assert_eq!((all.len(), all[0].volume, all[0].place), (8, 0.5, None));
    assert_eq!((all[1].volume, all[1].place, Arc::ptr_eq(&all[1].sound, &pcm)), (1.0, Some((344, -32)), true));
    assert_eq!(lines[..2], ["1 client_sound M0/a.wav 500 - - -", "1 client_sound M0/a.wav 1000 344 - -32"]);
    assert_eq!((sounds(h).len(), sound_lines(h).len()), (0, 0));
}

/// The client module counts instructions in place (lua/src/config.h): the count, the errors' places and coroutines are Lua's own.
#[test]
fn instructions_are_counted_as_luas_hook_counts_them() {
    let _one = lock();
    let mut g = Game::new(&[
        "Client.on('frame', function() for i = 1, 500000 do end end)
         Client.on('input', function()
           local co = coroutine.wrap(function() for i = 1, 300000 do if i % 1000 == 0 then coroutine.yield(i) end end return 0 end)
           while co() ~= 0 do end
         end)",
        "local function inner(t)
           local a = 1
           return a + t.x.y
         end
         local function sorted() table.sort({3, 1, 2}, function(a, b)
           return a < b.z end) end
         Client.on('frame', function()
           local t = {select(2, pcall(inner, {})), select(2, pcall(sorted)), select(2, pcall(function() return 1 < {} end)),
             select(2, coroutine.resume(coroutine.create(function()
               local s = 'a' .. {}
             end))), select(2, pcall(function() local n = 0 for i = 1, 'x' do n = n + i end end)), select(2, pcall(function() error('own') end)),
             select(2, pcall(string.rep))}
           error(table.concat(t, '; '), 0)
         end)",
    ]);
    g.input(&[[4, 200, 200]]);
    // as with the hook called for every instruction
    assert_eq!(g.client().mods[0].tally, 1402);
    assert_eq!(g.said(1), ["main.lua:3: attempt to index a nil value (field 'x'); main.lua:6: attempt to index a number value (local 'b'); main.lua:8: attempt to compare number with table; \
        main.lua:10: attempt to concatenate a table value; main.lua:11: bad 'for' limit (number expected, got string); main.lua:11: own; bad argument #1 to 'string.rep' (string expected, got no value)"]);
}

/// Errors unwind the module's own calls (tools/wasm_unwind.py) from any depth, and leave Lua fit to go on.
#[test]
fn errors_unwind_from_any_depth() {
    let _one = lock();
    let mut g = Game::new(&[
        "local function deep(n) return (string.gsub('a', 'a', function() if n == 0 then error({n = 7}) end return deep(n - 1) end)) end
         local function endless() return (string.gsub('a', 'a', endless)) end
         local function stack() return 1 + stack() end
         local keep = {}
         local function memory() for i = 1, 1e6 do keep[i] = string.rep('x', 1000000) .. i end end
         local function closed(log)
           local a <close> = setmetatable({}, {__close = function(_, e) log[#log + 1] = 'a' .. e error('second', 0) end})
           local b <close> = setmetatable({}, {__close = function(_, e) log[#log + 1] = 'b' .. e end})
           error('first', 0)
         end
         Client.on('frame', function()
           local t = {}
           for i = 1, 300 do local ok, e = pcall(deep, i % 40) assert(not ok and e.n == 7) end
           local function add(...) local ok, e = pcall(...) t[#t + 1] = tostring(ok) .. ' ' .. tostring(e):gsub('^main.lua:%d+: ', ''):sub(1, 40) end
           for i = 1, 3 do add(endless) end
           add(stack)
           add(memory) keep = {} collectgarbage()
           local log = {} add(closed, log) t[#t + 1] = table.concat(log, ',')
           add(coroutine.wrap(function() pcall(coroutine.yield) coroutine.yield() end))
           local co = coroutine.create(function() local ok, e = pcall(function() coroutine.yield(1) deep(20) end) error(e.n, 0) end)
           coroutine.resume(co) t[#t + 1] = tostring(select(2, coroutine.resume(co)))
           add(function() xpcall(deep, function(e) error('in the handler', 0) end, 3) return 'after' end)
           add(pcall, pcall, error, 'x')
           add(load, 'x = = 1') t[#t + 1] = select(2, load('x = = 1'))
           add(function() return #string.rep('ab', 1000) + select('#', table.unpack({}, 1, 200)) end)
           t[#t + 1] = tostring(select('#', string.byte(string.rep('a', 100), 1, -1)))
           error(table.concat(t, '; '), 0)
         end)",
        // the limit is reached in the depth, and again after it is caught
        "Client.on('frame', function() for i = 1, 3 do pcall(function() string.gsub('a', 'a', function() while true do end end) end) end while true do end end)
         Client.on('input', function() error('still here', 0) end)",
    ]);
    g.input(&[[4, 200, 200]]);
    assert_eq!(g.said(0), ["false C stack overflow; false C stack overflow; false C stack overflow; false not enough memory; false not enough memory; false second; bfirst,afirst; true nil; 7; \
        true after; true true; true nil; [string \"x = = 1\"]:1: unexpected symbol near '='; true 2200; 100"]);
    let mut said = g.said(1);
    said.sort();
    assert_eq!(said, ["instruction limit reached", "still here"]);
}
