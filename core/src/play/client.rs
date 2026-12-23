//! The client Lua runtime's host side (`specs/client-lua.md`): the import group `client`, which only the presentation's mods builds
//! import, and behind it the running mods, their callbacks, and the queue of actions. The API a script sees is `api.rs`'s and
//! `draw.rs`'s; the Lua module's instances are `lua.rs`'s. Nothing here writes the shared memory but the state record's buffer, the
//! input array and the records the group's calls are given.
use super::host::{Host, VIEW_BASE};
use super::layout_gen as L;
use super::client_kind::{MIDDLE_DOWN, MIDDLE_UP, WHEEL};
use super::machine::{ai32, au32, host, invoke_raw, ret_i32, Native};
use super::mem::Mem;
use super::present::set_fuel;
use super::routes::Module;
use super::view::layout::PlayerView as PV;
use crate::mods::session::{self, ScriptMod};
use crate::wasm::{AsContextMut, Engine, Error, Extern, Func, Store, Val};
use lua::{Arg, Enc, Failed, Inst};
use files::gaf::{GafLimits, GafSource};
use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::Arc;
use std::time::Instant;

mod api;
mod deaths;
mod draw;
mod fx;
mod hits;
mod lua;
mod menu;
mod moved;
mod saves;
mod sounds;
#[cfg(test)]
mod test;

const LIMIT_LOAD: u32 = 10000;
const LIMIT_CALL: u32 = 1000;
const LIMIT_FRAME: u32 = 6000;
const MAX_ERRORS: u32 = 20;
/// The traps of a mod in a match after which the mod menu can't start it again: each costs an instance's memory for good.
const MAX_TRAPS: u32 = 8;
const MAX_COMMANDS: u32 = 512;
const MAX_ACTIONS: usize = 1024;
/// The words of all queued actions: each unit of a selection costs the presentation a look through the view.
const MAX_ACTION_WORDS: usize = 65536;
/// The site heights that are kept.
const MAX_HEIGHTS: usize = 65536;

/// The callbacks, by their numbers in client.c's `events`.
const INPUT: u32 = 0;
const FRAME: u32 = 1;
const DRAW: u32 = 2;
const DRAWSCREEN: u32 = 3;
const SITE: u32 = 4;
const POINT: u32 = 5;
const COUNT: u32 = 6;
const DRAWGROUND: u32 = 7;
const DRAWWORLD: u32 = 8;
const SELECTION: u32 = 9;
const FRAME2: u32 = 10;
const DRAW2: u32 = 11;
/// The first of the nano particles' own colours (`specs/presentation-battle.md`, 4.D.4.5).
const NANO_FIRST: i32 = 161;

/// The state record's words, by offset / 4 (`specs/client-lua.md`, section 2).
mod word {
    pub const FLAGS: usize = 1;
    pub const MODIFIERS: usize = 2;
    pub const POINTER: usize = 3;
    pub const BUTTONS: usize = 5;
    pub const SCREEN: usize = 6;
    pub const RECT: usize = 8;
    pub const SCROLL: usize = 12;
    pub const MODE: usize = 14;
    pub const BUILD_TYPE: usize = 15;
    pub const HOVER: usize = 16;
    pub const HOVER_FEATURE: usize = 17;
    pub const GROUND: usize = 18;
    pub const GROUND_VALID: usize = 21;
    pub const MINIMAP: usize = 22;
    pub const SITE: usize = 26;
    pub const SITE_VALID: usize = 29;
    pub const SELECTION: usize = 30;
    pub const BUFFER: usize = 32;
    pub const BOX: usize = 34;
    pub const SCALE: usize = 38;
    pub const ZOOM: usize = 39;
    pub const SCREEN_POINTER: usize = 40;
}
/// The actions of the two scales.
const SCALE: i32 = 6;
const ZOOM: i32 = 7;
const STATE_WORDS: usize = 42;
/// The surface of a scaled battle view, whose view is at 128, 32 as the screen's is.
pub const VIEW_TARGET: &str = "BATTLEVIEW";
const TYPING: i32 = 1;
const DIALOG: i32 = 2;
const COVERED: i32 = 4;
const RIGHT_CLICK: i32 = 8;
const BOXED: i32 = 16;

/// The state record as an import gave it last.
#[derive(Clone)]
struct State {
    w: [i32; STATE_WORDS],
    selection: Vec<i32>,
}

impl State {
    fn read(m: &Mem, at: u32) -> State {
        let mut s = State { w: [0; STATE_WORDS], selection: Vec::new() };
        for (i, w) in s.w.iter_mut().enumerate() {
            *w = m.r32(at + 4 * i as u32) as i32;
        }
        let (n, a) = (s.w[word::SELECTION].clamp(0, 5000) as u32, s.w[word::SELECTION + 1] as u32);
        s.selection = (0..n).map(|i| m.r32(a + 4 * i) as i32).collect();
        s
    }
    fn flag(&self, f: i32) -> bool {
        self.w[word::FLAGS] & f != 0
    }
    /// The battle rect as x0, y0, x1, y1.
    fn rect(&self) -> [i32; 4] {
        let r = &self.w[word::RECT..];
        [r[0], r[1], r[0].wrapping_add(r[2]), r[1].wrapping_add(r[3])]
    }
    /// Where the screen shows the battle rect.
    fn shown_rect(&self) -> [i32; 4] {
        let w = &self.w;
        [w[word::RECT], w[word::RECT + 1], w[word::SCREEN], w[word::SCREEN + 1].wrapping_sub(32)]
    }
    /// A place of the screen as the scripts have it: in the battle rect's own pixels there, and as far under the rect below it.
    fn to_battle(&self, (x, y): (i32, i32)) -> (i32, i32) {
        let (r, s) = (self.rect().map(i64::from), self.shown_rect().map(i64::from));
        let (px, py) = (x as i64, y as i64);
        if r == s || px < s[0] || px >= s[2] || py < s[1] {
            return (x, y);
        }
        if py >= s[3] {
            return (x, (py + r[3] - s[3]) as i32);
        }
        let of = |p: i64, k: usize| r[k] + ((p - s[k]) * 2 + 1) * (r[k + 2] - r[k]) / (2 * (s[k + 2] - s[k]));
        (of(px, 0) as i32, of(py, 1) as i32)
    }
}

/// What a mod's calls cost outside its own instructions, counted over a frame.
#[derive(Clone, Copy)]
enum Cost {
    Sites,
    Units,
    Items,
    Pixels,
    Files,
}
const CAPS: [(usize, &str); 5] = [(16384, "sites are tested"), (262_144, "units are asked about"), (262_144, "things are drawn"), (67_108_864, "pixels are made"), (67_108_864, "bytes of files are read")];
/// What reading a file counts beside its bytes, so that small and missing files count too.
const FILE_COST: usize = 65536;

struct RunMod {
    def: ScriptMod,
    /// None when the mod was dropped, or has no script that is used.
    inst: Option<Inst>,
    /// The tick its scripts started at.
    start_tick: i32,
    /// The mod menu changed its `defs` entry since its scripts started.
    stale: bool,
    errors: u32,
    said: HashSet<String>,
    /// The count hook's firings and the commands of this frame.
    tally: u32,
    commands: u32,
    spent: [usize; 5],
    /// Its "selection" callback failed in this frame. It runs once a unit, so one fault would else count as many errors.
    selection_failed: bool,
    cover: bool,
    /// The screen's rectangle (x, y, w, h) that the mod shows the whole map in.
    map_rect: Option<[i32; 4]>,
    images: Vec<Option<draw::Image>>,
    /// The nano particles' colours it gives, and the turn it gave them in: the latest are used.
    nano: Option<(u32, Vec<i32>)>,
    /// The GAF files read in this frame or load, by path; None for one that is missing or broken.
    banks: HashMap<Vec<u8>, Option<Arc<GafSource>>>,
}

impl RunMod {
    fn new(def: ScriptMod, start_tick: i32) -> RunMod {
        RunMod { def, inst: None, start_tick, stale: false, errors: 0, said: HashSet::new(), tally: 0, commands: 0, spent: [0; 5], selection_failed: false, cover: false, map_rect: None, images: Vec::new(), nano: None, banks: HashMap::new() }
    }
    fn new_frame(&mut self) {
        (self.tally, self.commands, self.spent, self.selection_failed) = (0, 0, [0; 5], false);
        self.banks.clear();
    }
}

/// The client mods of a machine, in `Host.client`.
pub struct Client {
    runtime: lua::Runtime,
    /// The script mods, as the player has them set now.
    defs: Vec<ScriptMod>,
    /// One for each of `defs` in a match whose first frame with a view has come, else none.
    mods: Vec<RunMod>,
    /// How often each mod has trapped in this match.
    traps: Vec<u32>,
    menu: menu::Menu,
    /// Instances of the matches before, to use again: a store keeps an instance's memory for as long as it lives.
    spare: Vec<Inst>,
    /// A match is loaded, and its mods run or are about to.
    playing: bool,
    started: bool,
    map: String,
    clock: Instant,
    /// The mod whose code runs.
    cur: usize,
    state: State,
    held: [bool; 256],
    /// The pointer after the last mouse event, on the screen.
    pointer: (i32, i32),
    /// The screen's size that `pointer` is of.
    screen: [i32; 2],
    /// The last key press was consumed, and its characters go with it.
    eat_chars: bool,
    /// By button from 1: its press was consumed.
    eaten: [bool; 4],
    actions: VecDeque<Vec<i32>>,
    covered: bool,
    /// By action, `SCALE` and `ZOOM`: the mod that gave the scale last.
    scaled_by: [Option<usize>; 2],
    /// The battle is being drawn on `VIEW_TARGET`.
    scaled: bool,
    /// The clip of the draw point that is running.
    layer: Option<[i32; 4]>,
    /// The commands lockstep still takes from this player, when a match between people has a limit.
    pub room: Option<usize>,
    /// What `Take` gives, and the script `Read` gives with how much of it is read.
    pending: Vec<u8>,
    script: (Arc<Vec<u8>>, usize),
    ground: draw::Ground,
    /// How many lists of nano colours the mods have given.
    nano_turn: u32,
    fx: fx::State,
    saves: saves::Saves,
    sounds: sounds::Sounds,
    /// By unit type, the words of its file's category key.
    categories: HashMap<u32, Vec<Vec<u8>>>,
    feature_files: Option<HashMap<Vec<u8>, FeatureFile>>,
    /// The pictures of features that blow up, `<file>:<entry>` in lower case: read with `feature_files`.
    feature_blasts: Arc<HashSet<Vec<u8>>>,
}

/// What the client side reads of a feature's record that the match's table of types doesn't hold.
#[derive(Clone, Default)]
pub struct FeatureFile {
    category: Vec<u8>,
    /// The key `filename`: the table says `REUSE` for all types of a file but the first.
    pictures: Vec<u8>,
}

/// Whether the live session's machines have the client side: it has script mods.
pub fn wanted() -> bool {
    session::has_script_mods()
}

/// What the core declares of the group, as `netlobby::declare` does: only for a machine that loads a mods build of the
/// presentation.
pub fn declare(core: &mut serde_json::Value) {
    core["majors"]["client"] = serde_json::json!(1);
    core["signatures"]["client"] = serde_json::json!({
        "Input": [["linear", "linear", "int"], "int"],
        "Actions": [["linear", "int"], "int"],
        "Covers": [["linear"], "int"],
        "Draw": [["linear", "int"], "void"],
        "BuildSite": [["linear", "int", "linear"], "int"],
        "OrderPoint": [["linear", "int", "linear"], "int"],
        "BuildCount": [["linear", "int", "int"], "int"],
        "Selection": [["linear"], "int"],
        "Nano": [["int"], "int"],
        "View": [["int", "int"], "void"],
    });
}

pub fn resolve(name: &str) -> Option<Native> {
    Some(match name {
        "Input" => |c, p, r| {
            let v = input(c, au32(p, 0), au32(p, 1), ai32(p, 2))?;
            ret_i32(r, v);
            Ok(())
        },
        "Actions" => |c, p, r| {
            let n = action(host(c), au32(p, 0), ai32(p, 1));
            if n > 0 {
                // what the actions cost is not the frame's
                set_fuel(c);
            }
            ret_i32(r, n);
            Ok(())
        },
        "Covers" => |c, p, r| {
            ret_i32(r, covers(host(c), au32(p, 0)));
            Ok(())
        },
        "Draw" => |c, p, _| draw_layer(c, au32(p, 0), ai32(p, 1)),
        "BuildSite" => |c, p, r| {
            let v = build_site(c, au32(p, 0), ai32(p, 1), au32(p, 2))?;
            ret_i32(r, v);
            Ok(())
        },
        "OrderPoint" => |c, p, r| {
            let v = order_point(c, au32(p, 0), ai32(p, 1), au32(p, 2))?;
            ret_i32(r, v);
            Ok(())
        },
        "BuildCount" => |c, p, r| {
            let v = build_count(c, au32(p, 0), ai32(p, 1), ai32(p, 2))?;
            ret_i32(r, v);
            Ok(())
        },
        "Selection" => |c, p, r| {
            let v = selection(c, au32(p, 0))?;
            ret_i32(r, v as i32);
            Ok(())
        },
        "Nano" => |c, p, r| {
            let (h, own) = (host(c), ai32(p, 0));
            let color = nano(h, own);
            if let Some(cl) = h.client.as_deref_mut() {
                cl.fx.nano[(own - NANO_FIRST).rem_euclid(7) as usize] = color;
            }
            ret_i32(r, color);
            Ok(())
        },
        "View" => |c, p, _| {
            view(host(c), ai32(p, 0), ai32(p, 1));
            Ok(())
        },
        _ => return None,
    })
}

/// The host functions of the client Lua module's own import group.
fn lua_import(name: &str) -> Option<Native> {
    Some(match name {
        "Name" => |c, p, r| {
            let n = api::NAMES.get(ai32(p, 0) as usize).map_or(&b""[..], |(n, _)| n.as_bytes());
            let m = running(host(c)).1;
            m.write(au32(p, 1), &n[..n.len().min(au32(p, 2) as usize)]);
            ret_i32(r, n.len() as i32);
            Ok(())
        },
        "Call" => |c, p, r| {
            let m = running(host(c)).1;
            let args: Vec<Arg> = (0..au32(p, 2).min(lua::MAX_ARGS)).map(|i| Arg::read(&m, au32(p, 1) + 16 * i)).collect();
            let mut out = Enc::default();
            if let Some((name, f)) = api::NAMES.get(ai32(p, 0) as usize) {
                match f(c, &args, &mut out) {
                    Ok(()) => {}
                    Err(api::Fail::Lua(text)) => {
                        out.0.clear();
                        out.error(&format!("{}: {text}", name.trim_end_matches(['=', '[', ']', '{', '}'])));
                    }
                    Err(api::Fail::Trap(e)) => return Err(e),
                }
            }
            ret_i32(r, out.0.len() as i32);
            if out.0.len() <= au32(p, 4) as usize {
                m.write(au32(p, 3), &out.0);
            } else {
                running(host(c)).0.pending = out.0;
            }
            Ok(())
        },
        "Take" => |c, p, _| {
            let (cl, m) = running(host(c));
            m.write(au32(p, 0), &std::mem::take(&mut cl.pending));
            Ok(())
        },
        "Read" => |c, p, r| {
            let (cl, m) = running(host(c));
            let (text, at) = &mut cl.script;
            let n = (text.len() - *at).min(au32(p, 1) as usize);
            m.write(au32(p, 0), &text[*at..*at + n]);
            *at += n;
            ret_i32(r, n as i32);
            Ok(())
        },
        "Seed" => |_, _, r| {
            use std::hash::{BuildHasher, Hasher};
            ret_i32(r, std::collections::hash_map::RandomState::new().build_hasher().finish() as i32);
            Ok(())
        },
        _ => return None,
    })
}

/// The client side and the memory of the instance that calls it.
fn running(h: &mut Host) -> (&mut Client, Mem) {
    let cl = h.client.as_deref_mut().expect("only a running mod calls the host");
    let mem = cl.mods[cl.cur].inst.as_ref().expect("a running mod has an instance").mem;
    (cl, mem)
}

impl Client {
    pub fn new(engine: &Engine, store: &mut Store<Host>, defs: Vec<ScriptMod>) -> Result<Client, String> {
        Ok(Client {
            runtime: lua::Runtime::new(engine, store)?,
            defs,
            mods: Vec::new(),
            traps: Vec::new(),
            menu: Default::default(),
            spare: Vec::new(),
            playing: false,
            started: false,
            map: String::new(),
            clock: Instant::now(),
            cur: 0,
            state: State { w: [0; STATE_WORDS], selection: Vec::new() },
            held: [false; 256],
            pointer: (0, 0),
            screen: [0; 2],
            eat_chars: false,
            eaten: [false; 4],
            actions: VecDeque::new(),
            covered: false,
            scaled_by: [None; 2],
            scaled: false,
            layer: None,
            room: None,
            pending: Vec::new(),
            script: Default::default(),
            ground: Default::default(),
            nano_turn: 0,
            fx: Default::default(),
            saves: Default::default(),
            sounds: Default::default(),
            categories: HashMap::new(),
            feature_files: None,
            feature_blasts: Default::default(),
        })
    }

    fn modifiers(&self) -> [bool; 3] {
        [self.held[16], self.held[17], self.held[18]]
    }

    /// The map rectangle of the first mod that covers the view.
    fn covering_rect(&self) -> Option<[i32; 4]> {
        self.mods.iter().find(|m| m.cover).and_then(|m| m.map_rect)
    }
}

/// A match is loaded: its mods start in its first frame with a view. `map` is the map's file name without its ending; `player`: a
/// player sits at it, not a script.
pub fn begin_match(h: &mut Host, map: &str, player: bool) {
    end_match(h);
    if let Some(cl) = h.client.as_deref_mut() {
        cl.playing = true;
        cl.saves.open(player);
        cl.map = map.to_string();
        cl.defs.iter_mut().for_each(session::recall);
        draw::prepare(h);
    }
}

/// The match is left or over: its mods end.
pub fn end_match(h: &mut Host) {
    for i in 0..h.client.as_deref().map_or(0, |cl| cl.mods.len()) {
        draw::free_all(h, i);
    }
    let Some(cl) = h.client.as_deref_mut() else { return };
    cl.spare.extend(cl.mods.drain(..).filter_map(|m| m.inst));
    (cl.playing, cl.started, cl.covered, cl.scaled) = (false, false, false, false);
    cl.menu = Default::default();
    cl.scaled_by = [None; 2];
    cl.actions.clear();
    cl.sounds = Default::default();
    cl.held = [false; 256];
    cl.eaten = [false; 4];
    cl.eat_chars = false;
    cl.room = None;
    cl.ground = Default::default();
    cl.fx = Default::default();
    cl.saves.close();
    cl.categories.clear();
    cl.feature_files = None;
}

/// The client side, taken anew after each call into a mod, which can change it.
fn client<'a, C: AsContextMut<Data = Host>>(c: &'a mut C) -> &'a mut Client {
    host(c).client.as_deref_mut().expect("the machine runs client mods")
}

/// Reads the state record, for the callbacks of the import that was given it. None when no mod runs.
fn enter(h: &mut Host, state: u32) -> Option<&mut Client> {
    let m = h.mem;
    let cl = h.client.as_deref_mut().filter(|cl| cl.started)?;
    cl.state = State::read(&m, state);
    Some(cl)
}

fn say(name: &str, text: &str) {
    eprintln!("{name}: {text}");
}

/// The scales mod `i` gave are 1 again.
fn unscale(cl: &mut Client, i: usize) {
    for (by, kind) in cl.scaled_by.iter_mut().zip([SCALE, ZOOM]) {
        if by.take_if(|m| *m == i).is_some() {
            cl.actions.push_back(vec![kind, 1, 1000]);
        }
    }
}

/// `trapped`: its instance can't be used again.
fn drop_mod(h: &mut Host, i: usize, why: &str, trapped: bool) {
    draw::free_all(h, i);
    let Some(cl) = h.client.as_deref_mut() else { return };
    unscale(cl, i);
    let Some(m) = cl.mods.get_mut(i) else { return };
    let inst = m.inst.take();
    if trapped {
        cl.traps[i] += 1;
    } else {
        cl.spare.extend(inst);
    }
    m.nano = None;
    m.cover = false;
    eprintln!("mods: client mod {} is dropped until it is set anew in the mod menu, or the match ends: {why}", m.def.name);
}

fn note_error(h: &mut Host, i: usize, text: String) {
    let Some(m) = h.client.as_deref_mut().and_then(|cl| cl.mods.get_mut(i)) else { return };
    m.errors += 1;
    if !m.said.contains(&text) {
        say(&m.def.name, &text);
        m.said.insert(text);
    }
    if m.errors >= MAX_ERRORS {
        drop_mod(h, i, &format!("{MAX_ERRORS} errors"), false);
    }
}

fn start<C: AsContextMut<Data = Host>>(c: &mut C) -> Result<(), Error> {
    let Some(cl) = host(c).client.as_deref_mut() else { return Ok(()) };
    cl.started = true;
    cl.clock = Instant::now();
    let w = cl.state.w;
    cl.pointer = (w[word::SCREEN_POINTER], w[word::SCREEN_POINTER + 1]);
    for k in 0..3 {
        cl.held[16 + k] = w[word::MODIFIERS] & (1 << k) != 0;
    }
    cl.traps = vec![0; cl.defs.len()];
    cl.mods = cl.defs.iter().map(|d| RunMod::new(d.clone(), 0)).collect();
    for i in 0..count(c) {
        start_mod(c, i)?;
    }
    Ok(())
}

/// Starts mod `i` anew, as `defs` has it: what its scripts had made is gone.
fn start_mod<C: AsContextMut<Data = Host>>(c: &mut C, i: usize) -> Result<(), Error> {
    let h = host(c);
    draw::free_all(h, i);
    let tick = h.mem.r32(VIEW_BASE + PV::tick as u32) as i32;
    let cl = client(c);
    unscale(cl, i);
    let def = cl.defs[i].clone();
    cl.spare.extend(cl.mods[i].inst.take());
    cl.mods[i] = RunMod::new(def.clone(), tick);
    cl.cur = i;
    if def.used().next().is_none() {
        return Ok(());
    }
    if cl.traps[i] >= MAX_TRAPS {
        drop_mod(host(c), i, &format!("it trapped {MAX_TRAPS} times"), false);
        return Ok(());
    }
    let made = match cl.spare.pop() {
        Some(inst) => {
            inst.reset();
            Ok(inst)
        }
        None => cl.runtime.clone().instance(c),
    };
    let inst = match made {
        Ok(inst) => inst,
        Err(e) => {
            drop_mod(host(c), i, &e, false);
            return Ok(());
        }
    };
    client(c).mods[i].inst = Some(inst.clone());
    let mut r = inst.start(c);
    for s in def.used() {
        if r.is_err() {
            break;
        }
        client(c).script = (s.text.clone(), 0);
        r = inst.load(c, &s.name, LIMIT_LOAD);
    }
    match r {
        Ok(()) => {}
        Err(Failed::Trap(e)) if host(c).fatal.is_some() => return Err(crate::wasm::error(e)),
        Err(Failed::Trap(e)) => drop_mod(host(c), i, &e, true),
        Err(Failed::Error(e)) => drop_mod(host(c), i, &e, false),
    }
    Ok(())
}

/// Calls mod `i`'s callback `event`: None without one, or when it failed.
fn raise<C: AsContextMut<Data = Host>>(c: &mut C, i: usize, event: u32, value: &Enc) -> Result<Option<[Arg; 2]>, Error> {
    let Some(cl) = host(c).client.as_deref_mut() else { return Ok(None) };
    let Some(m) = cl.mods.get(i) else { return Ok(None) };
    let Some(inst) = m.inst.clone().filter(|x| x.has(event)) else { return Ok(None) };
    let limit = LIMIT_CALL.min(LIMIT_FRAME.saturating_sub(m.tally)).max(1);
    cl.cur = i;
    let (tally, r) = inst.event(c, event, value, limit);
    let h = host(c);
    if let Some(m) = h.client.as_deref_mut().and_then(|cl| cl.mods.get_mut(i)) {
        m.tally += tally;
        m.selection_failed |= event == SELECTION && r.is_err();
    }
    match r {
        Ok(v) => return Ok(Some(v)),
        Err(Failed::Trap(e)) if h.fatal.is_some() => return Err(crate::wasm::error(e)),
        Err(Failed::Trap(e)) => drop_mod(h, i, &e, true),
        Err(Failed::Error(e)) => note_error(h, i, e),
    }
    Ok(None)
}

fn count<C: AsContextMut<Data = Host>>(c: &mut C) -> usize {
    host(c).client.as_deref().map_or(0, |cl| cl.mods.len())
}

/// `client.Input`: the frame's "input" and "frame" callbacks. How many events are left in the array.
pub fn input<C: AsContextMut<Data = Host>>(c: &mut C, state: u32, events: u32, n: i32) -> Result<i32, Error> {
    let h = host(c);
    let mem = h.mem;
    let Some(cl) = h.client.as_deref_mut().filter(|cl| cl.playing) else { return Ok(n) };
    cl.state = State::read(&mem, state);
    let w = cl.state.w;
    let screen = [w[word::SCREEN], w[word::SCREEN + 1]];
    if std::mem::replace(&mut cl.screen, screen) != screen {
        cl.pointer = (w[word::SCREEN_POINTER], w[word::SCREEN_POINTER + 1]);
    }
    if !cl.started {
        start(c)?;
    }
    let cl = client(c);
    cl.fx.start_frame();
    cl.saves.frame();
    cl.sounds.now.clear();
    cl.mods.iter_mut().for_each(RunMod::new_frame);
    deaths::update(host(c));
    let mut left = 0;
    for k in 0..n.max(0) as u32 {
        let at = events + 12 * k;
        let e = [mem.r32(at) as i32, mem.r32(at + 4) as i32, mem.r32(at + 8) as i32];
        if !offer(c, e)? {
            for (j, w) in e.into_iter().enumerate() {
                mem.w32(events + 12 * left + 4 * j as u32, w as u32);
            }
            left += 1;
        }
    }
    for i in 0..count(c) {
        if client(c).mods[i].stale {
            start_mod(c, i)?;
            client(c).mods[i].new_frame();
        }
    }
    let mut nothing = Enc::default();
    nothing.nil();
    for i in 0..count(c) {
        raise(c, i, FRAME, &nothing)?;
        raise(c, i, FRAME2, &nothing)?;
    }
    Ok(left as i32)
}

/// Offers an event to the mods; whether it is taken out of the frame's input.
fn offer<C: AsContextMut<Data = Host>>(c: &mut C, [kind, a, b]: [i32; 3]) -> Result<bool, Error> {
    let cl = client(c);
    let (typing, dialog) = (cl.state.flag(TYPING), cl.state.flag(DIALOG));
    let key = (a as usize).min(255);
    let modifier = (16..=18).contains(&a);
    let mut field: Option<(&str, i32)> = None;
    let mut repeated = false;
    let button = match kind {
        5 | 6 => 1,
        7 | 8 => 2,
        MIDDLE_DOWN | MIDDLE_UP => 3,
        _ => 0,
    };
    let (name, offered) = match kind {
        1 => {
            repeated = std::mem::replace(&mut cl.held[key], true);
            field = Some(("key", a));
            ("keydown", !typing && !dialog)
        }
        2 => {
            cl.held[key] = false;
            field = Some(("key", a));
            ("keyup", !typing)
        }
        3 if cl.eat_chars => return Ok(true),
        3 => {
            field = Some(("char", a));
            ("char", !typing && !dialog)
        }
        4 => ("move", true),
        5 | 7 | MIDDLE_DOWN => ("down", !dialog),
        6 | 8 | MIDDLE_UP => ("up", true),
        WHEEL => {
            field = Some(("steps", a));
            ("wheel", !dialog)
        }
        _ => return Ok(false),
    };
    if (4..=8).contains(&kind) {
        cl.pointer = (a, b);
    }
    if button != 0 {
        field = Some(("button", button));
    }
    let mut taken = offered && menu::take(cl, kind, a, repeated);
    if offered && !taken {
        let mut t = Enc::default();
        let (x, y) = cl.state.to_battle(cl.pointer);
        t.map(8 + field.is_some() as usize + repeated as usize).key("type").str(name.as_bytes());
        t.key("x").int(x).key("y").int(y).key("screenX").int(cl.pointer.0).key("screenY").int(cl.pointer.1);
        hook_keys(&mut t, cl);
        if let Some((k, v)) = field {
            t.key(k).int(v);
        }
        if repeated {
            t.key("repeated").bool(true);
        }
        let can_take = matches!(kind, 3 | 5 | 7 | WHEEL | MIDDLE_DOWN) || kind == 1 && !modifier;
        for i in 0..count(c) {
            let r = raise(c, i, INPUT, &t)?;
            if can_take && matches!(r, Some([Arg::Bool(true), _])) {
                taken = true;
                break;
            }
        }
    }
    let cl = client(c);
    match kind {
        // a modifier makes no character, and can go down before the character of the key before it comes
        1 if !modifier => cl.eat_chars = taken,
        5 | 7 | MIDDLE_DOWN => cl.eaten[button as usize] = taken,
        6 | 8 | MIDDLE_UP => taken = std::mem::take(&mut cl.eaten[button as usize]),
        _ => {}
    }
    Ok(taken || super::client_kind::is(kind))
}

/// `client.Actions`: the next action at `buffer`, and its length in bytes, or 0.
fn action(h: &mut Host, buffer: u32, size: i32) -> i32 {
    let Some(a) = h.client.as_deref_mut().and_then(|cl| cl.actions.pop_front()) else { return 0 };
    if (size.max(0) as usize) < 4 * a.len() {
        return 0;
    }
    for (i, w) in a.iter().enumerate() {
        h.mem.w32(buffer + 4 * i as u32, *w as u32);
    }
    4 * a.len() as i32
}

/// `client.Covers`.
fn covers(h: &mut Host, state: u32) -> i32 {
    let Some(cl) = enter(h, state) else { return 0 };
    cl.covered = cl.mods.iter().any(|m| m.cover);
    cl.covered as i32
}

/// What the scripts asked of the effects pass in the frame whose operations are given (`specs/client-lua.md`, section 4.15).
pub fn effects(h: &mut Host, ops: &[super::present::display::LiveOp], tick: u32) -> Option<Box<super::fx::Fx>> {
    fx::take(h, ops, tick)
}

/// The sounds that the scripts started in the frame (`specs/client-lua.md`, section 4.3).
pub fn sounds(h: &mut Host) -> Vec<super::fx::ClientSound> {
    h.client.as_deref_mut().map_or(Vec::new(), |cl| std::mem::take(&mut cl.sounds.now))
}

/// Their lines of the sound log.
pub fn sound_lines(h: &mut Host) -> Vec<String> {
    h.client.as_deref_mut().map_or(Vec::new(), |cl| std::mem::take(&mut cl.sounds.lines))
}

/// `client.View`: the battle is drawn on a surface of that size from here on; or, with a size of 0, it is drawn and the screen
/// shows it in its battle rect.
fn view(h: &mut Host, w: i32, d: i32) {
    let Some(p) = h.present.as_deref_mut() else { return };
    let on = (1..=8192).contains(&w) && (1..=8192).contains(&d);
    if let Some(cl) = h.client.as_deref_mut() {
        cl.scaled = on;
    }
    if on {
        p.disp.view_create(VIEW_TARGET, w, d);
    } else {
        p.disp.view_show();
    }
}

/// `client.Draw`: the callbacks of a draw point, each with the layer's own target and clip.
fn draw_layer<C: AsContextMut<Data = Host>>(c: &mut C, state: u32, layer: i32) -> Result<(), Error> {
    let h = host(c);
    let drawn = h.present.as_deref().and_then(|p| p.disp.live.as_ref()).map(Vec::len);
    let Some(cl) = enter(h, state) else { return Ok(()) };
    let (events, whole): (&[u32], bool) = match layer {
        1 => (&[DRAW, DRAW2], false),
        2 => (&[DRAWSCREEN], true),
        3 => (&[DRAWGROUND], false),
        4 => (&[DRAWWORLD], false),
        _ => return Ok(()),
    };
    match layer {
        2 => cl.fx.screen = drawn,
        4 => cl.fx.world = drawn,
        _ => {}
    }
    let rect = if whole { [0, 0, cl.state.w[word::SCREEN], cl.state.w[word::SCREEN + 1]] } else { cl.state.rect() };
    let mut nothing = Enc::default();
    nothing.nil();
    let mut order: Vec<usize> = (0..count(c)).collect();
    if let Some(at) = client(c).mods.iter().position(|m| m.cover).filter(|_| layer == 1) {
        order[..=at].rotate_right(1);
    }
    let r = draw_each(c, &order, rect, events, &nothing).map(|_| ());
    if layer == 4 {
        let h = host(c);
        let drawn = h.present.as_deref().and_then(|p| p.disp.live.as_ref()).map(Vec::len);
        client(c).fx.fog = drawn;
    }
    r
}

/// Calls the mods' drawing callbacks, a mod's one after the other, each with a target and a clip of its own. Whether one of them returned `true`.
fn draw_each<C: AsContextMut<Data = Host>>(c: &mut C, order: &[usize], rect: [i32; 4], events: &[u32], value: &Enc) -> Result<bool, Error> {
    let Some(before) = host(c).present.as_deref().map(|p| (p.disp.cur, p.disp.clip)) else { return Ok(false) };
    let mut r = Ok(false);
    for (&i, &event) in order.iter().flat_map(|i| events.iter().map(move |e| (i, e))) {
        let h = host(c);
        if let (Some(p), Some(cl)) = (h.present.as_deref_mut(), h.client.as_deref_mut()) {
            p.disp.target(if cl.scaled && event != DRAWSCREEN { VIEW_TARGET.as_bytes() } else { b"screen" });
            p.disp.set_clip(rect[0], rect[1], rect[2], rect[3]);
            cl.layer = Some(p.disp.clip);
            cl.fx.open = matches!(event, DRAW | DRAW2);
        }
        match raise(c, i, event, value) {
            Ok(v) => r = r.map(|yes| yes || matches!(v, Some([Arg::Bool(true), _]))),
            Err(e) => {
                r = Err(e);
                break;
            }
        }
    }
    let h = host(c);
    if events.contains(&DRAWSCREEN) && r.is_ok() {
        menu::draw(h);
    }
    if let (Some(p), Some(cl)) = (h.present.as_deref_mut(), h.client.as_deref_mut()) {
        (p.disp.cur, p.disp.clip) = before;
        cl.layer = None;
        cl.fx.open = false;
    }
    r
}

/// `client.Selection`: the callbacks of a selected unit's box, whose record is the unit and its four corners. Whether a mod stands for it.
fn selection<C: AsContextMut<Data = Host>>(c: &mut C, record: u32) -> Result<bool, Error> {
    let h = host(c);
    let mem = h.mem;
    let Some(cl) = h.client.as_deref_mut().filter(|cl| cl.started) else { return Ok(false) };
    let order: Vec<usize> = (0..cl.mods.len()).filter(|i| !cl.mods[*i].selection_failed && cl.mods[*i].inst.as_ref().is_some_and(|x| x.has(SELECTION))).collect();
    if order.is_empty() {
        return Ok(false);
    }
    let rect = cl.state.rect();
    let p: [i32; 8] = std::array::from_fn(|i| mem.r32(record + 4 + 4 * i as u32) as i32);
    let mean = |k: usize| (0..4).map(|i| p[2 * i + k] as f64).sum::<f64>() / 4.0;
    let (x, y) = (mean(0), mean(1));
    let radius = (0..4).map(|i| (p[2 * i] as f64 - x).hypot(p[2 * i + 1] as f64 - y)).fold(0.0, f64::max);
    let mut t = Enc::default();
    t.map(5).key("unit").int(mem.r32(record));
    t.key("x").int(x.round() as i32).key("y").int(y.round() as i32).key("radius").int(radius.round() as i32).key("corners").ints(&p);
    draw_each(c, &order, rect, &[SELECTION], &t)
}

/// `client.Nano`: the colour to draw nano particles of a colour of theirs in.
fn nano(h: &Host, own: i32) -> i32 {
    let latest = h.client.as_deref().and_then(|cl| cl.mods.iter().filter_map(|m| m.nano.as_ref()).max_by_key(|n| n.0));
    latest.map_or(own, |(_, v)| v[(own - NANO_FIRST).rem_euclid(v.len() as i32) as usize])
}

fn hook_keys(t: &mut Enc, cl: &Client) {
    for (k, v) in ["shift", "ctrl", "alt"].into_iter().zip(cl.modifiers()) {
        t.key(k).bool(v);
    }
}

fn is_covered(cl: &Client) -> bool {
    cl.covered || cl.state.flag(COVERED)
}

/// A callback's answer of two integers: None for "no change", an error's text for anything else.
fn pair(r: [Arg; 2], w: i32, d: i32) -> Result<Option<(i32, i32)>, &'static str> {
    match r {
        [Arg::Nil, _] => Ok(None),
        [Arg::Int(a), Arg::Int(b)] if (0..w as i64).contains(&a) && (0..d as i64).contains(&b) => Ok(Some((a as i32, b as i32))),
        [Arg::Int(_), Arg::Int(_)] => Err("the answer is outside the map"),
        _ => Err("the answer is not two integers"),
    }
}

/// The map's size in cells.
fn map_size(m: &Mem) -> (i32, i32) {
    (m.r32(VIEW_BASE + PV::mapWidth as u32) as i32, m.r32(VIEW_BASE + PV::mapHeight as u32) as i32)
}

/// The ground's height at a world pixel, between the four cells around it; a pixel outside the map takes the nearest one inside.
fn ground(h: &Host, x: i32, z: i32) -> i32 {
    let (w, d) = map_size(&h.mem);
    if w < 2 || d < 2 {
        return 0;
    }
    let (x, z) = (x.clamp(0, 16 * (w - 1) - 1), z.clamp(0, 16 * (d - 1) - 1));
    let cells = h.blk(h.g32(L::Game::cells));
    let at = |cx: i32, cz: i32| h.mem.r8(cells + (cz * w + cx) as u32 * L::Cell::SIZE + L::Cell::height) as i32;
    let (cx, cz) = (x >> 4, z >> 4);
    let (a, b, c, e) = (at(cx, cz), at(cx + 1, cz), at(cx, cz + 1), at(cx + 1, cz + 1));
    let (north, south) = (a + (b - a) * (x & 15) / 16, c + (e - c) * (x & 15) / 16);
    north + (south - north) * (z & 15) / 16
}

/// `client.BuildSite`.
fn build_site<C: AsContextMut<Data = Host>>(c: &mut C, state: u32, ty: i32, site: u32) -> Result<i32, Error> {
    let h = host(c);
    let mem = h.mem;
    if enter(h, state).is_none() {
        return Ok(0);
    }
    let was = (mem.r32(site) as i32, mem.r32(site + 4) as i32);
    let mut at = was;
    let (w, d) = map_size(&mem);
    for i in 0..count(c) {
        let cl = client(c);
        let mut t = Enc::default();
        t.map(7).key("type").int(ty).key("cx").int(at.0).key("cz").int(at.1).key("covered").bool(is_covered(cl));
        hook_keys(&mut t, cl);
        let Some(r) = raise(c, i, SITE, &t)? else { continue };
        match pair(r, w, d) {
            Ok(v) => at = v.unwrap_or(at),
            Err(e) => note_error(host(c), i, format!("site: {e}")),
        }
    }
    if at == was {
        return Ok(0);
    }
    mem.w32(site, at.0 as u32);
    mem.w32(site + 4, at.1 as u32);
    Ok(1)
}

/// `client.OrderPoint`.
fn order_point<C: AsContextMut<Data = Host>>(c: &mut C, state: u32, mode: i32, point: u32) -> Result<i32, Error> {
    let h = host(c);
    let mem = h.mem;
    if enter(h, state).is_none() {
        return Ok(0);
    }
    let p: Vec<i32> = (0..5).map(|i| mem.r32(point + 4 * i) as i32).collect();
    let was = (p[0] >> 16, p[2] >> 16);
    let (mut at, mut y) = (was, p[1] >> 16);
    let (w, d) = map_size(&mem);
    for i in 0..count(c) {
        let cl = client(c);
        let mut t = Enc::default();
        t.map(8 + (p[3] >= 0) as usize + (p[4] >= 0) as usize);
        t.key("mode").int(mode).key("x").int(at.0).key("y").int(y).key("z").int(at.1).key("covered").bool(is_covered(cl));
        hook_keys(&mut t, cl);
        if p[3] >= 0 {
            t.key("hover").int(p[3]);
        }
        if p[4] >= 0 {
            t.key("hoverFeature").ints(&[p[4] & 0xffff, p[4] >> 16]);
        }
        let Some(r) = raise(c, i, POINT, &t)? else { continue };
        match pair(r, 16 * w, 16 * d) {
            Ok(Some(v)) if v != at => {
                at = v;
                y = ground(host(c), at.0, at.1);
            }
            Ok(_) => {}
            Err(e) => note_error(host(c), i, format!("point: {e}")),
        }
    }
    if at == was {
        return Ok(0);
    }
    for (i, v) in [at.0, y, at.1].into_iter().enumerate() {
        mem.w32(point + 4 * i as u32, (v << 16) as u32);
    }
    Ok(1)
}

/// `client.BuildCount`.
fn build_count<C: AsContextMut<Data = Host>>(c: &mut C, state: u32, ty: i32, n: i32) -> Result<i32, Error> {
    let mut n = n;
    if enter(host(c), state).is_none() {
        return Ok(n);
    }
    for i in 0..count(c) {
        let mut t = Enc::default();
        t.map(5).key("type").int(ty).key("count").int(n);
        hook_keys(&mut t, client(c));
        match raise(c, i, COUNT, &t)? {
            None | Some([Arg::Nil, _]) => {}
            Some([Arg::Int(v @ -1000..=1000), _]) => n = v as i32,
            Some(_) => note_error(host(c), i, "count: the answer is not an integer from -1000 to 1000".into()),
        }
    }
    Ok(n)
}

/// Counts what a call of the running mod costs. An error past the frame's cap.
fn spend<C: AsContextMut<Data = Host>>(c: &mut C, cost: Cost, n: usize) -> api::Out {
    let cl = client(c);
    let spent = &mut cl.mods[cl.cur].spent[cost as usize];
    let (cap, what) = CAPS[cost as usize];
    if n > cap - *spent {
        return api::bad(format!("more than {cap} {what} in a frame"));
    }
    *spent += n;
    Ok(())
}

/// A file of the player's namespace, for the running mod. Its size is known only once it is read, so the last one may pass the cap.
fn read_file<C: AsContextMut<Data = Host>>(c: &mut C, path: &[u8]) -> api::Out<Option<Vec<u8>>> {
    spend(c, Cost::Files, FILE_COST)?;
    let got = api::file(host(c), path, true);
    let cl = client(c);
    let spent = &mut cl.mods[cl.cur].spent[Cost::Files as usize];
    *spent = (*spent + got.as_ref().map_or(0, Vec::len)).min(CAPS[Cost::Files as usize].0);
    Ok(got)
}

/// What checking and indexing a GAF file of this size may take, so that what it counts bounds it. The place of a frame or a part is at least
/// 4 bytes. Frames of the game's own files share runs and rows, which four times the count has room for.
fn bank_limits(bytes: u64) -> GafLimits {
    let d = GafLimits::default();
    let runs = 4 * (bytes + FILE_COST as u64);
    GafLimits { max_frame_refs: (bytes / 4).clamp(1, d.max_frame_refs), max_rle_commands: runs.min(d.max_rle_commands), max_rle_rows: runs, ..d }
}

/// A GAF file of the player's namespace, for the running mod, read once a frame however many of its pictures are asked for.
fn read_bank<C: AsContextMut<Data = Host>>(c: &mut C, path: &[u8]) -> api::Out<Option<Arc<GafSource>>> {
    let cl = client(c);
    if let Some(b) = cl.mods[cl.cur].banks.get(path) {
        return Ok(b.clone());
    }
    let b = read_file(c, path)?.and_then(|b| {
        let limits = bank_limits(b.len() as u64);
        GafSource::new(b, limits).ok()
    }).map(Arc::new);
    let cl = client(c);
    cl.mods[cl.cur].banks.insert(path.to_vec(), b.clone());
    Ok(b)
}

/// Calls an export of the presentation, which is itself in a call, for the running mod: on fuel of its own, and a trap is the mod's.
fn ask<C: AsContextMut<Data = Host>>(c: &mut C, slot: &str, args: &[Val]) -> api::Out {
    let trap = api::Fail::Trap;
    let info = &host(c).mods[Module::Presentation as usize];
    let (instance, fuel_set) = (info.instance, info.fuel_set);
    let left: Option<Func> = instance.and_then(|i| i.get_export(&mut *c, "__fuel_get")).and_then(Extern::into_func);
    let mut fuel = [Val::I64(0)];
    if let Some(f) = left {
        f.call(&mut *c, &[], &mut fuel).map_err(trap)?;
    }
    set_fuel(c);
    let r = invoke_raw(c, Module::Presentation, slot, args, &mut []);
    if let (Some(f), Some(_)) = (fuel_set, left) {
        f.call(&mut *c, &fuel, &mut []).map_err(trap)?;
    }
    r.map_err(|e| {
        host(c).fatal = None;
        trap(e)
    })
}

/// The presentation's own test of sites of a type: whether each is valid, and its height.
fn test_sites<C: AsContextMut<Data = Host>>(c: &mut C, ty: i32, sites: &[(i32, i32)]) -> api::Out<Vec<(bool, i32)>> {
    spend(c, Cost::Sites, sites.len())?;
    let h = host(c);
    let mem = h.mem;
    let Some(cl) = h.client.as_deref_mut() else { return Ok(Vec::new()) };
    let at = cl.state.w[word::BUFFER] as u32;
    for (i, (cx, cz)) in sites.iter().enumerate() {
        for (j, w) in [*cx, *cz, 0, 0].into_iter().enumerate() {
            mem.w32(at + 16 * i as u32 + 4 * j as u32, w as u32);
        }
    }
    ask(c, "ClientTest", &[Val::I32(at as i32), Val::I32(ty), Val::I32(sites.len() as i32)])?;
    let got: Vec<(bool, i32)> = (0..sites.len() as u32).map(|i| (mem.r32(at + 16 * i + 8) != 0, mem.r32(at + 16 * i + 12) as i32)).collect();
    let known = &mut client(c).ground.sites;
    if known.len() > MAX_HEIGHTS {
        known.clear();
    }
    known.extend(sites.iter().zip(&got).map(|(s, g)| ((ty, s.0, s.1), g.1)));
    Ok(got)
}

/// Those of the units, at most 512, that the interface could give an order to: `ClientOrders`.
fn offered<C: AsContextMut<Data = Host>>(c: &mut C, mode: i32, ty: i32, place: Option<[i32; 3]>, target: Option<i32>, units: &[i32]) -> api::Out<Vec<i32>> {
    spend(c, Cost::Units, units.len())?;
    let h = host(c);
    let mem = h.mem;
    let Some(cl) = h.client.as_deref_mut() else { return Ok(Vec::new()) };
    let at = cl.state.w[word::BUFFER] as u32;
    let [x, y, z] = place.unwrap_or_default();
    for (i, w) in [x, y, z, target.unwrap_or(-1)].iter().chain(units).enumerate() {
        mem.w32(at + 4 * i as u32, *w as u32);
    }
    ask(c, "ClientOrders", &[Val::I32(at as i32), Val::I32(mode), Val::I32(ty), Val::I32(units.len() as i32)])?;
    Ok((0..).zip(units).filter(|(i, _)| mem.r32(at + 16 + 4 * i) == 1).map(|(_, u)| *u).collect())
}
