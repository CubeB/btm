//! A stand-in for the simulation: it makes a `PlayerView` with the map's size, one commander for each active player and
//! nothing else. A group command with a position (the module's move order) slides the selected units to the point at a fixed
//! speed, turning them toward it. There is no economy, no building, no fighting, no sight (the whole map is in sight).

use crate::formats::Tnt;
use crate::matchsrc::{GameFiles, MatchSetup, MatchSource};
use crate::view::*;

const ORDERS_GROUP_COMMAND: u32 = 297;
/// `docs/commands.md`, section 2: the ref of unit slot `i` is `UNIT_REF_BASE + UNIT_REF_STEP * i`.
const UNIT_REF_BASE: u32 = 3315584;
const UNIT_REF_STEP: u32 = 280;
/// The unit slots of a player.
const SLOTS: usize = 500;
/// 16.16 pixels a tick.
const SPEED: i64 = 2 << 16;
/// The most a heading turns in a tick (a 16-bit angle: 65536 is a full turn).
const TURN: i32 = 2500;

struct Def {
    name: String,
    max_damage: i32,
}

struct FUnit {
    id: u16,
    def: u16,
    owner: u8,
    x: i32,
    z: i32,
    heading: i16,
    health: i16,
    dest: Option<(i32, i32)>,
    moved: bool,
}

struct Slot {
    active: bool,
    kind: u8,
    side: u8,
    color: u8,
    metal: f32,
    energy: f32,
}

#[derive(Default)]
pub struct FakeSim {
    tnt: Option<Tnt>,
    slots: Vec<Slot>,
    units: Vec<FUnit>,
    tick: u32,
    local: usize,
    game_type: u8,
    first_write: bool,
}

/// The text of a line's value of `key` (any case, `key=value;`), the first in the text.
fn key_value(text: &str, key: &str) -> Option<String> {
    for line in text.lines() {
        let l = line.trim_start();
        if l.len() > key.len() && l.as_bytes()[..key.len()].eq_ignore_ascii_case(key.as_bytes()) {
            let rest = l[key.len()..].trim_start();
            if let Some(v) = rest.strip_prefix('=') {
                let v = v.split(';').next().unwrap_or("");
                return Some(v.trim().to_string());
            }
        }
    }
    None
}

fn text_of(b: &[u8]) -> String {
    b.iter().map(|&c| c as char).collect()
}

/// The unit definitions as the module numbers them (presentation/src/defs.rs, `build_units`): the `units/*.fbi` that are
/// definitions, sorted by UnitName with the case folded; the index of a definition is its position plus one.
pub fn def_index(files: &mut GameFiles, name: &str) -> Option<u32> {
    unit_defs(files).iter().position(|d| d.name == name.to_ascii_lowercase()).map(|i| i as u32 + 1)
}

fn unit_defs(files: &mut GameFiles) -> Vec<Def> {
    const COPYRIGHT: &str = "Copyright 0000 Humongous Entertainment. All rights reserved.";
    let mut out: Vec<Def> = Vec::new();
    for name in files.list("units") {
        if !name.to_ascii_lowercase().ends_with(".fbi") {
            continue;
        }
        let Some(b) = files.read(&format!("units/{}", name)) else { continue };
        let t = text_of(&b);
        let ver: f64 = key_value(&t, "version").and_then(|v| v.parse().ok()).unwrap_or(0.0);
        let major = ver as i32;
        let minor = ((ver - major as f64) * 10.0) as i32;
        if !(major < 3 || (major == 3 && minor <= 1)) {
            continue;
        }
        let Some(mut c) = key_value(&t, "copyright") else { continue };
        if c.len() > 79 {
            continue;
        }
        if c.len() >= 14 && c.is_char_boundary(10) && c.is_char_boundary(14) {
            c.replace_range(10..14, "0000");
        }
        if c != COPYRIGHT {
            continue;
        }
        let Some(un) = key_value(&t, "unitname") else { continue };
        let md = key_value(&t, "maxdamage").and_then(|v| v.parse().ok()).unwrap_or(1000);
        out.push(Def { name: un.to_ascii_lowercase(), max_damage: md });
    }
    out.sort_by(|a, b| a.name.cmp(&b.name));
    out
}

/// (name, commander) of each side of gamedata/sidedata.tdf, by index.
fn sides(files: &mut GameFiles) -> Vec<(String, String)> {
    let mut v: Vec<(String, String)> = Vec::new();
    let Some(b) = files.read("gamedata/sidedata.tdf") else { return v };
    let t = text_of(&b);
    let mut cur: Option<usize> = None;
    for line in t.lines() {
        let l = line.trim();
        if let Some(rest) = l.strip_prefix('[') {
            let sec = rest.split(']').next().unwrap_or("").to_ascii_lowercase();
            cur = sec.strip_prefix("side").and_then(|n| n.parse::<usize>().ok());
            if let Some(i) = cur {
                while v.len() <= i {
                    v.push((String::new(), String::new()));
                }
            }
        } else if let (Some(i), Some((k, val))) = (cur, l.split_once('=')) {
            let val = val.split(';').next().unwrap_or("").trim().to_string();
            match k.trim().to_ascii_lowercase().as_str() {
                "name" => v[i].0 = val,
                "commander" => v[i].1 = val,
                _ => {}
            }
        }
    }
    v
}

/// The start positions of a map's .ota, `StartPos1` first, in world pixels.
fn start_positions(ota: &str) -> Vec<Option<(i32, i32)>> {
    let low = ota.to_ascii_lowercase();
    let mut out: Vec<Option<(i32, i32)>> = Vec::new();
    let pat = "specialwhat=startpos";
    let mut at = 0;
    while let Some(i) = low[at..].find(pat) {
        let p = at + i + pat.len();
        let n: String = low[p..].chars().take_while(|c| c.is_ascii_digit()).collect();
        let end = low[p..].find('}').map(|e| p + e).unwrap_or(low.len());
        let seg = &low[p..end];
        let num = |k: &str| -> Option<i32> {
            let j = seg.find(k)? + k.len();
            seg[j..].trim_start().chars().take_while(|c| c.is_ascii_digit() || *c == '-').collect::<String>().parse().ok()
        };
        if let (Ok(n), Some(x), Some(z)) = (n.parse::<usize>(), num("xpos="), num("zpos=")) {
            if n >= 1 {
                while out.len() < n {
                    out.push(None);
                }
                out[n - 1] = Some((x, z));
            }
        }
        at = end.max(p);
    }
    out
}

impl FakeSim {
    pub fn new() -> FakeSim {
        FakeSim::default()
    }

    fn command(&mut self, p: &[u8]) {
        let w = |o: usize| -> i32 { p.get(o..o + 4).map(|s| i32::from_le_bytes([s[0], s[1], s[2], s[3]])).unwrap_or(0) };
        if p.len() < 112 || w(0) as u32 != ORDERS_GROUP_COMMAND {
            return;
        }
        let first_ref = w(4) as u32;
        if first_ref < UNIT_REF_BASE {
            return;
        }
        let first = (first_ref - UNIT_REF_BASE) / UNIT_REF_STEP;
        let (mode, ty, has_pos) = (w(8), w(12), w(24));
        // mode 1 is the default order of a click, mode 2 the move order; a position with no unit target makes a move
        let dest = if (mode == 1 || mode == 2) && has_pos != 0 { Some((w(28), w(36))) } else { None };
        let stop = mode == 0 && ty == 45;
        if dest.is_none() && !stop {
            return;
        }
        for u in self.units.iter_mut() {
            let k = (u.id as u32).wrapping_sub(first);
            if k < 512 && w(48 + 4 * (k as usize / 32)) as u32 >> (k % 32) & 1 != 0 {
                u.dest = dest;
            }
        }
    }

    fn advance(&mut self) {
        let Some(tnt) = self.tnt.as_ref() else { return };
        let (maxx, maxz) = ((tnt.width * 16) as i64, (tnt.height * 16) as i64);
        for u in self.units.iter_mut() {
            u.moved = false;
            let Some((dx, dz)) = u.dest else { continue };
            let (ex, ez) = ((dx as i64) - u.x as i64, (dz as i64) - u.z as i64);
            let dist = ((ex * ex + ez * ez) as f64).sqrt();
            // turn toward the point (heading 0 faces +z, the way the screen's bottom is)
            if dist > 0.0 {
                let want = ((ex as f64).atan2(ez as f64) / (2.0 * std::f64::consts::PI) * 65536.0).round() as i64 as i32;
                let diff = ((want - u.heading as i32) as i16) as i32;
                u.heading = (u.heading as i32 + diff.clamp(-TURN, TURN)) as i16;
            }
            if dist <= SPEED as f64 {
                u.x = dx;
                u.z = dz;
                u.dest = None;
            } else {
                u.x += (ex as f64 / dist * SPEED as f64) as i32;
                u.z += (ez as f64 / dist * SPEED as f64) as i32;
                u.moved = true;
            }
            u.x = u.x.clamp(0, (maxx << 16).min(i32::MAX as i64) as i32);
            u.z = u.z.clamp(0, (maxz << 16).min(i32::MAX as i64) as i32);
        }
        self.tick += 1;
    }
}

impl MatchSource for FakeSim {
    fn start(&mut self, setup: &MatchSetup, game: &mut GameFiles) -> Result<(), String> {
        let tnt_bytes = game
            .read(&format!("maps/{}.tnt", setup.map))
            .ok_or_else(|| format!("no map file maps/{}.tnt in the game's files", setup.map))?;
        let tnt = Tnt::parse(tnt_bytes).ok_or("the map's TNT file is cut short")?;
        let ota = game.read(&format!("maps/{}.ota", setup.map)).map(|b| text_of(&b)).unwrap_or_default();
        let starts = start_positions(&ota);
        let defs = unit_defs(game);
        let side_table = sides(game);
        let (mw, mh) = ((tnt.width * 16) as i32, (tnt.height * 16) as i32);

        self.slots.clear();
        self.units.clear();
        self.tick = 0;
        self.local = setup.local_player;
        self.game_type = if setup.game_type == 0 { 2 } else { setup.game_type as u8 };
        self.first_write = true;
        let mut nth = 0usize;
        for (i, p) in setup.players.iter().enumerate().take(MAX_PLAYERS) {
            let active = p.controller != 0;
            let mut side = p.side;
            if side < 0 {
                side = side_table.iter().position(|(n, _)| n.eq_ignore_ascii_case(&p.side_name)).unwrap_or(0) as i32;
            }
            self.slots.push(Slot {
                active,
                kind: if p.controller == 2 { 1 } else { 2 },
                side: side as u8,
                color: p.color as u8,
                metal: p.metal as f32,
                energy: p.energy as f32,
            });
            if !active {
                continue;
            }
            let com = side_table.get(side as usize).map(|s| s.1.to_ascii_lowercase()).filter(|s| !s.is_empty()).unwrap_or_else(|| {
                if side == 1 { "corcom".into() } else { "armcom".into() }
            });
            let di = defs.iter().position(|d| d.name == com).ok_or_else(|| format!("no unit definition {}", com))?;
            // the start position of this player's number, else a place on the map for each number
            let (x, z) = starts.get(nth).copied().flatten().unwrap_or_else(|| {
                let f = [(1, 2), (3, 2), (2, 1), (2, 3), (1, 1), (3, 3), (1, 3), (3, 1), (2, 2), (1, 2)][nth.min(9)];
                (mw * f.0 / 4, mh * f.1 / 4)
            });
            let (x, z) = (x.clamp(32, mw - 32), z.clamp(32, mh - 32));
            nth += 1;
            self.units.push(FUnit {
                id: (i * SLOTS) as u16,
                def: (di + 1) as u16,
                owner: i as u8,
                x: x << 16,
                z: z << 16,
                heading: 0,
                health: defs[di].max_damage.clamp(1, 32767) as i16,
                dest: None,
                moved: false,
            });
        }
        if !self.slots.get(self.local).map(|s| s.active).unwrap_or(false) {
            return Err("the local player's slot is not active".into());
        }
        self.tnt = Some(tnt);
        Ok(())
    }

    fn step(&mut self, steps: u32, commands: &[Vec<u8>], _mem: &mut [u8]) {
        for c in commands {
            self.command(c);
        }
        for _ in 0..steps {
            self.advance();
        }
    }

    fn write_view(&mut self, viewer: u32, mem: &mut [u8]) -> (u32, bool) {
        let Some(tnt) = self.tnt.as_ref() else { return (self.tick, false) };
        let Some(mut w) = ViewWriter::new(mem) else { return (self.tick, false) };
        let (cw, ch) = (tnt.width as u32, tnt.height as u32);
        let (gw, gh) = (cw / 2, ch / 2);
        if self.first_write {
            self.first_write = false;
            w.clear_all();
            w.set_version(3, 2);
            w.set_game_type(self.game_type);
            w.set_commander_death(1);
            w.set_sight_options(0);
            w.set_max_units(SLOTS as u16);
            w.set_map(cw, ch, gw, gh, cw * 16, ch * 16, cw * 16, ch * 16);
            w.set_sea_level(tnt.sea);
            w.set_speed(10, 10);
            w.fill_sight(gw as usize, gh as usize, SIGHT_IN_SIGHT);
            for (i, s) in self.slots.iter().enumerate() {
                w.set_player(
                    i,
                    &PlayerRow {
                        active: s.active,
                        kind: s.kind,
                        side: s.side,
                        color: s.color,
                        allied: i == self.local,
                        first_unit: (i * SLOTS) as u16,
                        unit_slots: SLOTS as u32,
                        unit_count: self.units.iter().filter(|u| u.owner as usize == i).count() as u16,
                        metal: s.metal,
                        energy: s.energy,
                        metal_capacity: 1000.0,
                        energy_capacity: 1000.0,
                        ..Default::default()
                    },
                );
            }
        }
        w.set_tick(self.tick);
        w.set_viewer(viewer as u8, viewer as u8);
        let rows: Vec<UnitRow> = self
            .units
            .iter()
            .map(|u| {
                let own = u.owner as u32 == viewer;
                let gy = tnt.ground(u.x, u.z).max(0);
                UnitRow {
                    id: u.id,
                    def_index: u.def,
                    owner: u.owner,
                    relation: if own { REL_OWN | REL_CONTROLLED | REL_SELECTABLE } else { 0 },
                    ground: true,
                    flags: UNIT_ALIVE | UNIT_ON_GROUND | if own { UNIT_SELECTABLE } else { 0 },
                    x: u.x,
                    y: gy << 16,
                    z: u.z,
                    heading: u.heading,
                    health: u.health,
                    build_left: 0.0,
                    immobile: false,
                    moved: u.moved,
                    ..Default::default()
                }
            })
            .collect();
        w.set_units(&rows);
        (self.tick, false)
    }
}
