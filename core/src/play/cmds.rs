//! The scripted commands of a tick as events (docs/commands.md): `spawn`, `order` and `console` lines.
use super::host::*;
use super::layout_gen as L;
use super::machine::*;
use super::routes::{self, kind, Module};
use crate::wasm::AsContextMut;

/// An event payload under construction: the kind, and fields set by the names of the header's layout.
pub struct Ev {
    pub kind: u32,
    pub b: Vec<u8>,
}

impl Ev {
    pub fn new(kind: u32) -> Ev {
        let size = routes::payload_size(kind).unwrap_or(4);
        let mut b = vec![0u8; size];
        b[0..4].copy_from_slice(&kind.to_le_bytes());
        Ev { kind, b }
    }
    pub fn u(mut self, name: &str, v: u32) -> Ev {
        if let Some((o, s)) = routes::field(self.kind, name) {
            let bytes = v.to_le_bytes();
            let n = s.min(4);
            self.b[o..o + n].copy_from_slice(&bytes[..n]);
        }
        self
    }
    pub fn i(self, name: &str, v: i32) -> Ev {
        self.u(name, v as u32)
    }
    pub fn f(self, name: &str, v: f32) -> Ev {
        self.u(name, v.to_bits())
    }
    pub fn raw(mut self, name: &str, v: &[u8]) -> Ev {
        if let Some((o, s)) = routes::field(self.kind, name) {
            let n = s.min(v.len());
            self.b[o..o + n].copy_from_slice(&v[..n]);
        }
        self
    }
}

pub fn atoi(w: &[u8]) -> i32 {
    crate::console::atoi(w)
}

pub fn words(line: &[u8]) -> Vec<&[u8]> {
    let mut out: Vec<&[u8]> = Vec::new();
    let mut i = 0;
    let n = line.len().min(79);
    let line = &line[..n];
    while i < n && out.len() < 20 {
        while i < n && (line[i] == 32 || (9..=13).contains(&line[i])) {
            i += 1;
        }
        if i >= n || line[i] == b'#' {
            break;
        }
        let s = i;
        while i < n && !(line[i] == 32 || (9..=13).contains(&line[i])) && line[i] != b'#' {
            i += 1;
        }
        out.push(&line[s..i]);
        if i < n && line[i] == b'#' {
            break;
        }
    }
    out
}

/// The slot `p` exists: below 10, active, type 1 to 3, index not 10.
pub fn player_exists(h: &Host, p: u32) -> bool {
    if p >= 10 {
        return false;
    }
    let a = h.game + L::Game::players + L::Player::SIZE * p;
    h.mem.r32(a + L::Player::active) != 0 && (1..=3).contains(&h.mem.r8(a + L::Player::type_)) && h.mem.r8(a + L::Player::index) != 10
}

pub fn player_addr(h: &Host, p: u32) -> u32 {
    h.game + L::Game::players + L::Player::SIZE * p
}

pub fn side_of(h: &Host, p: u32) -> u8 {
    let info = h.blk(h.mem.r32(player_addr(h, p) + L::Player::info));
    h.mem.r8(info + L::PlayerInfo::side)
}

pub fn units_base(h: &Host) -> u32 {
    h.blk(h.g32(L::Game::units))
}

pub fn defs_base(h: &Host) -> u32 {
    h.blk(h.g32(L::Game::defs))
}

pub fn pool_count(h: &Host) -> u32 {
    h.g16(L::Game::poolCount) as u32
}

pub fn type_name(h: &Host, t: u32) -> Vec<u8> {
    h.mem.field_str(defs_base(h) + L::UnitDef::SIZE * t + L::UnitDef::unitname, 32)
}

thread_local! {
    /// While it holds a list, the events of a scripted line are put there and not published (lockstep.rs: a scripted order of a
    /// multiplayer match is a command, delivered when its bundle is).
    pub static CAPTURE: std::cell::RefCell<Option<Vec<Vec<u8>>>> = const { std::cell::RefCell::new(None) };
}

fn publish_ev<C: AsContextMut<Data = Host>>(c: &mut C, ev: Ev) -> Result<(), crate::wasm::Error> {
    let taken = CAPTURE.with(|k| match k.borrow_mut().as_mut() {
        Some(v) => {
            v.push(ev.b.clone());
            true
        }
        None => false,
    });
    if taken {
        return Ok(());
    }
    publish(c, Module::Engine, &ev.b)
}

/// Puts a NUL-terminated string in the scratch area (the caller restores the scratch top).
pub fn scratch_str(h: &mut Host, s: &[u8]) -> u32 {
    let mut v = s.to_vec();
    v.push(0);
    h.scratch_put(&v).unwrap_or(0)
}

/// The ground height at a world position (16.16) raised to the sea level, as the commands take it.
fn ground_height_raw<C: AsContextMut<Data = Host>>(c: &mut C, x: i32, z: i32) -> Result<i32, crate::wasm::Error> {
    let h = host(c);
    let mark = h.scratch_top;
    let mut v = Vec::new();
    v.extend_from_slice(&x.to_le_bytes());
    v.extend_from_slice(&0i32.to_le_bytes());
    v.extend_from_slice(&z.to_le_bytes());
    let p = h.scratch_put(&v).unwrap_or(0);
    let r = call_i(c, Module::Map, "GetGroundHeight", &[p as i32]);
    host(c).scratch_top = mark;
    r
}

fn ground_height<C: AsContextMut<Data = Host>>(c: &mut C, x: i32, z: i32) -> Result<i32, crate::wasm::Error> {
    let g = ground_height_raw(c, x, z)?;
    Ok(g.max(host(c).g8(L::Game::seaLevel) as i32))
}

/// `spawn <slot> <unit type> <x> <z>`: UNITS_CREATE.
pub fn spawn<C: AsContextMut<Data = Host>>(c: &mut C, text: &str) -> Result<(), String> {
    let w: Vec<&str> = text.split_whitespace().collect();
    if w.len() < 4 {
        return Err("testmode: spawn needs a slot, a unit type and a position".to_string());
    }
    let slot: u32 = w[0].parse().map_err(|_| "testmode: spawn slot".to_string())?;
    let x = super::scenario::parse_num(w[2]).ok_or("testmode: spawn x")? as i32;
    let z = super::scenario::parse_num(w[3]).ok_or("testmode: spawn z")? as i32;
    let h = host(c);
    let (bx, bz) = (h.g32(L::Game::baseX) as i32, h.g32(L::Game::baseY) as i32);
    let mark = h.scratch_top;
    let name = scratch_str(h, w[1].as_bytes());
    let t = call_i(c, Module::Units, "FindUnitTypeId", &[name as i32]).map_err(|e| e.to_string())?;
    host(c).scratch_top = mark;
    if t <= 0 {
        return Err(format!("testmode: no unit type named {}", w[1]));
    }
    if x >= bx || z >= bz || x < 0 || z < 0 {
        return Err("testmode: spawn position is off the map".to_string());
    }
    create_unit_event(c, slot, t as u32, x << 16, z << 16).map_err(|e| e.to_string())
}

fn create_unit_event<C: AsContextMut<Data = Host>>(c: &mut C, slot: u32, t: u32, px: i32, pz: i32) -> Result<(), crate::wasm::Error> {
    let gh = ground_height(c, px, pz)?;
    create_unit_event_at(c, slot, t, px, pz, gh)
}

fn create_unit_event_at<C: AsContextMut<Data = Host>>(c: &mut C, slot: u32, t: u32, px: i32, pz: i32, gh: i32) -> Result<(), crate::wasm::Error> {
    let h = host(c);
    let mark = h.scratch_top;
    let mut v = Vec::new();
    v.extend_from_slice(&px.to_le_bytes());
    v.extend_from_slice(&(gh << 16).to_le_bytes());
    v.extend_from_slice(&pz.to_le_bytes());
    let p = h.scratch_put(&v).unwrap_or(0);
    let def = h.off(defs_base(h) + L::UnitDef::SIZE * t) + BLOCK_BASE;
    call_void(c, Module::Map, "SnapWorldPosToFootprint", &[def as i32, p as i32])?;
    let h = host(c);
    let pos = [h.mem.r32(p), h.mem.r32(p + 4), h.mem.r32(p + 8)];
    h.scratch_top = mark;
    let ev = Ev::new(kind::UNITS_CREATE).u("player", slot).u("type", t).u("pos[0]", pos[0]).u("pos[1]", pos[1]).u("pos[2]", pos[2]);
    publish_ev(c, ev)
}

thread_local! {
    /// The pointer's ground point of a chat line's frame while the line runs (4.E.8): `(cx, z as 16.16, ch)`. None: the fixed point of a scenario's `console` line.
    pub static CURSOR: std::cell::Cell<Option<(i32, i32, i32)>> = const { std::cell::Cell::new(None) };
    /// The pointer and scroll `(mx, my, sx, sy)` of a chat line's frame: the point is made from it only when a command reads it.
    pub static POINTER: std::cell::Cell<Option<(i32, i32, i32, i32)>> = const { std::cell::Cell::new(None) };
}

/// The chat line's ground point, made on the first read (None: a scenario's `console` line, the fixed point).
fn cursor_point<C: AsContextMut<Data = Host>>(c: &mut C) -> Result<Option<(i32, i32, i32)>, crate::wasm::Error> {
    if let Some(p) = CURSOR.with(|k| k.get()) {
        return Ok(Some(p));
    }
    match POINTER.with(|k| k.get()) {
        Some((mx, my, sx, sy)) => {
            let p = pointer_point(c, mx, my, sx, sy)?;
            CURSOR.with(|k| k.set(Some(p)));
            Ok(Some(p))
        }
        None => Ok(None),
    }
}

/// `x` (16.16) kept inside the map: at most the map's last pixel column (or the largest 16.16 value, on a map wider than 2048 pixels' worth of 16.16).
fn clamp_x16(h: &Host, x: i32) -> i32 {
    let xmax = (16 * h.g32(L::Game::mapWidth) as i64 - 1).clamp(0, i32::MAX as i64) as i32;
    x.clamp(0, ((xmax as i64) << 16).min(i32::MAX as i64) as i32)
}

/// The ground point under the pointer `(mx, my)` with the scroll `(sx, sy)` (presentation spec 4.E.8, outside the minimap): `(cx, z as 16.16, ch)`.
pub fn pointer_point<C: AsContextMut<Data = Host>>(c: &mut C, mx: i32, my: i32, sx: i32, sy: i32) -> Result<(i32, i32, i32), crate::wasm::Error> {
    let h = host(c);
    let (mw, mh) = (h.g32(L::Game::mapWidth) as i32, h.g32(L::Game::mapHeight) as i32);
    let sea = h.g8(L::Game::seaLevel) as i32;
    let px = sx.wrapping_add(mx.clamp(128, VIEW_W - 1)).wrapping_sub(128);
    let ps = sy.wrapping_add(my.clamp(32, VIEW_H - 33)).wrapping_sub(32);
    // the map's last pixel; 0 while no map is loaded (mapWidth and mapHeight are 0)
    let (xmax, ymax) = ((16 * mw as i64 - 1).clamp(0, i32::MAX as i64) as i32, (16 * mh as i64 - 1).clamp(0, i32::MAX as i64) as i32);
    let x = px.clamp(0, xmax);
    let y = ps.clamp(0, ymax);
    let g = |c: &mut C, z: i32| -> Result<i32, crate::wasm::Error> { Ok(ground_height_raw(c, x.wrapping_shl(16), z.wrapping_shl(16))?.max(sea)) };
    let t = y & !15;
    let mut found = None;
    let mut last = (t, 0, 0);
    for i in (0..=8).rev().map(|k| k * 16) {
        let z = t + i;
        let hz = g(c, z)?;
        let s1 = z - (hz >> 1);
        last = (z, s1, hz);
        if s1 <= y {
            found = Some(last);
            break;
        }
    }
    let (z, s1, hz) = found.unwrap_or(last);
    let mut z16 = z << 16;
    let mut height = hz;
    if found.is_some() {
        let z2 = z + 16;
        let s2 = z2 - (g(c, z2)? >> 1);
        if (s1 < s2 && y >= s1) || y <= s2 {
            if s2 != s1 {
                z16 = (z << 16).wrapping_add((((y - s1) as i64 * 1048576) / (s2 - s1) as i64) as i32);
            }
            height = g(c, z16 >> 16)?;
        }
    }
    // the search may stop below the last row: the point never leaves the map (4.E.8); its height is that of the clamped row
    let zmax = ymax.wrapping_shl(16);
    if z16 > zmax {
        z16 = zmax;
        height = g(c, ymax)?;
    }
    Ok((x, z16, height))
}

/// The window of the presentation the core always loads (`session.rs`): the pointer's clamp is `W - 1` and `H - 33` (4.E.8, step 1).
const VIEW_W: i32 = 640;
const VIEW_H: i32 = 480;

/// The cell the cursor is on: the chat line's pointer cell, else (40, 16).
fn cursor_cell<C: AsContextMut<Data = Host>>(c: &mut C) -> Result<(u32, u32), crate::wasm::Error> {
    Ok(match cursor_point(c)? {
        Some((cx, z16, _)) => ((cx >> 4) as u32, ((z16 >> 16) >> 4) as u32),
        None => (40, 16),
    })
}

/// The console: the cheat code and the commands of docs/commands.md section 4.
pub struct Console;

fn class_enabled(h: &Host, class: u32) -> bool {
    let code = h.g16(L::Game::uiOptionFlags) & 2 != 0;
    code || class == 0 || (class == 1 && h.mapped_game_type() == 2)
}

impl Host {
    pub fn mapped_game_type(&self) -> u32 {
        // the game type: Mission.type of the record Game.net points at (0 without one)
        let net = self.g32(L::Game::net);
        if net == 0 {
            return 0;
        }
        self.mem.r32(self.blk(net) + L::Mission::type_)
    }
}

fn toggle_bit_event<C: AsContextMut<Data = Host>>(c: &mut C, bit: u32) -> Result<(), crate::wasm::Error> {
    let h = host(c);
    let cur = h.g16(L::Game::uiOptionFlags) as u32;
    let ev = if cur & bit != 0 { Ev::new(kind::PLAYERS_SET_CHEATS).u("clear", bit) } else { Ev::new(kind::PLAYERS_SET_CHEATS).u("set", bit) };
    publish_ev(c, ev)
}

fn toggle_map_flag<C: AsContextMut<Data = Host>>(c: &mut C, bit: u32, reset: u32) -> Result<(), crate::wasm::Error> {
    let h = host(c);
    let cur = h.g16(L::Game::mapFlags) as u32;
    let ev = if cur & bit != 0 { Ev::new(kind::LOS_RADAR_SET_MODE).u("clear", bit) } else { Ev::new(kind::LOS_RADAR_SET_MODE).u("set", bit) };
    publish_ev(c, ev)?;
    publish_ev(c, Ev::new(kind::LOS_RADAR_RECALCULATE).u("reset", reset))
}

/// Runs one console line (the text after the tick and the `+`). Returns an error text for a first word that is neither a command nor a unit type.
pub fn console_line<C: AsContextMut<Data = Host>>(c: &mut C, text: &[u8]) -> Result<(), String> {
    run_console(c, text, true).map_err(|e| e.to_string())
}

/// Clears `CURSOR` when it goes out of scope, a panic included.
struct CursorGuard;

impl Drop for CursorGuard {
    fn drop(&mut self) {
        CURSOR.with(|k| k.set(None));
        POINTER.with(|k| k.set(None));
    }
}

/// A typed chat line at the pointer's ground point (the pointer `(mx, my, sx, sy)`, read by `cursor_point`): the class `ai` is the harness's alone (commands.md, section 3), so it is off.
pub fn chat_console_line<C: AsContextMut<Data = Host>>(c: &mut C, text: &[u8], pointer: (i32, i32, i32, i32)) -> Result<(), String> {
    CURSOR.with(|k| k.set(None));
    POINTER.with(|k| k.set(Some(pointer)));
    let _guard = CursorGuard;
    run_console(c, text, false).map_err(|e| e.to_string())
}

fn run_console<C: AsContextMut<Data = Host>>(c: &mut C, text: &[u8], harness: bool) -> Result<(), crate::wasm::Error> {
    let w = words(text);
    if w.is_empty() {
        return Ok(());
    }
    let cmd = String::from_utf8_lossy(w[0]).to_ascii_lowercase();
    let arg = |n: usize| -> i64 { w.get(n).map(|x| atoi(x) as i64).unwrap_or(0) };
    let h = host(c);
    let local = h.g8(L::Game::localPlayer) as u32;
    let viewing = h.g8(L::Game::playerIndex) as u32;
    // (class: 0 always, 1 skirmish, 2 cheat)
    let class = match cmd.as_str() {
        "give" | "nometal" | "noenergy" | "now" | "lostype" | "shootall" | "selectable" | "sharemetal" | "shareenergy" | "shareall" | "setsharemetal" | "setshareenergy" | "iface" | "drop" => 0,
        "meteor" | "atm" | "view" | "doubleshot" | "halfshot" | "radar" | "los" | "mapping" | "nowisee" => 1,
        "sealevel" | "edge" | "iwin" | "ilose" | "ai" | "kill" | "reload" | "reloadaiprofiles" | "burnall" | "burnone" | "feature" | "treedeath" | "search" | "control" | "move" | "assert" | "dprint" | "mem"
        | "zbuffer" | "assign" => 2,
        "plan" | "weight" | "limit" => 3,
        "printweights" => 2,
        _ => 4,
    };
    if cmd == "now" {
        let ok = w.len() == 6 && w[1] == b"Film" && w[2] == b"Chris" && w[3] == b"Include" && w[4] == b"Reload" && w[5] == b"Assert";
        let f = h.g16(L::Game::uiOptionFlags);
        h.gw16(L::Game::uiOptionFlags, if ok { f | 2 } else { f & !2 });
        return Ok(());
    }
    if class == 3 {
        return super::eslots_ai::parse_ai_command_line(c, text, harness);
    }
    if class == 4 {
        // a unit type name typed alone: the cheat class
        if !class_enabled(h, 2) || h.g16(L::Game::uiOptionFlags) & 2 == 0 {
            return Ok(());
        }
        return unit_name_command(c, w[0], arg(1) as u32);
    }
    if !class_enabled(h, class) {
        return Ok(());
    }
    let h = host(c);
    match cmd.as_str() {
        "give" => {
            let to = (arg(1) & 255) as u32;
            if player_exists(h, to) {
                let word3 = w.get(3).map(|x| String::from_utf8_lossy(x).to_ascii_lowercase());
                let resource = match word3.as_deref() {
                    Some("metal") => Some(1),
                    Some("energy") => Some(0),
                    _ => None,
                };
                if let Some(r) = resource {
                    publish_ev(c, Ev::new(kind::PLAYERS_TRANSFER).u("from", local).u("to", to).u("resource", r).f("amount", arg(2) as i32 as f32).u("announce", 1))?;
                }
            }
        }
        "meteor" => {
            let k = if w.len() == 1 {
                kind::WIND_METEORS_START
            } else if arg(1) != 0 {
                kind::WIND_METEORS_ENABLE
            } else {
                kind::WIND_METEORS_DISABLE
            };
            publish_ev(c, Ev::new(k))?;
        }
        "atm" => {
            for r in 0..2 {
                publish_ev(c, Ev::new(kind::PLAYERS_SET_STORE).u("player", viewing).u("resource", r).u("add", 1).f("amount", 1000.0))?;
            }
        }
        "nometal" | "noenergy" => {
            let p = if w.len() == 1 { local } else { (arg(1) & 255) as u32 };
            if player_exists(h, p) {
                let r = if cmd == "nometal" { 1 } else { 0 };
                publish_ev(c, Ev::new(kind::PLAYERS_SET_STORE).u("player", p).u("resource", r).u("add", 0).f("amount", arg(2) as i32 as f32))?;
            }
        }
        "sealevel" => publish_ev(c, Ev::new(kind::MAP_SET_SEA_LEVEL).i("level", arg(1) as i32))?,
        "edge" => {
            let x = if w.len() > 1 { arg(1) as i32 } else { 32 };
            let z = if w.len() > 2 { arg(2) as i32 } else { 128 };
            publish_ev(c, Ev::new(kind::MAP_SET_EDGE).i("x", x).i("z", z))?;
        }
        "iwin" => {
            let s = side_of(h, local);
            publish_ev(c, Ev::new(kind::PLAYERS_KILL_UNITS).u("player", if s == 1 { 0 } else { 1 }))?;
            publish_ev(c, Ev::new(kind::PLAYERS_END_GAME).u("victory", 1))?;
        }
        "ilose" => {
            let s = side_of(h, local);
            publish_ev(c, Ev::new(kind::PLAYERS_KILL_UNITS).u("player", s as u32))?;
            publish_ev(c, Ev::new(kind::PLAYERS_END_GAME).u("victory", 0))?;
        }
        "ai" => {
            let p = if w.len() > 1 { (arg(1) & 255) as u32 } else { local & 255 };
            if player_exists(h, p) {
                let t = if h.mem.r8(player_addr(h, p) + L::Player::type_) == 1 { 2 } else { 1 };
                publish_ev(c, Ev::new(kind::PLAYERS_SET_TYPE).u("player", p).u("type", t))?;
            }
        }
        "kill" => {
            if w.len() == 1 {
                publish_ev(c, Ev::new(kind::UNITS_KILL_ALL))?;
            } else {
                publish_ev(c, Ev::new(kind::PLAYERS_KILL_UNITS).u("player", (arg(1) & 255) as u32))?;
            }
            publish_ev(c, Ev::new(kind::PLAYERS_DEACTIVATE_CONDITIONS))?;
        }
        "reload" => {
            if w.len() > 1 {
                if let Some(t) = find_type_by_name(h, w[1]) {
                    publish_ev(c, Ev::new(kind::UNITS_RELOAD_TYPE).u("type", t))?;
                }
            }
        }
        "reloadaiprofiles" => {
            publish_ev(c, Ev::new(kind::AI_RELOAD_PROFILES))?;
            // a reload of the profiles allocates after what the match holds (docs/module-abi.md, section 18.6)
            load_begin(c, crate::engine::LOAD_RELOAD).map_err(|e| err(e))?;
            let r = super::engine_slots::call_engine_slot(c, Module::Ai, "LoadProfiles", &[], &mut []).unwrap_or(Ok(()));
            load_end(c, crate::engine::LOAD_RELOAD);
            r?;
        }
        "burnall" => publish_ev(c, Ev::new(kind::FEATURES_REMOVE_ALL))?,
        "burnone" => {
            let f = cursor_feature(c)?;
            if f < 0xfffb {
                let (cx, cz) = cursor_cell(c)?;
                publish_ev(c, Ev::new(kind::FEATURES_REMOVE).u("x", cx).u("z", cz).u("force", 1))?;
            }
        }
        "feature" => {
            let name = w.get(1).copied().unwrap_or(b"");
            if let Some(n) = find_feature_by_name(host(c), name) {
                let (cx, cz) = cursor_cell(c)?;
                publish_ev(c, Ev::new(kind::FEATURES_PLACE).u("x", cx).u("z", cz).u("feature", n).u("flags", 0).u("owner", 10))?;
            }
        }
        "selectable" => {
            let h = host(c);
            let (ub, n) = (units_base(h), pool_count(h));
            let mut list = Vec::new();
            for i in 1..n {
                let u = ub + 280 * i;
                if h.mem.r32(u + L::Unit::flags) & 0x1000_0000 != 0 {
                    list.push(u);
                }
            }
            for u in list {
                publish_ev(c, Ev::new(kind::UNITS_SET_FLAGS).u("unit", u - BLOCK_BASE).u("clear", 0).u("set", 0x20))?;
            }
        }
        "doubleshot" => toggle_bit_event(c, 0x80)?,
        "halfshot" => toggle_bit_event(c, 0x100)?,
        "radar" => toggle_bit_event(c, 0x200)?,
        "shootall" => toggle_bit_event(c, 0x400)?,
        "treedeath" => toggle_bit_event(c, 0x8)?,
        "los" => toggle_map_flag(c, 0x2, 0)?,
        "lostype" => toggle_map_flag(c, 0x4, 0)?,
        "mapping" => toggle_map_flag(c, 0x1, 1)?,
        "nowisee" => {
            publish_ev(c, Ev::new(kind::LOS_RADAR_SET_MODE).u("clear", 3).u("set", 0))?;
            publish_ev(c, Ev::new(kind::LOS_RADAR_RECALCULATE).u("reset", 1))?;
        }
        "search" => {
            if !(arg(1) == 0 && w.len() != 3) {
                let has = w.len() == 3;
                let scale = if has { (crate::play::eslots_ai::atof(w[2]) * 65536.0) as i64 as i32 } else { 0 };
                publish_ev(c, Ev::new(kind::PATHFINDING_SET_SEARCH).u("steps", arg(1) as u32).u("hasScale", has as u32).i("scale", scale))?;
            }
        }
        "control" => publish_ev(c, Ev::new(kind::PLAYERS_SET_CONTROL).u("player", (arg(1) & 255) as u32))?,
        "view" => publish_ev(c, Ev::new(kind::PLAYERS_SET_VIEW).u("player", (arg(1) & 255) as u32))?,
        "assign" => assign(c, &w)?,
        "drop" => {
            let f = h.g16(L::Game::uiOptionFlags);
            h.gw16(L::Game::uiOptionFlags, if arg(1) == 0 { f | 1 } else { f & !1 });
        }
        "iface" => {
            h.gw32(L::Game::interfaceType, arg(1) as u32);
        }
        _ => {}
    }
    Ok(())
}

fn find_type_by_name(h: &Host, name: &[u8]) -> Option<u32> {
    let n = h.g32(L::Game::unitDefCount);
    (1..n).find(|t| type_name(h, *t).eq_ignore_ascii_case(name))
}

fn find_feature_by_name(h: &Host, name: &[u8]) -> Option<u32> {
    let base = h.blk(h.g32(L::Game::features));
    let n = h.g32(L::Game::featureCount);
    (0..n).find(|i| h.mem.field_str(base + L::Feature::SIZE * i + L::Feature::name, 128).eq_ignore_ascii_case(name))
}

fn cursor_feature<C: AsContextMut<Data = Host>>(c: &mut C) -> Result<u32, crate::wasm::Error> {
    // GetCellFeature(cell (40, 16)): the cell as a Point16 of the scratch area
    let (cx, cz) = cursor_cell(c)?;
    let h = host(c);
    let mark = h.scratch_top;
    let p = h.scratch_put(&[(cx as u16).to_le_bytes(), (cz as u16).to_le_bytes()].concat()).unwrap_or(0);
    let r = call_i(c, Module::Features, "GetCellFeature", &[p as i32]);
    host(c).scratch_top = mark;
    Ok(r? as u32 & 0xffff)
}

fn unit_name_command<C: AsContextMut<Data = Host>>(c: &mut C, word: &[u8], player: u32) -> Result<(), crate::wasm::Error> {
    let h = host(c);
    let n = h.g32(L::Game::unitDefCount);
    let matches: Vec<u32> = (1..n).filter(|t| files::vfs::match_wildcard(&type_name(h, *t), word)).collect();
    // a second match starts one footprint width (cells of 16 pixels) further along x than the previous unit (4.2; Unrecorded which width, NONCONFORMANT.md)
    let mut shift = 0i32;
    for t in matches {
        match cursor_point(c)? {
            Some((cx, z16, ch)) if shift == 0 => create_unit_event_at(c, player, t, cx.wrapping_shl(16), z16, ch)?,
            Some((cx, z16, _)) => {
                let x16 = clamp_x16(host(c), cx.wrapping_shl(16).wrapping_add(shift));
                // x only: the 16.16 z keeps its fraction, the height is that of the whole row (4.12, 4.E.8)
                let gh = ground_height(c, x16, z16 & !0xffff)?;
                create_unit_event_at(c, player, t, x16, z16, gh)?
            }
            None => {
                let x16 = (640i32 << 16).wrapping_add(shift);
                let x16 = if shift == 0 { x16 } else { clamp_x16(host(c), x16) };
                create_unit_event(c, player, t, x16, 260 << 16)?
            }
        }
        let h = host(c);
        let def = h.off(defs_base(h) + L::UnitDef::SIZE * t) + BLOCK_BASE;
        shift = shift.wrapping_add((h.mem.r16(def + L::UnitDef::footprintx) as i32) << 20);
    }
    Ok(())
}

fn assign<C: AsContextMut<Data = Host>>(c: &mut C, w: &[&[u8]]) -> Result<(), crate::wasm::Error> {
    let h = host(c);
    let mark = h.scratch_top;
    let name = scratch_str(h, w.get(1).copied().unwrap_or(b""));
    let t = call_i(c, Module::Orders, "MissionTypeFromName", &[name as i32])?;
    host(c).scratch_top = mark;
    if t == 0 {
        return Ok(());
    }
    let h = host(c);
    let local = h.g8(L::Game::localPlayer) as u32;
    let arg = |n: usize| -> i32 { w.get(n).map(|x| atoi(x)).unwrap_or(0) };
    let evs = group_events(h, local, 0, t as u32, 0, 0, 0, [0, 0, 0], [arg(2).wrapping_mul(0) + arg(1), arg(2)], &selected_units(h, local));
    publish_all(c, evs)
}

/// The units of player `p` (block offsets) that carry the selected bit.
pub fn selected_units(h: &Host, p: u32) -> Vec<u32> {
    let a = player_addr(h, p);
    let (b, e) = (h.blk(h.mem.r32(a + L::Player::unitsBegin)), h.blk(h.mem.r32(a + L::Player::unitsEnd)));
    let mut v = Vec::new();
    let mut u = b;
    while b != 0 && u <= e {
        if h.mem.r16(u + L::Unit::unitDefIndex) != 0 && h.mem.r32(u + L::Unit::flags) & 0x10 != 0 {
            v.push(u);
        }
        u += 280;
    }
    v
}

fn publish_all<C: AsContextMut<Data = Host>>(c: &mut C, evs: Vec<Ev>) -> Result<(), crate::wasm::Error> {
    evs.into_iter().try_for_each(|ev| publish_ev(c, ev))
}

/// The slots `slots` (from a player's first) in sets of 512, each with its first slot; one empty set for no slot.
fn slot_sets(slots: impl Iterator<Item = u32>) -> Vec<(u32, [u8; 64])> {
    let mut sets = std::collections::BTreeMap::new();
    for i in slots {
        sets.entry(i / 512 * 512).or_insert([0u8; 64])[(i % 512 / 8) as usize] |= 1 << (i % 8);
    }
    if sets.is_empty() {
        sets.insert(0, [0; 64]);
    }
    sets.into_iter().collect()
}

/// The ORDERS_GROUP_COMMANDs (or BUILDs) of the player `p`'s units `sel` (docs/commands.md 6.2): one for each set of 512 slots that holds one of
/// them (specs/engine-play.md, 4.14).
#[allow(clippy::too_many_arguments)]
pub fn group_events(h: &Host, p: u32, mode: u32, ty: u32, queue: u32, target: u32, has_pos: u32, pos: [i32; 3], params: [i32; 2], sel: &[u32]) -> Vec<Ev> {
    let a = player_addr(h, p);
    let first = h.mem.r32(a + L::Player::unitsBegin);
    let firstu = h.blk(first);
    let k = if mode == 14 { kind::ORDERS_GROUP_BUILD } else { kind::ORDERS_GROUP_COMMAND };
    let event = |(slot, bits): (u32, [u8; 64])| Ev::new(k)
        .u("unit", first + slot * 280)
        .u("mode", mode)
        .u("type", ty)
        .u("queue", queue)
        .u("target", target)
        .u("hasPos", has_pos)
        .i("pos[0]", pos[0])
        .i("pos[1]", pos[1])
        .i("pos[2]", pos[2])
        .i("params[0]", params[0])
        .i("params[1]", params[1])
        .raw("units", &bits);
    slot_sets(sel.iter().map(|u| (u - firstu) / 280)).into_iter().map(event).collect()
}

/// The units of a selector `slot:type:n` or `slot:all`.
pub fn select_units(h: &Host, sel: &str) -> Result<(u32, Vec<u32>), String> {
    let parts: Vec<&str> = sel.split(':').collect();
    let slot: u32 = parts.first().and_then(|s| s.parse().ok()).ok_or("testmode: bad unit selector")?;
    if slot >= 10 {
        return Err("testmode: bad unit selector".to_string());
    }
    let a = player_addr(h, slot);
    let (b, e) = (h.blk(h.mem.r32(a + L::Player::unitsBegin)), h.blk(h.mem.r32(a + L::Player::unitsEnd)));
    let mut live = Vec::new();
    let mut u = b;
    while b != 0 && u <= e {
        if h.mem.r16(u + L::Unit::unitDefIndex) != 0 {
            live.push(u);
        }
        u += 280;
    }
    if parts.get(1).map(|s| s.eq_ignore_ascii_case("all")).unwrap_or(false) {
        return Ok((slot, live));
    }
    let name = parts.get(1).ok_or("testmode: bad unit selector")?;
    let n: usize = parts.get(2).and_then(|s| s.parse().ok()).ok_or("testmode: bad unit selector")?;
    let mut k = 0;
    for u in live {
        let t = h.mem.r16(u + L::Unit::unitDefIndex) as u32;
        if type_name(h, t).eq_ignore_ascii_case(name.as_bytes()) {
            k += 1;
            if k == n {
                return Ok((slot, vec![u]));
            }
        }
    }
    Err(format!("testmode: no unit {sel}"))
}

/// `order <selector> [+]<kind> <args>`.
pub fn order<C: AsContextMut<Data = Host>>(c: &mut C, text: &str) -> Result<(), String> {
    let w: Vec<&str> = text.split_whitespace().collect();
    if w.len() < 2 {
        return Err("testmode: order needs a selector and a kind".to_string());
    }
    let h = host(c);
    let (slot, units) = select_units(h, w[0])?;
    let (queue, kindw) = match w[1].strip_prefix('+') {
        Some(k) => (1u32, k.to_ascii_lowercase()),
        None => (0u32, w[1].to_ascii_lowercase()),
    };
    let rest = &w[2..];
    let (bx, bz) = (h.g32(L::Game::baseX) as i32, h.g32(L::Game::baseY) as i32);
    // the selection and the local and viewing player while the order is given
    let saved_local = h.g8(L::Game::localPlayer);
    let saved_view = h.g8(L::Game::playerIndex);
    let a = player_addr(h, slot);
    let (b, e) = (h.blk(h.mem.r32(a + L::Player::unitsBegin)), h.blk(h.mem.r32(a + L::Player::unitsEnd)));
    let mut saved_sel = Vec::new();
    let mut u = b;
    while b != 0 && u <= e {
        if h.mem.r16(u + L::Unit::unitDefIndex) != 0 {
            let f = h.mem.r32(u + L::Unit::flags);
            saved_sel.push((u, f));
            let on = units.contains(&u);
            h.mem.w32(u + L::Unit::flags, if on { f | 0x10 } else { f & !0x10 });
        }
        u += 280;
    }
    h.gw8(L::Game::localPlayer, slot as u8);
    h.gw8(L::Game::playerIndex, slot as u8);
    let r = order_inner(c, slot, &units, queue, &kindw, rest, bx, bz);
    let h = host(c);
    for (u, f) in saved_sel {
        // the selection bit as it was; other bits as the order left them
        let now = h.mem.r32(u + L::Unit::flags);
        h.mem.w32(u + L::Unit::flags, (now & !0x10) | (f & 0x10));
    }
    h.gw8(L::Game::localPlayer, saved_local);
    h.gw8(L::Game::playerIndex, saved_view);
    r
}

fn parse_pos_or_target(h: &Host, rest: &[&str]) -> Result<(Option<(i32, i32)>, u32), String> {
    // `x z` or a unit selector
    if rest.is_empty() {
        return Ok((None, 0));
    }
    if rest[0].contains(':') {
        let (_, us) = select_units(h, rest[0])?;
        let u = *us.first().ok_or("testmode: no target unit")?;
        let x = (h.mem.r32(u + L::Unit::pos) as i32) >> 16;
        let z = (h.mem.r32(u + L::Unit::pos + 8) as i32) >> 16;
        // the cell positions are 16.16 words at pos (x, y, z)
        return Ok((Some((x, z)), u - BLOCK_BASE));
    }
    if rest.len() >= 2 {
        let x = super::scenario::parse_num(rest[0]).ok_or("testmode: order x")? as i32;
        let z = super::scenario::parse_num(rest[1]).ok_or("testmode: order z")? as i32;
        return Ok((Some((x, z)), 0));
    }
    Err("testmode: order target".to_string())
}

#[allow(clippy::too_many_arguments)]
fn order_inner<C: AsContextMut<Data = Host>>(c: &mut C, slot: u32, units: &[u32], queue: u32, kindw: &str, rest: &[&str], bx: i32, bz: i32) -> Result<(), String> {
    let mode = match kindw {
        "move" => 2,
        "attack" => 3,
        "dgun" => 4,
        "unload" => 5,
        "load" => 6,
        "guard" => 7,
        "repair" => 8,
        "patrol" => 9,
        "teleport" => 11,
        "reclaim" => 12,
        "capture" => 13,
        _ => 0,
    };
    let e = |x: crate::wasm::Error| x.to_string();
    if mode != 0 {
        let h = host(c);
        let (p, target) = parse_pos_or_target(h, rest)?;
        let (x, z) = p.ok_or("testmode: order needs a position")?;
        if x >= bx || z >= bz || x < 0 || z < 0 {
            return Err("testmode: order position is off the map".to_string());
        }
        let gh = ground_height(c, x << 16, z << 16).map_err(e)?;
        let h = host(c);
        let tgt = if matches!(mode, 5 | 10 | 14) { 0 } else { target };
        let evs = group_events(h, slot, mode, 0, queue, tgt, 1, [x << 16, gh << 16, z << 16], [0, 0], units);
        return publish_all(c, evs).map_err(e);
    }
    let h = host(c);
    let mission_type = |c: &mut C, name: &str| -> Result<i32, String> {
        let h = host(c);
        let mark = h.scratch_top;
        let p = scratch_str(h, name.as_bytes());
        let r = call_i(c, Module::Orders, "MissionTypeFromName", &[p as i32]).map_err(|x| x.to_string());
        host(c).scratch_top = mark;
        r
    };
    let _ = h;
    match kindw {
        "stop" | "activate" | "deactivate" | "cloak" | "movestate" | "firestate" | "selfdestruct" => {
            let (name, params) = match kindw {
                "stop" => ("STOP", [0, 0]),
                "activate" => ("ACTIVATE", [0, 0]),
                "deactivate" => ("DEACTIVATE", [0, 0]),
                "cloak" => (if rest.first().map(|s| s.eq_ignore_ascii_case("on")).unwrap_or(false) { "CLOAK_ON" } else { "CLOAK_OFF" }, [0, 0]),
                "movestate" => ("STANDING_MOVEORDER", [rest.first().and_then(|s| s.parse().ok()).unwrap_or(0), 0]),
                "firestate" => ("STANDING_FIREORDER", [rest.first().and_then(|s| s.parse().ok()).unwrap_or(0), 0]),
                _ => ("SELFDESTRUCT", [0, 0]),
            };
            let t = mission_type(c, name)?;
            if kindw == "selfdestruct" {
                // toggles: cancel it where a selected unit already has it
                let mut cancelled = false;
                for u in units {
                    if unit_has_order_type(host(c), *u, t as u32) {
                        cancelled = true;
                        publish_ev(c, Ev::new(kind::ORDERS_CANCEL).u("unit", u - BLOCK_BASE).u("type", t as u32)).map_err(e)?;
                    }
                }
                if cancelled {
                    return Ok(());
                }
            }
            let h = host(c);
            let evs = group_events(h, slot, 0, t as u32, queue, 0, 0, [0, 0, 0], params, units);
            publish_all(c, evs).map_err(e)
        }
        "qbuild" => {
            let name = rest.first().ok_or("testmode: qbuild needs a unit type")?;
            let n: i32 = rest.get(1).and_then(|s| s.parse().ok()).unwrap_or(1);
            if *name != "MAKENUKE" && *name != "MAKEANTI" {
                let h = host(c);
                let mark = h.scratch_top;
                let p = scratch_str(h, name.as_bytes());
                let t = call_i(c, Module::Units, "FindUnitTypeId", &[p as i32]).map_err(e)?;
                host(c).scratch_top = mark;
                if t <= 0 {
                    return Err(format!("testmode: no unit type named {name}"));
                }
            }
            for u in units {
                let mut nm = [0u8; 32];
                let bytes = name.as_bytes();
                nm[..bytes.len().min(31)].copy_from_slice(&bytes[..bytes.len().min(31)]);
                publish_ev(c, Ev::new(kind::ORDERS_QUEUE_BUILD).u("unit", u - BLOCK_BASE).i("count", n).raw("name", &nm)).map_err(e)?;
            }
            Ok(())
        }
        "build" => build_order(c, slot, units, rest, bx, bz),
        _ => Err(format!("testmode: unknown order kind {kindw}")),
    }
}

fn unit_has_order_type(h: &Host, u: u32, t: u32) -> bool {
    // walk the unit's order list: Unit.current is the first order (a block offset), each order's `next`
    let mut o = h.blk(h.mem.r32(u + L::Unit::current));
    let mut n = 0;
    while o != 0 && n < 256 {
        if h.mem.r32(o + L::Order::type_) == t {
            return true;
        }
        o = h.blk(h.mem.r32(o + L::Order::next));
        n += 1;
    }
    false
}

fn build_order<C: AsContextMut<Data = Host>>(c: &mut C, slot: u32, units: &[u32], rest: &[&str], bx: i32, bz: i32) -> Result<(), String> {
    let e = |x: crate::wasm::Error| x.to_string();
    if rest.len() < 3 {
        return Err("testmode: build needs a unit type and a position".to_string());
    }
    let x = super::scenario::parse_num(rest[1]).ok_or("testmode: build x")? as i32;
    let z = super::scenario::parse_num(rest[2]).ok_or("testmode: build z")? as i32;
    let h = host(c);
    let mark = h.scratch_top;
    let p = scratch_str(h, rest[0].as_bytes());
    let t = call_i(c, Module::Units, "FindUnitTypeId", &[p as i32]).map_err(e)?;
    host(c).scratch_top = mark;
    if t <= 0 {
        return Err(format!("testmode: no unit type named {}", rest[0]));
    }
    if x >= bx || z >= bz || x < 0 || z < 0 {
        return Err("testmode: build position is off the map".to_string());
    }
    let h = host(c);
    let def = defs_base(h) + L::UnitDef::SIZE * t as u32;
    let fx = h.mem.r16(def + L::UnitDef::footprintx) as i32;
    let fz = h.mem.r16(def + L::UnitDef::footprintz) as i32;
    let (px, pz) = (x.wrapping_shl(16), z.wrapping_shl(16));
    let cx = ((px.wrapping_sub(fx << 19)).wrapping_add(0x80000) >> 20) as i16;
    let cz = ((pz.wrapping_sub(fz << 19)).wrapping_add(0x80000) >> 20) as i16;
    let mark = h.scratch_top;
    let mut cell = Vec::new();
    cell.extend_from_slice(&cx.to_le_bytes());
    cell.extend_from_slice(&cz.to_le_bytes());
    let pc = h.scratch_put(&cell).unwrap_or(0);
    let player = player_addr(h, slot);
    let ok = call_i(c, Module::Map, "CanBuildAt", &[def as i32, pc as i32, 0, player as i32]).map_err(e)?;
    let h = host(c);
    h.scratch_top = mark;
    if std::env::var_os("CORE_DEBUG").is_some() {
        eprintln!("CanBuildAt type {t} cell ({cx},{cz}) fx {fx} fz {fz} -> {ok}");
    }
    if ok == 0 {
        return Err("testmode: the build site is refused".to_string());
    }
    let height = h.mem.r32(h.sim + L::SimGlobals::g_lastPlaceHeight) as i32;
    let pos = [(fx + cx as i32 * 2) << 19, height.wrapping_shl(16), (fz + cz as i32 * 2) << 19];
    let evs = group_events(h, slot, 14, 0, 0, 0, 1, pos, [t, 0], units);
    publish_all(c, evs).map_err(e)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_command_names_its_units_in_sets_of_512_slots() {
        assert_eq!(slot_sets([].into_iter()), vec![(0, [0; 64])]);
        let sets = slot_sets([0, 9, 511, 512, 1600].into_iter());
        let on = |b: &[u8; 64]| (0..512).filter(|i| b[i / 8] >> (i % 8) & 1 != 0).collect::<Vec<_>>();
        let got: Vec<_> = sets.iter().map(|(f, b)| (*f, on(b))).collect();
        assert_eq!(got, vec![(0, vec![0, 9, 511]), (512, vec![0]), (1536, vec![64])]);
    }
}
