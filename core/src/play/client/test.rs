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
    /// A frame of a battle whose items are a terrain, one shot, and what the "draw" callbacks draw over them.
    fn battle(&mut self, tick: u32) -> Option<Box<crate::play::fx::Fx>> {
        self.input(&[]);
        self.drawn(Some(2), tick)
    }
    /// The drawing of a frame, with the world's end after so many of its items.
    fn drawn(&mut self, world: Option<usize>, tick: u32) -> Option<Box<crate::play::fx::Fx>> {
        self.drawn_with(&["projectile screen 128 32 640 448 shot:base 0 0 0 - - -"], world, tick)
    }
    /// The same with other items after the terrain.
    fn drawn_with(&mut self, items: &[&str], world: Option<usize>, tick: u32) -> Option<Box<crate::play::fx::Fx>> {
        use crate::play::present::display::LiveOp;
        let h = self.m.store.data_mut();
        h.mem.w32(STATE + 4 * word::RECT as u32, 128);
        h.mem.w32(STATE + 4 * word::RECT as u32 + 4, 32);
        h.mem.w32(STATE + 4 * word::RECT as u32 + 8, 512);
        h.mem.w32(STATE + 4 * word::RECT as u32 + 12, 416);
        let d = &mut h.present.as_deref_mut().unwrap().disp;
        d.ensure();
        d.live = Some(["terrain screen 128 32 640 448 Nowhere 40 7"].iter().chain(items).map(|l| LiveOp::Line(l.to_string())).collect());
        // what the presentation asks before it draws
        let given = std::array::from_fn(|i| nano(h, NANO_FIRST + i as i32));
        let fx = &mut h.client.as_deref_mut().unwrap().fx;
        (fx.world, fx.nano) = (world, given);
        for layer in [1, 2] {
            draw_layer(&mut self.m.store, STATE, layer).unwrap();
        }
        let h = self.m.store.data_mut();
        let ops = h.present.as_deref_mut().unwrap().disp.live.take().unwrap();
        effects(h, &ops, tick)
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

#[test]
fn nano_particles_give_light_in_the_colours_they_are_given() {
    let _one = lock();
    let mut g = Game::new(&["local n = 0 Client.on('frame', function() n = n + 1 Draw.nano(n > 1 and {5} or nil) end) Client.on('draw', function() Fx.glow(1, 8) end)"]);
    let items = ["fill screen 200 100 202 102 161", "sprite screen 1 1 9 9 x 0", "fill screen 210 100 212 102 5"];
    let mut lit = |tick| {
        g.input(&[]);
        g.drawn_with(&items, Some(4), tick).unwrap().emissive
    };
    assert_eq!(lit(1), std::slice::from_ref(&(1..2)));
    assert_eq!(lit(2), std::slice::from_ref(&(3..4)));
}

#[test]
fn the_view_stands_still_under_the_mod_menu() {
    let _one = lock();
    let mut g = Game::new(&["Client.on('draw', function() Fx.shake(5, 0, 0) Fx.glow(1, 8) end)"]);
    assert_eq!(g.battle(1).unwrap().shake.x, 5.0);
    g.input(&[F10]);
    let fx = g.drawn(Some(2), 2).unwrap();
    assert!(fx.shake == Default::default() && fx.glow.is_some());
    g.input(&[[2, F10[1], 0], F10]);
    assert_eq!(g.drawn(Some(2), 3).unwrap().shake.x, 5.0);
}

#[test]
fn the_world_ends_before_the_world_layer() {
    let _one = lock();
    let mut g = Game::new(&["Client.on('drawground', function() Draw.fill(130, 40, 140, 50, 1) end) Client.on('drawworld', function() Draw.fill(130, 40, 140, 50, 2) end)"]);
    g.input(&[]);
    let d = &mut g.m.store.data_mut().present.as_deref_mut().unwrap().disp;
    d.ensure();
    d.live = Some(Vec::new());
    for layer in [3, 4] {
        draw_layer(&mut g.m.store, STATE, layer).unwrap();
    }
    assert_eq!((g.client().fx.world, g.client().fx.fog), (Some(1), Some(2)));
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
fn effects_are_the_frames_own_and_the_last_glow_and_water_hold() {
    let _one = lock();
    let mut g = Game::new(&[
        "local n = 0
         Client.on('frame', function() n = n + 1 end)
         Client.on('draw', function()
           if n == 2 then return end
           Draw.fill(130, 40, 132, 42, 164)
           Fx.light(200.5, 100, 40, 1, 0.5, 99, 25)
           Fx.ring(300, 200.25, 10, 4, 2)
           Fx.glow(1, 8)
           Fx.shake(-90, 2, 0.05)
           Fx.water{caustics = 0.5, surf = 1, reach = 40}
         end)",
        "Client.on('draw', function()
           Fx.wake(1, 2, 3, 4.5, 5, 6, 0.5, 2, 0, -1)
           Fx.water{caustics = 9}
           Fx.shake(-20, 1.5, 0.05)
         end)",
    ]);
    let fx = g.battle(45).unwrap();
    assert_eq!((fx.view, fx.camera, fx.terrain_end, fx.world_end), ([128, 32, 640, 448], (40, 7), 1, 2));
    // the script's own square is no nano particle: it comes after the world
    assert_eq!(fx.emissive, std::slice::from_ref(&(1..2)));
    use crate::play::fx::{Glow, Light, Ring, Wake, Water};
    assert_eq!(fx.lights, [Light { x: 200.5, y: 100.0, h: 25.0, radius: 40.0, rgb: [1.0, 0.5, 16.0] }]);
    assert_eq!(fx.rings, [Ring { x: 300.0, y: 200.25, radius: 10.0, width: 4.0, strength: 2.0 }]);
    assert_eq!(fx.wakes, [Wake { a: [1.0, 2.0], b: [3.0, 4.5], half: [5.0, 6.0], height: [0.5, 1.0], foam: [0.0, 0.0] }]);
    assert_eq!(fx.glow, Some(Glow { strength: 1.0, radius: 8.0 }));
    assert_eq!(fx.water, Some(Water { time: 1.5, caustics: 3.0, scale: 64.0, surf: 0.0, surf_reach: 96.0, shallows: 0.0 }));
    use crate::play::fx::Shake;
    assert_eq!(fx.shake, Shake { x: -96.0, y: 3.5, angle: 0.1 });
    // the square of the first mod is over the world, and nothing of the screen layer follows
    assert_eq!(fx.screen_start, 3);
    assert_eq!((fx.ground.width, fx.ground.depth, fx.ground.heights.len()), (64, 64, 4096));
    let next = g.battle(46).unwrap();
    assert!(next.lights.is_empty() && next.glow.is_none() && next.wakes.len() == 1);
    assert!(Arc::ptr_eq(&fx.ground, &next.ground));
    // a covered view has no world, and what was asked for then isn't kept
    g.input(&[]);
    assert!(g.drawn(None, 47).is_none());
    assert_eq!(g.battle(48).unwrap().wakes.len(), 1);
    assert!((0..2).all(|i| g.said(i).is_empty()), "{:?} {:?}", g.said(0), g.said(1));
}

#[test]
fn many_are_asked_for_in_one_call() {
    use crate::play::fx::{Mark, MarkKind, Puff, Shadows};
    let _one = lock();
    let mut g = Game::new(&["Client.on('draw', function()
           Fx.lights({200, 201.5, 7}, {100, 101, 7}, 40, 1, {0.5, 0.25}, 0, {9, 300}, 2)
           Fx.light(300, 200, 40, 1, 1, 1)
           Fx.lights({}, {}, 1, 1, 1, 1)
           Fx.wakes({1}, {2}, {3}, {4}, 5, 6, 0, 1, 0, 1)
           Fx.mark('foot', 1, 2, 3, 4, 5, 6, 0.5)
           Fx.puffs({10}, {11}, {12}, 13, 0.5, 1, 1, 1, {77.5})
           Fx.shadows(1, 4)
           Fx.shadows(0.5, 3, true)
           local xs = {} for i = 1, 4000 do xs[i] = i + 0.5 end
           Fx.marks('tread', xs, xs, xs, xs, xs, xs, 1)
           Fx.marks('wheel', xs, xs, xs, xs, xs, xs, xs)
           local function why(f, ...) return (select(2, pcall(f, ...)):gsub('^main.lua:%d+: ', '')) end
           local t = {why(Fx.marks, 'tank', xs), why(Fx.puffs, {1, 2}, {1}, 1, 1, 1, 1, 1, 1, 1),
             why(Fx.wakes, 1), why(Fx.lights, {1}, {0 / 0}, 1, 1, 1, 1), why(Fx.lights, {1}, 1, 1, 1, 1, 1, nil, 2), why(Fx.lights, {1}, {1, 'a'}, 1, 1, 1, 1), why(UI.select, {1.5})}
           error(table.concat(t, '; '), 0)
         end)"]);
    let h = g.m.store.data_mut();
    h.mem.w32(VIEW_BASE + PV::seaLevel as u32, 60);
    let fx = g.battle(1).unwrap();
    assert_eq!(fx.lights.iter().map(|l| [l.x, l.y, l.h, l.radius, l.rgb[1]]).collect::<Vec<_>>(), [[200.0, 100.0, 9.0, 40.0, 0.5], [201.5, 101.0, 300.0, 40.0, 0.25], [300.0, 200.0, 60.0, 40.0, 1.0]]);
    assert_eq!((fx.wakes[0].b, fx.wakes[0].half, fx.wakes[0].foam), ([3.0, 4.0], [5.0, 6.0], [0.0, 1.0]));
    assert_eq!(fx.marks.len(), 8001);
    assert_eq!(fx.marks[0], Mark { kind: MarkKind::Foot, a: [1.0, 2.0], b: [3.0, 4.0], half: 5.0, phase: 6.0, alpha: 0.5 });
    assert_eq!(fx.marks[4000], Mark { kind: MarkKind::Tread, a: [4000.5; 2], b: [4000.5; 2], half: 256.0, phase: 4000.5, alpha: 1.0 });
    assert_eq!(fx.marks[4001].kind, MarkKind::Wheel);
    assert_eq!(fx.puffs, [Puff { x: 10.0, y: 11.0, h: 12.0, radius: 13.0, alpha: 0.5, rgb: [1.0; 3], seed: 77.5 }]);
    assert_eq!(fx.shadows, Some(Shadows { strength: 0.5, softness: 3.0, lights: true }));
    assert_eq!(g.said(0), ["Fx.marks: a mark is a \"tread\", a \"wheel\", a \"foot\", a \"crater\", a \"scorch\" or \"oil\"; Fx.puffs: argument 2 is a shorter list than it should be; \
        Fx.wakes: argument 1 is not a list of numbers; Fx.lights: argument 2 has a number that is not finite; Fx.lights: argument 8 is more than the lists have; \
        bad argument #2 (a list of numbers is expected); UI.select: argument 1 is not a list of 32-bit integers"]);
}

#[test]
fn flares_shards_cases_and_craters_are_asked_for() {
    use crate::play::fx::{Case, Flare, Mark, MarkKind, Shard};
    let _one = lock();
    let mut g = Game::new(&["Client.on('draw', function()
           Fx.flare(200, 100, 2000, 2, 1, 0.5, 0.25)
           Fx.shard(1, 2, 3, 4, 5, 6, 7, 1, 0.5, 0.25, 2)
           Fx.shards({10, 11}, 2, {30, 31.5}, 4, 5, 6, 7, 1, 1, 1, 0)
           Fx.case(1, 2, 3, 4, 5, 1, 0.5, 0.25, 2, 3)
           Fx.cases({12, 13}, 2, 3, 4, 5, 1, 1, 1, {0, 0.25}, 0.5)
           Fx.mark('crater', 50, 60, nil, nil, 30, nil, 0.5)
           Fx.marks('crater', {51, 52}, 61, nil, nil, 30, 0, 1)
         end)",
         "Client.on('draw', function() for i = 1, 64 do Fx.flare(i, 0, 1, 1, 1, 1, 1) end end)"]);
    let fx = g.battle(1).unwrap();
    assert_eq!(fx.flares[0], Flare { x: 200.0, y: 100.0, size: 1024.0, strength: 2.0, rgb: [1.0, 0.5, 0.25] });
    assert_eq!((fx.flares.len(), g.said(1)), (64, Vec::<String>::new()));
    assert_eq!(fx.shards[0], Shard { x: 1.0, y: 2.0, h: 3.0, size: 4.0, turn: [5.0, 6.0, 7.0], rgb: [1.0, 0.5, 0.25], heat: 1.0 });
    assert_eq!(fx.cases[0], Case { x: 1.0, y: 2.0, h: 3.0, length: 4.0, angle: 5.0, rgb: [1.0, 0.5, 0.25], thick: 1.0, alpha: 1.0 });
    assert_eq!(fx.cases[1..].iter().map(|c| (c.x, c.thick, c.alpha)).collect::<Vec<_>>(), [(12.0, 0.05, 0.5), (13.0, 0.25, 0.5)]);
    assert_eq!(fx.shards[1..3].iter().map(|s| (s.x, s.h)).collect::<Vec<_>>(), [(10.0, 30.0), (11.0, 31.5)]);
    let crater = |x: f32, y: f32, alpha: f32| Mark { kind: MarkKind::Crater, a: [x, y], b: [x, y], half: 30.0, phase: 0.0, alpha };
    assert_eq!(fx.marks, [crater(50.0, 60.0, 0.5), crater(51.0, 61.0, 1.0), crater(52.0, 61.0, 1.0)]);
}

#[test]
fn a_topple_names_the_items_of_its_feature() {
    use crate::play::fx::Topple;
    use crate::play::view::layout::ViewFeature as F;
    let _one = lock();
    let mut g = Game::new(&["Client.on('draw', function()
           Fx.topple(10, 8, 9, 0, 0)
           Fx.topples({10, 11, 12, 30}, 8, {1, 1.5, 1, 1}, 0.5, 0)
           Fx.lift(2, 100)
           Fx.lift(77, 100)
         end)"]);
    let h = g.m.store.data_mut();
    const FEATURES: u32 = 0x40_0000;
    h.gw32(L::Game::features, FEATURES);
    h.gw32(L::Game::featureCount, 1);
    let d = h.blk(FEATURES);
    h.mem.w16(d + L::Feature::footprintX, 1);
    h.mem.w16(d + L::Feature::footprintZ, 1);
    // the second type of a file has no name of it in the table
    h.mem.write(d + L::Feature::filename, b"REUSE\0");
    h.mem.write(d + L::Feature::name, b"Tree1\0");
    h.client.as_deref_mut().unwrap().feature_files = Some([(b"tree1".to_vec(), FeatureFile { category: b"trees".to_vec(), pictures: b"Green Trees".to_vec() })].into());
    h.mem.w32(VIEW_BASE + PV::featureCount as u32, 3);
    // a tree, a wreck, and a tree that the view doesn't show
    for (i, (cx, model, spot, drawn)) in (0u32..).zip([(10u16, 0u8, 0u16, 1u8), (11, 1, 0x800 | 5, 1), (12, 0, 0, 0)]) {
        let r = VIEW_BASE + PV::features as u32 + F::SIZE as u32 * i;
        h.mem.w16(r + F::cellX as u32, cx);
        h.mem.w16(r + F::cellZ as u32, 8);
        h.mem.w16(r + F::spot as u32, spot);
        h.mem.w8(r + F::model as u32, model);
        h.mem.w8(r + F::drawn as u32, drawn);
    }
    let items = [
        "sprite_blend screen 250 150 262 165 anims/green%20trees.gaf:shad:0 256 161",
        "sprite screen 250 150 262 165 anims/fx.gaf:Explode3:0 256 161",
        "sprite screen 250 150 262 165 anims/green%20trees.gaf:tree1:0 256 161",
        "sprite screen 288 150 298 165 anims/green%20trees.gaf:tree1:0 288 161",
        "model screen 270 150 290 165 wreck wreck 272 161 0 0 0 0 0 0 1 00000000 0 bf4ccccd,3f800000,3e800000 f5 k stz -",
        "model screen 270 150 290 165 armpw armpw 272 161 0 0 0 0 0 0 1 00000000 0 bf4ccccd,3f800000,3e800000 2 k tu -",
    ];
    g.input(&[]);
    let fx = g.drawn_with(&items, Some(7), 1).unwrap();
    let t = |cx, angle| Topple { cx, cz: 8, angle, heading: 0.5, burnt: 0.0 };
    assert_eq!(fx.toppled, [t(10, 1.0), t(11, 1.5)]);
    assert_eq!(fx.topple_ops, [(1, 0), (3, 0), (5, 1)]);
    assert_eq!((fx.lifts.len(), fx.lifts[0].unit, fx.lifts[0].up, fx.lift_ops.as_slice()), (1, 2, 100.0, [(6, 0)].as_slice()));
}

#[test]
fn a_unit_that_is_gone_from_sight_died_only_with_an_explosion_of_its_own() {
    use crate::play::view::layout::ViewDebris as D;
    let _one = lock();
    let script = "Client.on('frame', function()
        local d, t = View.deaths({'id', 'type', 'owner', 'x', 'y', 'z'}), {}
        for i = 1, d.n do t[i] = table.concat({d.id[i], d.type[i], d.owner[i], d.x[i], d.y[i], d.z[i]}, ',') end
        error('[' .. table.concat(t, ' ') .. ']', 0)
    end)";
    const DEFS: u32 = 0x40_0000;
    const SEQUENCE: u32 = 0x42_0000;
    // the units of the view by number and place, and an explosion's weapon and place
    type Tick<'a> = (u32, &'a [(u16, u32)], Option<(u16, u32)>);
    let told = |ticks: &[Tick]| -> Vec<String> {
        let mut g = Game::new(&[script]);
        let h = g.m.store.data_mut();
        half_in_sight(h);
        h.gw32(L::Game::defs, DEFS);
        let weapon = |k: u32| L::Game::weapons + L::WeaponDef::SIZE * k;
        let game = h.game;
        for k in [3u32, 4] {
            h.mem.w32(game + weapon(k) + L::WeaponDef::explosionSeq, h.blk(SEQUENCE + 256 * k));
        }
        let own = h.off(game + weapon(3));
        h.mem.w32(h.blk(DEFS) + L::UnitDef::SIZE * 2 + L::UnitDef::explodeas, own);
        ticks
            .iter()
            .map(|(tick, units, blast)| {
                let h = g.m.store.data_mut();
                h.mem.w32(VIEW_BASE + PV::tick as u32, *tick);
                h.mem.w32(VIEW_BASE + PV::unitCount as u32, units.len() as u32);
                for (i, (id, x)) in (0u32..).zip(*units) {
                    let u = VIEW_BASE + PV::units as u32 + ViewUnit::SIZE as u32 * i;
                    h.mem.w16(u + ViewUnit::id as u32, *id);
                    h.mem.w16(u + ViewUnit::unitDefIndex as u32, 2);
                    h.mem.w8(u + ViewUnit::owner as u32, 1);
                    h.mem.w8(u + ViewUnit::relation as u32, 0);
                    h.mem.w32(u + ViewUnit::x as u32, x << 16);
                }
                h.mem.w32(VIEW_BASE + PV::debrisCount as u32, blast.is_some() as u32);
                if let Some((weapon, x)) = blast {
                    let r = VIEW_BASE + PV::debris as u32;
                    h.mem.w16(r + D::sprite as u32, 10 + 2 * weapon);
                    h.mem.w32(r + D::x as u32, x << 16);
                }
                if let Some(m) = g.client().mods.first_mut() {
                    m.said.clear();
                    m.errors = 0;
                }
                g.input(&[]);
                g.said(0).remove(0)
            })
            .collect()
    };
    let start: Tick = (1, &[(5, 100), (6, 300)], None);
    let same: Tick = (2, &[(5, 100), (6, 300)], None);
    // it blows up, and the tick's next frame doesn't tell it again
    assert_eq!(told(&[start, same, (3, &[(6, 300)], Some((3, 104))), (3, &[(6, 300)], Some((3, 104)))]), ["[]", "[]", "[5,2,1,100,0,0]", "[]"]);
    // it hides or is loaded; another weapon's shot goes off by it; its own kind's explosion is far away; it left the sight
    assert_eq!(told(&[start, same, (3, &[(6, 300)], None)])[2], "[]");
    assert_eq!(told(&[start, same, (3, &[(6, 300)], Some((4, 104)))])[2], "[]");
    assert_eq!(told(&[start, same, (3, &[(6, 300)], Some((3, 400)))])[2], "[]");
    assert_eq!(told(&[(1, &[(5, 600)], None), (2, &[(5, 600)], None), (3, &[], Some((3, 600)))])[2], "[]");
}

#[test]
fn a_crisp_picture_is_asked_for_in_each_frame() {
    let _one = lock();
    let mut g = Game::new(&["local n = 0 Client.on('draw', function() n = n + 1 if n == 2 then error('no') end Fx.crisp(n ~= 3) end)", "Client.on('draw', function() Fx.glow(1, 1) end)"]);
    assert_eq!([1, 2, 3, 4].map(|t| g.battle(t).unwrap().crisp), [true, false, false, true]);
}

#[test]
fn a_panel_of_the_screen_layer_has_the_pointer_and_does_not_shake() {
    let _one = lock();
    // a panel at (200, 200) with a slider: a press on it, the moves while the button is held, and the release are the mod's
    let mut g = Game::new(&["local held, at = false, 0
        Client.on('input', function(e)
          if e.type == 'down' and e.button == 1 and e.x >= 200 and e.x < 300 and e.y >= 200 and e.y < 220 then held = true end
          if held and (e.type == 'move' or e.type == 'down') then at = e.x end
          if e.type == 'up' then held = false end
          return held or e.key == 120
        end)
        Client.on('draw', function() Fx.shake(1, 0, 0) end)
        Client.on('drawscreen', function() Draw.fill(200, 200, 300, 220, 5) Draw.fill(at, 200, at + 4, 220, 9) end)"]);
    let fx = g.battle(1).unwrap();
    assert_eq!((fx.world_end, fx.screen_start), (2, 2));
    // the press doesn't reach the game, so it starts no selection box; the moves do, and move the pointer alone
    assert_eq!(g.input(&[[4, 210, 205], [5, 210, 205], [4, 400, 600], [6, 400, 600], [1, 120, 0], [5, 50, 50]]), [[4, 210, 205], [4, 400, 600], [5, 50, 50]]);
}

#[test]
fn a_mod_keeps_no_text_in_a_run_without_a_player() {
    let _one = lock();
    let mut g = Game::new(&["Client.on('frame', function() error(tostring(Client.save('x')) .. tostring(Client.saved()), 0) end)"]);
    g.input(&[]);
    assert_eq!(g.said(0), ["falsenil"]);
}

#[test]
fn a_frame_without_effects_has_none() {
    let _one = lock();
    let mut g = Game::new(&["Client.on('draw', function() Draw.fill(130, 40, 140, 50, 5) pcall(Fx.light, 0 / 0, 0, 1, 1, 1, 1) end)"]);
    assert!(g.battle(1).is_none());
}

#[test]
fn effects_are_asked_for_in_draw_only_and_have_limits() {
    let _one = lock();
    let mut g = Game::new(&[
        "Client.on('frame', function() Fx.glow(1, 1) end) Client.on('drawscreen', function() Fx.glow(1, 1) end)",
        "Client.on('draw', function() for i = 1, 1000 do Fx.light(i, 0, 1, 1, 1, 1) end end)",
        "Client.on('draw', function() for i = 1, 1000 do Fx.light(i, 0, 1, 1, 1, 1) end end)",
        "Client.on('draw', function() for i = 1, 65 do Fx.ring(i, 0, 1, 1, 1) end end)",
        "Client.on('draw', function()
           local function why(f, ...) return select(2, pcall(f, ...)) end
           error(table.concat({why(Fx.light, 'a'), why(Fx.light, 1, math.huge), why(Fx.water, 1), why(Fx.water, {wet = 1}), why(Fx.water, {surf = 'x'}), why(Fx.water, {5})}, '; '), 0)
         end)",
    ]);
    let fx = g.battle(1).unwrap();
    assert_eq!((fx.lights.len(), fx.rings.len(), fx.glow), (1024, 64, None));
    assert_eq!(g.said(0), ["main.lua:1: Fx.glow: only a \"draw\" callback can ask for effects"]);
    assert_eq!(g.client().mods[0].errors, 2);
    // too many are left out without a word, and two mods have as many each
    assert!((1..4).all(|i| g.said(i).is_empty()));
    assert_eq!((fx.lights[511].x, fx.lights[512].x, fx.lights[1023].x, fx.rings[63].x), (512.0, 1.0, 512.0, 64.0));
    assert_eq!(g.said(4), ["Fx.light: argument 1 is not a finite number; Fx.light: argument 2 is not a finite number; Fx.water: argument 1 is not a table; Fx.water: no field wet; Fx.water: surf is not a finite number; bad argument #1 (a table of at most 16 named values is expected)"]);
}

#[test]
fn a_mod_with_too_many_effects_takes_none_of_anothers() {
    let _one = lock();
    let many = "Client.on('draw', function() for i = 1, 64 do Fx.ring(i, 0, 1, 1, 1) end end)";
    let one = "Client.on('draw', function() Fx.ring(1000, 0, 1, 1, 1) end)";
    for (scripts, at) in [([many, one], 63), ([one, many], 0)] {
        let mut g = Game::new(&scripts);
        // more frames than errors drop a mod
        for tick in 1..=40 {
            let fx = g.battle(tick).unwrap();
            assert_eq!((fx.rings.len(), fx.rings[at].x), (64, 1000.0));
            assert_eq!(fx.rings.iter().filter(|r| r.x < 1000.0).map(|r| r.x as i32).collect::<Vec<_>>(), (1..64).collect::<Vec<_>>());
        }
        assert!((0..2).all(|i| g.runs(i) && g.client().mods[i].errors == 0 && g.said(i).is_empty()));
    }
}

#[test]
fn a_mod_alone_has_all_a_frame_holds_and_no_error_past_it() {
    let _one = lock();
    let mut g = Game::new(&["local xs = {} for i = 1, 3000 do xs[i] = i end
         Client.on('draw', function()
           Fx.puffs(xs, 1, 1, 1, 1, 1, 1, 1, 0)
           Fx.puffs({5000}, 1, 1, 1, 1, 1, 1, 1, 0)
           for i = 1, 70 do Fx.ring(i, 0, 1, 1, 1) end
           Fx.lights(xs, 1, 1, 1, 1, 1)
           Fx.light(1, 1, 1, 1, 1, 1)
         end)
         Client.on('draw2', function() Fx.ring(1000, 0, 1, 1, 1) Fx.flare(7, 1, 1, 1, 1, 1, 1) end)"]);
    for tick in 1..=40 {
        let fx = g.battle(tick).unwrap();
        assert_eq!((fx.puffs.len(), fx.rings.len(), fx.lights.len(), fx.flares.len()), (2048, 64, 1024, 1));
        assert_eq!((fx.puffs[2047].x, fx.rings[63].x, fx.lights[1023].x), (2048.0, 64.0, 1024.0));
    }
    assert!(g.runs(0) && g.client().mods[0].errors == 0, "{:?}", g.said(0));
}

#[test]
fn what_a_mod_does_not_need_of_its_share_goes_to_the_others() {
    let _one = lock();
    let rings = |n: i32, from: i32| format!("Client.on('draw', function() for i = 1, {n} do Fx.ring({from} + i, 0, 1, 1, 1) end end)");
    let mut g = Game::new(&[&rings(60, 0), &rings(4, 100), &rings(50, 200)]);
    let fx = g.battle(1).unwrap();
    let of = |from: i32| fx.rings.iter().map(|r| r.x as i32 - from).filter(|x| (1..100).contains(x)).collect::<Vec<_>>();
    assert_eq!((of(0), of(100), of(200)), ((1..=30).collect(), (1..=4).collect(), (1..=30).collect()));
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
fn haze_trails_wind_and_grades_are_asked_for() {
    use crate::play::fx::{Grade, Gust, Haze, Mark, MarkKind, Trail, Wind};
    let _one = lock();
    let mut g = Game::new(&["Client.on('draw', function()
           Fx.haze(1, 2, 3, 4000, 5)
           Fx.hazes({10, 11}, 2, 3, 4, 99)
           Fx.trail(1, 2, 3, 4, 5, 6, 7, 8, 0.25, 2, 1, 0.5, 3)
           Fx.trails({1, 2, 3}, 2, 3, 4, 5, 6, 7, 8, 0, 1, 1, {0.25, 0.5, 1}, 3, 2)
           Fx.wind(1, 2) Fx.wind(0.5, 3)
           Fx.gust(1, 2, 3, 4, 5)
           Fx.mark('scorch', 50, 60, nil, nil, 30, nil, 0.5)
           Fx.marks('oil', {51}, 61, nil, nil, 30, nil, 1)
           Fx.grade{hue = 0.5, saturation = 0.5, flash = {1, 0, 0, 0.5}}
         end)
         Client.on('draw2', function()
           Fx.grade{hue = 0.25, contrast = 2, saturation = 0.5, flash = {0, 9, 0, 0.5}}
           local function why(f, ...) return select(2, pcall(f, ...)) end
           error(table.concat({why(Fx.grade, {flash = {1, 2}}), why(Fx.grade, {flash = 1}), why(Fx.grade, {flash = {1, 2, 3, 0 / 0}}), why(Fx.grade, {hue = {1}}), why(Fx.grade, {flash = {1, 2, 3, 4, 5}}), why(Fx.grade, {tint = 1}),
             why(Fx.trail, 1, 2, 3, 4, 5, 6, 7, 8, 1, 1, 1, 1)}, '; '), 0)
         end)"]);
    let fx = g.battle(45).unwrap();
    let haze = |x, radius, strength| Haze { x, y: 2.0, h: 3.0, radius, strength };
    assert_eq!(fx.hazes, [haze(1.0, 1024.0, 5.0), haze(10.0, 4.0, 32.0), haze(11.0, 4.0, 32.0)]);
    let trail = |x, alpha, green| Trail { a: [x, 2.0], b: [3.0, 4.0], half: [5.0, 6.0], height: [7.0, 8.0], alpha, rgb: [1.0, green, 3.0] };
    assert_eq!(fx.trails, [trail(1.0, [0.25, 1.0], 0.5), trail(1.0, [0.0, 1.0], 0.25), trail(2.0, [0.0, 1.0], 0.5)]);
    assert_eq!((fx.time, fx.wind), (1.5, Some(Wind { time: 1.5, strength: 0.5, heading: 3.0 })));
    assert_eq!(fx.gusts, [Gust { x: 1.0, y: 2.0, radius: 3.0, width: 4.0, strength: 4.0 }]);
    let stain = |kind, x, y, alpha| Mark { kind, a: [x, y], b: [x, y], half: 30.0, phase: 0.0, alpha };
    assert_eq!(fx.marks, [stain(MarkKind::Scorch, 50.0, 60.0, 0.5), stain(MarkKind::Oil, 51.0, 61.0, 1.0)]);
    let Some(Grade { hue, saturation, contrast, flash }) = fx.grade else { panic!("no grade") };
    assert_eq!((hue, saturation, contrast, flash[2], flash[3]), (0.75, 0.25, 2.0, 0.0, 0.75));
    assert!((flash[0] - 1.0 / 3.0).abs() < 1e-6 && (flash[1] - 8.0 / 3.0).abs() < 1e-6, "{flash:?}");
    let four = "Fx.grade: flash is not a list of 4 finite numbers";
    assert_eq!(g.said(0), [format!("{four}; {four}; {four}; Fx.grade: hue is not a finite number; {four}; Fx.grade: no field tint; Fx.trail: argument 13 is not a finite number")]);
}

#[test]
fn the_second_callbacks_have_a_budget_of_their_own() {
    let _one = lock();
    let mut g = Game::new(&["local order = ''
        local function spin(n) for i = 1, n do end end
        Client.on('frame2', function() order = order .. 'F' spin(200000) end)
        Client.on('frame', function() order = 'f' spin(200000) end)
        Client.on('draw2', function() Fx.glow(1, 1) order = order .. 'D' error(order, 0) end)
        Client.on('draw', function() order = order .. 'd' while true do end end)"]);
    let fx = g.battle(1).unwrap();
    assert!(fx.glow.is_some());
    let said = g.said(0);
    assert_eq!(said.len(), 2, "{said:?}");
    assert!(said.contains(&"fFdD".to_string()), "{said:?}");
}

#[test]
fn plants_sway_and_units_under_construction_are_told() {
    use crate::play::view::layout::ViewFeature as F;
    let _one = lock();
    let mut g = Game::new(&["Client.on('draw', function()
           Fx.gust(250, 161, 6, 40, 1)
           Fx.topple(12, 8, 1, 0, 0)
           Fx.build(2, 1, 1, 1, 1) Fx.build(2, 2, 1, 1, 1) Fx.build(3, 1, 1, 1, 1) Fx.build(9, 1, 1, 1, 1)
         end)", "Client.on('draw', function() local u = View.units{'built', 'flying'} error(u.built[2] .. ' ' .. u.built[3] .. ' ' .. tostring(u.flying[2]) .. ' ' .. tostring(u.flying[3]), 0) end)"]);
    let h = g.m.store.data_mut();
    const FEATURES: u32 = 0x40_0000;
    h.gw32(L::Game::features, FEATURES);
    h.gw32(L::Game::featureCount, 2);
    let d = h.blk(FEATURES);
    for (i, name) in [(0, b"Tree1\0"), (1, b"Rock1\0")] {
        let d = d + L::Feature::SIZE * i;
        h.mem.w16(d + L::Feature::footprintX, 1);
        h.mem.w16(d + L::Feature::footprintZ, 1);
        h.mem.w8(d + L::Feature::height, 40);
        h.mem.write(d + L::Feature::name, name);
    }
    let file = |category: &[u8]| FeatureFile { category: category.to_vec(), pictures: b"green".to_vec() };
    h.client.as_deref_mut().unwrap().feature_files = Some([(b"tree1".to_vec(), file(b"trees")), (b"rock1".to_vec(), file(b"rocks"))].into());
    h.mem.w32(VIEW_BASE + PV::featureCount as u32, 3);
    // a tree, a rock and a tree that falls
    for (i, (cx, ty)) in (0u32..).zip([(10u16, 0u16), (11, 1), (12, 0)]) {
        let r = VIEW_BASE + PV::features as u32 + F::SIZE as u32 * i;
        h.mem.w16(r + F::cellX as u32, cx);
        h.mem.w16(r + F::cellZ as u32, 8);
        h.mem.w16(r + F::featureIndex as u32, ty);
        h.mem.w8(r + F::drawn as u32, 1);
    }
    let unit = |i: usize| VIEW_BASE + (PV::units + ViewUnit::SIZE * i) as u32;
    h.mem.w32(unit(1) + ViewUnit::buildLeft as u32, 0.25f32.to_bits());
    h.mem.w32(unit(2) + ViewUnit::flags as u32, 2);
    let items = [
        "sprite_blend screen 250 150 262 165 anims/green.gaf:shad:0 256 161",
        "sprite screen 250 150 262 165 anims/green.gaf:tree1:0 256 161",
        "sprite screen 250 150 262 165 anims/green.gaf:rock1:0 272 161",
        "sprite screen 250 150 262 165 anims/green.gaf:tree1:0 288 161",
        "model screen 270 150 290 165 armpw armpw 272 161 0 0 0 0 0 0 1 00000000 0 bf4ccccd,3f800000,3e800000 2 k tu -",
        "model screen 270 150 290 165 armpw armpw 272 161 0 0 0 0 0 0 1 00000000 0 bf4ccccd,3f800000,3e800000 3 k tu -",
    ];
    g.input(&[]);
    // one that another carries, as a factory does
    let mut held = items;
    let cargo = items[4].replace("model ", "cargo ");
    (held[4], held[5]) = (items[5], &cargo);
    assert_eq!(g.drawn_with(&held, Some(7), 1).unwrap().build_ops, [(6, 0)]);
    g.input(&[]);
    let fx = g.drawn_with(&items, Some(7), 1).unwrap();
    // the gust's middle is 6 pixels to the west, so the tree is at its strongest
    assert_eq!(fx.sway_ops, [(2, 20.0)]);
    assert_eq!(fx.topple_ops, [(4, 0)]);
    assert_eq!(fx.builds.iter().map(|b| (b.unit, b.progress, b.strength)).collect::<Vec<_>>(), [(2, 0.75, 2.0)]);
    assert_eq!(fx.build_ops, [(5, 0)]);
    assert_eq!(g.said(1), ["750 1000 false true"]);
}

/// The hits and deaths told in each tick. A tick: the enemy units (number, place, health, damage timer), the shots (owner, place), and
/// whether the shots' explosion is there, or that of a unit's end, and where.
type Fight<'a> = (u32, &'a [(u16, u32, u16, u8)], &'a [(u8, u32)], Option<(u16, u32)>);

fn fought(ticks: &[Fight], hidden: bool) -> Vec<String> {
    use crate::play::view::layout::{ViewDebris as D, ViewProjectile as P};
    const DEFS: u32 = 0x40_0000;
    const SEQUENCE: u32 = 0x42_0000;
    let mut g = Game::new(&["Client.on('frame', function()
        local h, t = View.hits({'x', 'target', 'type', 'weapon', 'damage', 'kill'}), {}
        for i = 1, h.n do t[#t + 1] = table.concat({h.x[i], h.target[i], h.type[i], h.weapon[i], h.damage[i], tostring(h.kill[i])}, ',') end
        local d = View.deaths({'id', 'byMe'})
        for i = 1, d.n do t[#t + 1] = d.id[i] .. tostring(d.byMe[i]) end
        error('[' .. table.concat(t, ' ') .. ']', 0)
    end)"]);
    let h = g.m.store.data_mut();
    half_in_sight(h);
    h.gw32(L::Game::defs, DEFS);
    h.gw32(L::Game::unitDefCount, 3);
    let game = h.game;
    let weapon = |k: u32| game + L::Game::weapons + L::WeaponDef::SIZE * k;
    for k in [3u32, 4] {
        h.mem.w32(weapon(k) + L::WeaponDef::explosionSeq, h.blk(SEQUENCE + 256 * k));
    }
    let def = h.blk(DEFS) + L::UnitDef::SIZE * 2;
    h.mem.w32(def + L::UnitDef::explodeas, h.off(weapon(3)));
    h.mem.w32(def + L::UnitDef::flags1, (hidden as u32) << 14);
    h.mem.w16(def + L::UnitDef::footprintx, 2);
    h.mem.w16(def + L::UnitDef::footprintz, 2);
    ticks
        .iter()
        .map(|(tick, units, shots, blast)| {
            let h = g.m.store.data_mut();
            h.mem.w32(VIEW_BASE + PV::tick as u32, *tick);
            h.mem.w32(VIEW_BASE + PV::unitCount as u32, units.len() as u32);
            for (i, (id, x, health, damaged)) in (0u32..).zip(*units) {
                let u = VIEW_BASE + PV::units as u32 + ViewUnit::SIZE as u32 * i;
                h.mem.w16(u + ViewUnit::id as u32, *id);
                h.mem.w16(u + ViewUnit::unitDefIndex as u32, 2);
                h.mem.w8(u + ViewUnit::owner as u32, 1);
                h.mem.w8(u + ViewUnit::relation as u32, 0);
                h.mem.w16(u + ViewUnit::health as u32, *health);
                h.mem.w8(u + ViewUnit::recentlyDamaged as u32, *damaged);
                h.mem.w32(u + ViewUnit::x as u32, x << 16);
            }
            h.mem.w32(VIEW_BASE + PV::projectileCount as u32, shots.len() as u32);
            for (i, (owner, x)) in (0u32..).zip(*shots) {
                let r = VIEW_BASE + PV::projectiles as u32 + P::SIZE as u32 * i;
                h.mem.w16(r + P::weaponIndex as u32, 4);
                h.mem.w8(r + P::owner as u32, *owner);
                h.mem.w32(r + P::x as u32, x << 16);
                h.mem.w32(r + P::startX as u32, 0);
            }
            h.mem.w32(VIEW_BASE + PV::debrisCount as u32, blast.is_some() as u32);
            if let Some((weapon, x)) = blast {
                let r = VIEW_BASE + PV::debris as u32;
                h.mem.w16(r + D::sprite as u32, 10 + 2 * weapon);
                h.mem.w32(r + D::x as u32, x << 16);
            }
            if let Some(m) = g.client().mods.first_mut() {
                m.said.clear();
                m.errors = 0;
            }
            g.input(&[]);
            g.said(0).remove(0)
        })
        .collect()
}

#[test]
fn a_hit_is_an_own_shot_that_ends_at_an_enemy_damaged_then() {
    let _one = lock();
    let start: Fight = (1, &[(5, 200, 100, 0), (6, 300, 100, 0)], &[(0, 160)], None);
    let flies: Fight = (2, &[(5, 200, 100, 0), (6, 300, 100, 0)], &[(0, 180)], None);
    let lands: Fight = (3, &[(5, 200, 70, 240), (6, 300, 100, 0)], &[], Some((4, 195)));
    // it lands, and is told once; the unit blows up later, of whatever
    let later: Fight = (13, &[(6, 300, 100, 0)], &[], Some((3, 200)));
    assert_eq!(fought(&[start, flies, lands, lands, later], false), ["[]", "[]", "[195,5,2,4,30,false]", "[]", "[5true]"]);
    // much later it is no longer the player's
    assert_eq!(fought(&[start, flies, lands, (90, lands.1, &[], None), (91, later.1, &[], later.3)], false)[4], "[5false]");
    // the shot's own end is the unit's, whose explosion the view has too
    assert_eq!(fought(&[start, flies, (3, later.1, &[], Some((3, 200)))], false)[2], "[200,5,2,4,100,true 5true]");
    // a type that keeps its health to itself; one hit while the timer still runs from another
    assert_eq!(fought(&[start, flies, lands], true)[2], "[195,5,2,4,0,false]");
    assert_eq!(fought(&[start, (2, &[(5, 200, 70, 200), (6, 300, 100, 0)], flies.2, None), (3, &[(5, 200, 60, 199), (6, 300, 100, 0)], &[], None)], false)[2], "[]");
    // another player's shot; a miss; a unit that is damaged elsewhere; a shot that flies on
    assert_eq!(fought(&[(1, start.1, &[(1, 160)], None), (2, flies.1, &[(1, 180)], None), lands], false)[2], "[]");
    assert_eq!(fought(&[start, flies, (3, flies.1, &[], Some((4, 195)))], false)[2], "[]");
    assert_eq!(fought(&[start, flies, (3, &[(5, 200, 100, 0), (6, 300, 80, 240)], &[], Some((4, 195)))], false)[2], "[]");
    assert_eq!(fought(&[start, flies, (3, lands.1, &[(0, 200)], None)], false)[2], "[]");
    // the health runs out, and the wreck blows up some ticks later: one kill
    let dying: Fight = (3, &[(5, 200, 65500, 240), (6, 300, 100, 0)], &[], Some((4, 195)));
    assert_eq!(fought(&[start, flies, dying, later], false)[2..], ["[195,5,2,4,100,true]", "[5true]"]);
    // two that land together share the damage
    assert_eq!(fought(&[(1, start.1, &[(0, 160), (0, 150)], None), (2, flies.1, &[(0, 180), (0, 190)], None), (3, &[(5, 200, 95, 240)], &[], None)], false)[2], "[200,5,2,4,3,false 200,5,2,4,2,false]");
    assert_eq!(fought(&[(1, start.1, &[(0, 160), (0, 150)], None), (2, flies.1, &[(0, 180), (0, 190)], None), (3, &[(5, 200, 0, 240)], &[], None)], false)[2], "[200,5,2,4,50,false 200,5,2,4,50,true]");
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
    let pcm = Arc::new(crate::play::fx::Pcm { rate: 22050, channels: 1, data: vec![1] });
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
         Client.on('frame2', function()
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
    g.input(&[]);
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
         Client.on('draw', function() error('still here', 0) end)",
    ]);
    g.battle(1);
    assert_eq!(g.said(0), ["false C stack overflow; false C stack overflow; false C stack overflow; false not enough memory; false not enough memory; false second; bfirst,afirst; true nil; 7; \
        true after; true true; true nil; [string \"x = = 1\"]:1: unexpected symbol near '='; true 2200; 100"]);
    let mut said = g.said(1);
    said.sort();
    assert_eq!(said, ["instruction limit reached", "still here"]);
}
