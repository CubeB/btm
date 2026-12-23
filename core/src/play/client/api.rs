//! The functions and definitions a client script sees (`specs/client-lua.md`, sections 4.3 to 4.5), but the drawing ones (`draw.rs`).
use super::lua::{Arg, Enc};
use super::{draw, fx, ground, map_size, offered, read_file, running, say, test_sites, word, FeatureFile, State, BOXED, COVERED, DIALOG, MAX_ACTIONS, MAX_ACTION_WORDS, MAX_COMMANDS, RIGHT_CLICK, SCALE, TYPING, ZOOM};
use crate::play::host::{Host, VIEW_BASE};
use crate::play::layout_gen as L;
use crate::play::machine::{host, view_files};
use crate::play::mem::Mem;
use crate::play::present::{otherimp, unit_ref, Request};
use crate::play::routes::kind as K;
use crate::play::view::layout::{PlayerView as PV, ViewBlip, ViewDebris, ViewFeature, ViewOrder, ViewPlayer, ViewProjectile, ViewUnit};
use crate::play::view::tables::{self, Tables};
use crate::wasm::{Caller, Error};

pub enum Fail {
    /// An error the script can catch.
    Lua(String),
    /// The match's own failure, or a trap.
    Trap(Error),
}

pub type Out<T = ()> = Result<T, Fail>;
type C<'a, 'b> = &'a mut Caller<'b, Host>;
type Api = fn(&mut Caller<'_, Host>, &[Arg], &mut Enc) -> Out;

pub fn bad<T>(text: impl Into<String>) -> Out<T> {
    Err(Fail::Lua(text.into()))
}

/// The API by name. A name that ends in `=` is a value read once at the start, one that ends in `[]` a table whose entries are made
/// when they are first read, and one that ends in `{}` a function whose tables are of named values (`Arg::Fields`).
pub const NAMES: &[(&str, Api)] = &[
    ("Client.startTick=", |c, _, o| {
        let cl = running(host(c)).0;
        o.int(cl.mods[cl.cur].start_tick);
        Ok(())
    }),
    ("Client.late=", |c, _, o| {
        let cl = running(host(c)).0;
        o.bool(cl.mods[cl.cur].start_tick > 1);
        Ok(())
    }),
    ("Client.tick", |c, _, o| {
        o.int(vw(&host(c).mem, PV::tick));
        Ok(())
    }),
    ("Client.time", |c, _, o| {
        o.int(running(host(c)).0.clock.elapsed().as_millis() as i64);
        Ok(())
    }),
    ("Client.setting", |c, a, o| {
        let n = int(a, 0)?;
        let cl = running(host(c)).0;
        match usize::try_from(n as i64 - 1).ok().and_then(|i| cl.mods[cl.cur].def.settings.get(i)) {
            Some(s) => o.int(s.word as i32),
            None => o.nil(),
        };
        Ok(())
    }),
    ("Client.file", |c, a, o| {
        match read_file(c, text(a, 0)?)? {
            Some(d) => o.str(&d),
            None => o.nil(),
        };
        Ok(())
    }),
    ("Client.save", |c, a, o| {
        let t = text(a, 0)?;
        let cl = running(host(c)).0;
        o.bool(cl.saves.put(&cl.mods[cl.cur].def.name, t));
        Ok(())
    }),
    ("Client.saved", |c, _, o| {
        let cl = running(host(c)).0;
        match cl.saves.get(&cl.mods[cl.cur].def.name) {
            Some(t) => o.str(&t),
            None => o.nil(),
        };
        Ok(())
    }),
    ("Client.sound", super::sounds::sound),
    ("Client.log", |c, a, _| {
        let t = String::from_utf8_lossy(text(a, 0)?).replace(['\n', '\r'], " ");
        let cl = running(host(c)).0;
        say(&cl.mods[cl.cur].def.name, &t);
        Ok(())
    }),
    ("Client.held", |c, a, o| {
        let k = int(a, 0)?;
        o.bool(usize::try_from(k).ok().and_then(|k| running(host(c)).0.held.get(k).copied()).unwrap_or(false));
        Ok(())
    }),
    ("View.units", units),
    ("View.contacts", contacts),
    ("View.projectiles", projectiles),
    ("View.explosions", explosions),
    ("View.deaths", deaths),
    ("View.hits", hits),
    ("View.features", features),
    ("View.orders", orders),
    ("View.player", |c, _, o| {
        o.int(host(c).mem.r8(VIEW_BASE + PV::viewer as u32) as i32);
        Ok(())
    }),
    ("View.players", players),
    ("View.sight", |c, a, o| {
        let (x, z) = (int(a, 0)?, int(a, 1)?);
        let h = host(c);
        o.int(sight(h, x, z) as i32);
        Ok(())
    }),
    ("View.sightGrid", |c, _, o| {
        let (g, w, d) = sight_grid(&host(c).mem);
        o.str(&g).int(w as i32).int(d as i32);
        Ok(())
    }),
    ("Map.size", |c, _, o| {
        let m = host(c).mem;
        let (w, d) = map_size(&m);
        o.int(w).int(d).int(vw(&m, PV::seaLevel));
        Ok(())
    }),
    ("Map.height", |c, a, o| {
        o.int(ground(host(c), int(a, 0)?, int(a, 1)?));
        Ok(())
    }),
    ("Map.metal", |c, a, o| {
        let (cx, cz, w, d) = (int(a, 0)?, int(a, 1)?, int(a, 2)?, int(a, 3)?);
        if w < 0 || d < 0 || w as i64 * d as i64 > 4_194_304 {
            return bad("the rectangle's size is out of range");
        }
        let h = host(c);
        let (mw, md) = map_size(&h.mem);
        let cells = h.blk(h.g32(L::Game::cells));
        let mut out = Vec::with_capacity((w * d) as usize);
        for z in (0..d as i64).map(|i| cz as i64 + i) {
            for x in (0..w as i64).map(|i| cx as i64 + i) {
                let inside = (0..mw as i64).contains(&x) && (0..md as i64).contains(&z);
                out.push(if inside { h.mem.r8(cells + (z * mw as i64 + x) as u32 * L::Cell::SIZE + L::Cell::metal) } else { 0 });
            }
        }
        o.str(&out);
        Ok(())
    }),
    ("Map.lava", |c, _, o| {
        o.bool(fx::lava(host(c)));
        Ok(())
    }),
    ("UnitDefs[]", unit_def),
    ("WeaponDefs[]", weapon_def),
    ("FeatureDefs[]", feature_def),
    ("UI.state", ui_state),
    ("UI.selection", |c, _, o| {
        o.ints(&running(host(c)).0.state.selection);
        Ok(())
    }),
    ("UI.select", |c, a, _| {
        let list = ints(a, 0)?;
        if list.len() > 5000 {
            return bad("more than 5000 units");
        }
        queue(c, 1, list)
    }),
    ("UI.camera", |c, a, _| queue(c, 2, &[int(a, 0)?, int(a, 1)?])),
    ("UI.scale", |c, a, _| scale(c, SCALE, &[thousandths(a, 0)?])),
    ("UI.zoom", |c, a, _| {
        let z = thousandths(a, 0)?;
        match (opt_int(a, 1)?, opt_int(a, 2)?) {
            (Some(x), Some(y)) => scale(c, ZOOM, &[z, x, y]),
            (None, None) => scale(c, ZOOM, &[z]),
            _ => bad("a place needs both x and y"),
        }
    }),
    ("UI.mode", |c, a, _| {
        let mode = mode(a, 0)?;
        let ty = opt_int(a, 1)?.unwrap_or(0);
        if mode == 14 && !is_type(host(c), ty) {
            return bad("the build mode needs a unit type");
        }
        queue(c, 3, &[mode, ty])
    }),
    ("UI.cover", |c, a, _| {
        let on = flag(a, 0);
        let rect = match a.get(1) {
            None | Some(Arg::Nil) => None,
            _ => Some([coord(a, 1)?, coord(a, 2)?, coord(a, 3)?, coord(a, 4)?]),
        };
        if rect.is_some_and(|r| r[2] <= 0 || r[3] <= 0) {
            return bad("the rectangle is empty");
        }
        let cl = running(host(c)).0;
        let m = &mut cl.mods[cl.cur];
        (m.cover, m.map_rect) = (on, rect.filter(|_| on));
        Ok(())
    }),
    ("UI.pointAt", |c, a, _| {
        if matches!(a.first(), None | Some(Arg::Nil)) {
            return queue(c, 5, &[]);
        }
        let p = [pixel(a, 0)?, pixel(a, 1)?, pixel(a, 2)?, opt_int(a, 3)?.unwrap_or(-1)];
        queue(c, 4, &p)
    }),
    ("UI.toScreen", |c, a, o| {
        let (x, y, z) = (int(a, 0)? as i64, int(a, 1)? as i64, int(a, 2)? as i64);
        let (sx, sy) = to_screen(&running(host(c)).0.state, x, y, z);
        o.int(sx).int(sy);
        Ok(())
    }),
    ("Order.give", |c, a, o| {
        let mode = mode(a, 1)?;
        if mode == 11 || mode == 14 {
            return bad("the mode is not a group order's");
        }
        let (x, _, z) = (int(a, 2)?, int(a, 3)?, int(a, 4)?);
        let (target, queue) = (opt_int(a, 5)?, flag(a, 6));
        let h = host(c);
        let ok = in_map(h, x, z) && target.is_none_or(|t| shown(&h.mem, t) || is_contact(&h.mem, t));
        let ok = ok && {
            let y = ground(h, x, z).max(vw(&h.mem, PV::seaLevel));
            let g = Group { kind: K::ORDERS_GROUP_COMMAND, mode, ty: 0, queue, target, place: Some([x << 16, y << 16, z << 16]), p0: 0 };
            group(c, a, g)?
        };
        o.bool(ok);
        Ok(())
    }),
    ("Order.stop", |c, a, o| {
        const STOP: i32 = 45;
        let g = Group { kind: K::ORDERS_GROUP_COMMAND, mode: 0, ty: STOP, queue: false, target: None, place: None, p0: 0 };
        o.bool(group(c, a, g)?);
        Ok(())
    }),
    ("Order.build", |c, a, o| {
        let (ty, cx, cz, queue) = (unit_type(c, a, 1)?, int(a, 2)?, int(a, 3)?, flag(a, 4));
        let (w, d) = map_size(&host(c).mem);
        if !(0..w).contains(&cx) || !(0..d).contains(&cz) {
            o.bool(false);
            return Ok(());
        }
        let Some(&(true, y)) = test_sites(c, ty, &[(cx, cz)])?.first() else {
            o.bool(false);
            return Ok(());
        };
        let h = host(c);
        let (fx, fz) = footprint(h, ty);
        let place = Some([(fx + 2 * cx) << 19, y << 16, (fz + 2 * cz) << 19]);
        let g = Group { kind: K::ORDERS_GROUP_BUILD, mode: 0, ty: 0, queue, target: None, place, p0: ty };
        o.bool(group(c, a, g)?);
        Ok(())
    }),
    ("Order.produce", |c, a, o| {
        let (unit, ty, n) = (int(a, 0)?, unit_type(c, a, 1)?, int(a, 2)?);
        if !(-1000..=1000).contains(&n) {
            return bad("the count is out of range");
        }
        if n == 0 || !controlled(&host(c).mem).contains(&unit) || offered(c, 0, ty, None, None, &[unit])?.is_empty() {
            o.bool(false);
            return Ok(());
        }
        let h = host(c);
        let mut p = vec![0u8; 44];
        put(&mut p, 0, K::ORDERS_QUEUE_BUILD as i32);
        put(&mut p, 4, unit_ref(unit as u32) as i32);
        put(&mut p, 8, n);
        let name = cstr(&h.mem, def_at(h, ty) + L::UnitDef::unitname, 31);
        p[12..12 + name.len()].copy_from_slice(&name);
        o.bool(send(h, p)?);
        Ok(())
    }),
    ("Site.test", |c, a, o| {
        let (ty, flat) = (unit_type(c, a, 0)?, ints(a, 1)?);
        if flat.len() % 2 != 0 || flat.len() > 512 {
            return bad("the sites are not a flat list of at most 256 pairs");
        }
        let (w, d) = map_size(&host(c).mem);
        let all: Vec<(i32, i32)> = flat.chunks_exact(2).map(|s| (s[0], s[1])).collect();
        let on_map = |s: &(i32, i32)| (0..w).contains(&s.0) && (0..d).contains(&s.1);
        let sites: Vec<(i32, i32)> = all.iter().copied().filter(on_map).collect();
        let mut got = test_sites(c, ty, &sites)?.into_iter();
        let (valid, heights): (Vec<i32>, Vec<i32>) =
            all.iter().map(|s| if on_map(s) { got.next().map_or((0, 0), |(v, y)| (v as i32, y)) } else { (0, 0) }).unzip();
        o.bools(&valid).ints(&heights);
        Ok(())
    }),
    ("Draw.fill", draw::fill),
    ("Draw.rect", draw::rect),
    ("Draw.line", draw::line),
    ("Draw.circle", draw::circle),
    ("Draw.text", draw::text),
    ("Draw.clip", draw::clip),
    ("Draw.dots", draw::dots),
    ("Draw.image", draw::image),
    ("Draw.images", draw::images),
    ("Draw.site", draw::site),
    ("Draw.color", draw::color),
    ("Draw.nano", draw::nano),
    ("Draw.rgb", draw::rgb),
    ("Fx.light", fx::light),
    ("Fx.lights", fx::lights),
    ("Fx.ring", fx::ring),
    ("Fx.wake", fx::wake),
    ("Fx.wakes", fx::wakes),
    ("Fx.mark", fx::mark),
    ("Fx.marks", fx::marks),
    ("Fx.puff", fx::puff),
    ("Fx.puffs", fx::puffs),
    ("Fx.shadows", fx::shadows),
    ("Fx.crisp", fx::crisp),
    ("Fx.haze", fx::haze),
    ("Fx.hazes", fx::hazes),
    ("Fx.trail", fx::trail),
    ("Fx.trails", fx::trails),
    ("Fx.wind", fx::wind),
    ("Fx.gust", fx::gust),
    ("Fx.build", fx::build),
    ("Fx.grade{}", fx::grade),
    ("Fx.flare", fx::flare),
    ("Fx.shard", fx::shard),
    ("Fx.shards", fx::shards),
    ("Fx.case", fx::case),
    ("Fx.cases", fx::cases),
    ("Fx.lift", fx::lift),
    ("Fx.topple", fx::topple),
    ("Fx.topples", fx::topples),
    ("Fx.glow", fx::glow),
    ("Fx.water{}", fx::water),
    ("Fx.shake", fx::shake),
    ("Image.pcx", draw::image_pcx),
    ("Image.gaf", draw::image_gaf),
    ("Image.pixels", draw::image_pixels),
    ("Image.recolor", draw::image_recolor),
    ("Image.map", draw::image_map),
    ("Image.refresh", draw::image_refresh),
    ("Image.size", draw::image_size),
    ("Image.free", draw::image_free),
];

// ---- the arguments

fn number(a: &Arg) -> Option<i64> {
    match a {
        Arg::Int(v) => Some(*v),
        Arg::Float(f) if f.fract() == 0.0 && f.abs() < 9e15 => Some(*f as i64),
        _ => None,
    }
}

/// A scale, which the presentation brings into what it can show.
fn thousandths(a: &[Arg], i: usize) -> Out<i32> {
    let v = match a.get(i) {
        Some(Arg::Int(v)) => *v as f64,
        Some(Arg::Float(v)) => *v,
        _ => return bad(format!("argument {} is not a number", i + 1)),
    };
    if v > 0.0 { Ok((v * 1000.0).round().clamp(1.0, 1e6) as i32) } else { bad("a scale is above 0") }
}

pub fn int(a: &[Arg], i: usize) -> Out<i32> {
    match a.get(i).and_then(number).map(i32::try_from) {
        Some(Ok(v)) => Ok(v),
        _ => bad(format!("argument {} is not a 32-bit integer", i + 1)),
    }
}

pub fn opt_int(a: &[Arg], i: usize) -> Out<Option<i32>> {
    match a.get(i) {
        None | Some(Arg::Nil) => Ok(None),
        _ => int(a, i).map(Some),
    }
}

/// A place on the screen: far enough from the edge of 32 bits that sums of them don't pass it.
pub fn coord(a: &[Arg], i: usize) -> Out<i32> {
    match int(a, i)? {
        v @ -1_000_000..=1_000_000 => Ok(v),
        _ => bad(format!("argument {} is out of range", i + 1)),
    }
}

/// A world pixel in 16.16.
fn pixel(a: &[Arg], i: usize) -> Out<i32> {
    match int(a, i)? {
        v @ -32768..=32767 => Ok(v << 16),
        _ => bad(format!("argument {} is out of range", i + 1)),
    }
}

pub fn flag(a: &[Arg], i: usize) -> bool {
    !matches!(a.get(i), None | Some(Arg::Nil | Arg::Bool(false)))
}

pub fn text(a: &[Arg], i: usize) -> Out<&[u8]> {
    match a.get(i) {
        Some(Arg::Str(s)) => Ok(s),
        _ => bad(format!("argument {} is not a string", i + 1)),
    }
}

/// An empty table is a list of either kind.
pub fn ints(a: &[Arg], i: usize) -> Out<&[i32]> {
    match a.get(i) {
        Some(Arg::Ints(v)) => Ok(v),
        Some(Arg::Strs(v)) if v.is_empty() => Ok(&[]),
        _ => bad(format!("argument {} is not a list of 32-bit integers", i + 1)),
    }
}

fn mode(a: &[Arg], i: usize) -> Out<i32> {
    match int(a, i)? {
        m @ (1..=9 | 11..=14) => Ok(m),
        _ => bad("no such order mode"),
    }
}

pub fn is_type(h: &Host, ty: i32) -> bool {
    ty >= 1 && (ty as u32) < h.g32(L::Game::unitDefCount)
}

pub fn unit_type(c: C, a: &[Arg], i: usize) -> Out<i32> {
    let ty = int(a, i)?;
    if is_type(host(c), ty) {
        Ok(ty)
    } else {
        bad(format!("argument {} is not a unit type", i + 1))
    }
}

// ---- the view

fn vw(m: &Mem, at: usize) -> i32 {
    m.r32(VIEW_BASE + at as u32) as i32
}

fn rows(m: &Mem, count: usize, max: usize, base: usize, size: usize) -> Vec<u32> {
    let n = (vw(m, count).max(0) as usize).min(max);
    (0..n).map(|i| VIEW_BASE + (base + size * i) as u32).collect()
}

/// The bit of a unit's relation that marks it unseen.
const UNSEEN: u8 = 16;

fn tables(m: &Mem) -> Tables {
    Tables::of_record(&m.read(VIEW_BASE + tables::RECORD as u32, 4 * tables::RECORD_WORDS))
}

const OWN_OR_CONTROLLED: u8 = 1 | 4;

/// The view's units but those it marks unseen.
pub fn unit_rows(m: &Mem) -> Vec<u32> {
    let t = tables(m);
    let mut v = rows(m, PV::unitCount, t.units_n, t.units, ViewUnit::SIZE);
    v.retain(|r| relation(m, *r) & UNSEEN == 0);
    v
}

/// A unit's row among `unit_rows`. A script can ask for many units one by one, so this makes no list: the view has them by number.
fn unit_row(m: &Mem, id: i32) -> Option<u32> {
    let t = tables(m);
    let (mut from, mut to) = (0, (vw(m, PV::unitCount).max(0) as usize).min(t.units_n) as u32);
    while from < to {
        let mid = (from + to) / 2;
        let r = VIEW_BASE + t.units as u32 + ViewUnit::SIZE as u32 * mid;
        match (m.r16(r + ViewUnit::id as u32) as i32).cmp(&id) {
            std::cmp::Ordering::Equal => return (relation(m, r) & UNSEEN == 0).then_some(r),
            std::cmp::Ordering::Less => from = mid + 1,
            std::cmp::Ordering::Greater => to = mid,
        }
    }
    None
}

fn relation(m: &Mem, r: u32) -> u8 {
    m.r8(r + ViewUnit::relation as u32)
}

fn shown(m: &Mem, id: i32) -> bool {
    unit_row(m, id).is_some()
}

/// Whether a relation has the bits of a unit the player can select and command.
fn commands(relation: u8) -> bool {
    relation & 12 == 12
}

fn controlled(m: &Mem) -> Vec<i32> {
    unit_rows(m).into_iter().filter(|r| commands(relation(m, *r))).map(|r| m.r16(r + ViewUnit::id as u32) as i32).collect()
}

fn contact_rows(m: &Mem) -> Vec<u32> {
    const RADAR_OR_SONAR: u8 = 3;
    let units: std::collections::HashSet<u16> = unit_rows(m).into_iter().map(|r| m.r16(r + ViewUnit::id as u32)).collect();
    let t = tables(m);
    let mut v = rows(m, PV::blipCount, t.units_n, t.blips, ViewBlip::SIZE);
    v.retain(|r| m.r8(r + ViewBlip::flags as u32) & RADAR_OR_SONAR != 0 && !units.contains(&m.r16(r + ViewBlip::id as u32)));
    v
}

fn is_contact(m: &Mem, id: i32) -> bool {
    contact_rows(m).into_iter().any(|r| m.r16(r + ViewBlip::id as u32) as i32 == id)
}

fn grid(m: &Mem) -> (i32, i32) {
    (vw(m, PV::gridWidth).max(0), vw(m, PV::gridHeight).max(0))
}

/// A byte of the view's grid as 0, 1 or 2.
fn sight_of(byte: u8, line_of_sight: bool) -> u8 {
    match byte & 3 {
        0 => 0,
        _ if !line_of_sight => 2,
        s => s.min(2),
    }
}

fn line_of_sight(m: &Mem) -> bool {
    m.r16(VIEW_BASE + PV::sightOptions as u32) & 2 != 0
}

/// Whether a 16.16 point is in the player's sight, by the test the game's own effects are drawn by (`specs/presentation-battle.md`, 4.B.7).
pub fn point_seen(m: &Mem, p: [i32; 3]) -> bool {
    let [x, y, z] = p.map(|v| (v >> 16) as i16 as i32);
    let (w, d) = grid(m);
    let (cx, cz) = (x >> 5, (z - (y >> 1)) >> 5);
    if !(0..w).contains(&cx) || !(0..d).contains(&cz) {
        return false;
    }
    let at = (cz * w + cx) as usize;
    let byte = if at < PV::sight_N { m.r8(VIEW_BASE + (PV::sight + at) as u32) & 3 } else { 0 };
    if line_of_sight(m) { byte == 2 } else { byte != 0 }
}

/// The sight of the whole map, and its width and height. A row is of the ground's picture, where a point is at z - y / 2.
pub fn sight_grid(m: &Mem) -> (Vec<u8>, usize, usize) {
    let (w, d) = grid(m);
    let los = line_of_sight(m);
    let mut g = m.read(VIEW_BASE + PV::sight as u32, ((w * d) as usize).min(PV::sight_N));
    g.iter_mut().for_each(|b| *b = sight_of(*b, los));
    (g, w as usize, d as usize)
}

fn sight(h: &Host, x: i32, z: i32) -> u8 {
    if !in_map(h, x, z) {
        return 0;
    }
    let (w, d) = grid(&h.mem);
    if w == 0 || d == 0 {
        return 0;
    }
    let (cx, cz) = ((x >> 5).min(w - 1), ((z - (ground(h, x, z) >> 1)) >> 5).clamp(0, d - 1));
    sight_of(h.mem.r8(VIEW_BASE + (PV::sight + (cz * w + cx) as usize) as u32), line_of_sight(&h.mem))
}

fn in_map(h: &Host, x: i32, z: i32) -> bool {
    let (w, d) = map_size(&h.mem);
    (0..16 * w).contains(&x) && (0..16 * d).contains(&z)
}

/// A column: its name, whether it is of booleans, and a row's value.
type Column<'a> = (&'a str, bool, &'a dyn Fn(u32) -> i32);

fn columns(a: &Arg, rows: &[u32], known: &[Column], out: &mut Enc) -> Out {
    let empty = Vec::new();
    let names = match a {
        Arg::Strs(v) => v,
        Arg::Ints(v) if v.is_empty() => &empty,
        _ => return bad("the columns are not a list of names"),
    };
    out.map(names.len() + 1);
    out.key("n").int(rows.len() as i64);
    for n in names {
        let Some((name, is_bool, value)) = known.iter().find(|k| k.0.as_bytes() == n.as_slice()) else {
            return bad(format!("no column {}", String::from_utf8_lossy(n)));
        };
        let v: Vec<i32> = rows.iter().map(|r| value(*r)).collect();
        out.key(name);
        if *is_bool {
            out.bools(&v);
        } else {
            out.ints(&v);
        }
    }
    Ok(())
}

fn at(a: &[Arg], i: usize) -> &Arg {
    a.get(i).unwrap_or(&Arg::Nil)
}

fn units(c: C, a: &[Arg], o: &mut Enc) -> Out {
    if let Arg::Strs(names) = at(a, 0) {
        if names.iter().any(|n| n == b"speed") {
            running(host(c)).0.fx.deaths.watched = true;
        }
    }
    let h: &Host = host(c);
    let moves = h.client.as_deref().map(|cl| &cl.fx.deaths);
    let m = h.mem;
    let byte = |f: usize| move |r: u32| m.r8(r + f as u32) as i32;
    let half = |f: usize| move |r: u32| m.r16(r + f as u32) as i32;
    let place = |f: usize| move |r: u32| m.r32(r + f as u32) as i32 >> 16;
    let is = |bits: u8| move |r: u32| (relation(&m, r) & bits == bits) as i32;
    // what the interface's own panel shows of another player's unit
    let ours = |r: u32| relation(&m, r) & OWN_OR_CONTROLLED != 0;
    let hides = |r: u32| super::deaths::hides_damage(h, half(U::unitDefIndex)(r));
    use ViewUnit as U;
    let signed = |f: usize| move |r: u32| m.r16(r + f as u32) as i16 as i32;
    let known: [Column; 21] = [
        ("id", false, &half(U::id)),
        ("type", false, &half(U::unitDefIndex)),
        ("owner", false, &byte(U::owner)),
        ("x", false, &place(U::x)),
        ("y", false, &place(U::y)),
        ("z", false, &place(U::z)),
        ("heading", false, &half(U::heading)),
        ("pitch", false, &signed(U::pitch)),
        ("bank", false, &signed(U::bank)),
        ("flying", true, &|r| (m.r32(r + U::flags as u32) & 3 == 2) as i32),
        ("speed", false, &|r| moves.map_or(0, |d| d.speed(half(U::id)(r)))),
        ("moving", true, &|r| (byte(U::moved)(r) != 0) as i32),
        ("health", false, &|r| if ours(r) || !hides(r) { signed(U::health)(r).max(0) } else { -1 }),
        ("kills", false, &|r| if ours(r) { half(U::killCount)(r) } else { 0 }),
        ("own", true, &is(1)),
        ("allied", true, &is(2)),
        ("selectable", true, &is(12)),
        ("building", true, &|r| (m.rf32(r + U::buildLeft as u32) != 0.0) as i32),
        ("built", false, &|r| ((1.0 - m.rf32(r + U::buildLeft as u32) as f64).clamp(0.0, 1.0) * 1000.0) as i32),
        ("group", false, &byte(U::group)),
        ("order", false, &|r| if ours(r) { byte(U::orderKind)(r) } else { 0 }),
    ];
    columns(at(a, 0), &unit_rows(&m), &known, o)
}

fn contacts(c: C, a: &[Arg], o: &mut Enc) -> Out {
    let m = host(c).mem;
    let place = |f: usize| move |r: u32| m.r32(r + f as u32) as i32 >> 16;
    use ViewBlip as B;
    let known: [Column; 6] = [
        ("id", false, &|r| m.r16(r + B::id as u32) as i32),
        ("owner", false, &|r| m.r8(r + B::owner as u32) as i32),
        ("x", false, &place(B::x)),
        ("y", false, &place(B::y)),
        ("z", false, &place(B::z)),
        ("sonar", true, &|r| (m.r8(r + B::flags as u32) & 3 == 2) as i32),
    ];
    columns(at(a, 0), &contact_rows(&m), &known, o)
}

pub fn weapon_at(h: &Host, k: u32) -> u32 {
    h.game + L::Game::weapons + L::WeaponDef::SIZE * k
}

/// A weapon's shot kind, or -1 for no weapon.
pub fn shot_kind(h: &Host, weapon: u16) -> i32 {
    if weapon < 256 { h.mem.r8(weapon_at(h, weapon as u32) + L::WeaponDef::shotKind) as i32 } else { -1 }
}

fn projectiles(c: C, a: &[Arg], o: &mut Enc) -> Out {
    let h: &mut Host = host(c);
    let ui = running(h).0.ground.interface.clone();
    let h: &Host = h;
    let m = h.mem;
    let place = |f: usize| move |r: u32| m.r32(r + f as u32) as i32 >> 16;
    use ViewProjectile as P;
    let weapon = |r: u32| m.r16(r + P::weaponIndex as u32);
    let start_seen = |r: u32| point_seen(&m, [P::startX, P::startY, P::startZ].map(|f| m.r32(r + f as u32) as i32));
    // a start out of sight would tell where a hidden unit stands
    let start = |f: usize, own: usize| move |r: u32| place(if start_seen(r) { f } else { own })(r);
    let known: [Column; 12] = [
        ("own", true, &|r| (m.r8(r + P::owner as u32) == m.r8(VIEW_BASE + PV::viewer as u32)) as i32),
        ("weapon", false, &|r| weapon(r) as i32),
        ("x", false, &place(P::x)),
        ("y", false, &place(P::y)),
        ("z", false, &place(P::z)),
        ("kind", false, &|r| shot_kind(h, weapon(r))),
        ("startX", false, &start(P::startX, P::x)),
        ("startY", false, &start(P::startY, P::y)),
        ("startZ", false, &start(P::startZ, P::z)),
        ("startSeen", true, &|r| start_seen(r) as i32),
        ("tick", false, &|r| m.r32(r + P::spawnTick as u32) as i32),
        ("color", false, &|r| match shot_kind(h, weapon(r)) {
            fx::BEAM | fx::LIGHTNING => {
                let k = m.r8(weapon_at(h, weapon(r) as u32) + L::WeaponDef::colour);
                ui.as_ref().map_or(k, |t| t[k as usize]) as i32
            }
            _ => -1,
        }),
    ];
    columns(at(a, 0), &rows(&m, PV::projectileCount, PV::projectiles_N, PV::projectiles, P::SIZE), &known, o)
}

fn explosions(c: C, a: &[Arg], o: &mut Enc) -> Out {
    let h: &mut Host = host(c);
    let all = fx::explosions(h);
    let h: &Host = h;
    let m = h.mem;
    let lava = fx::lava(h);
    let ids: std::collections::HashMap<u32, i32> = all.iter().copied().collect();
    let rows: Vec<u32> = all.iter().map(|b| b.0).collect();
    use ViewDebris as D;
    let half = |f: usize| move |r: u32| m.r16(r + f as u32);
    let place = |f: usize| move |r: u32| m.r32(r + f as u32) as i32 >> 16;
    let known: [Column; 7] = [
        ("id", false, &|r| ids[&r]),
        ("x", false, &place(D::x)),
        ("y", false, &place(D::y)),
        ("z", false, &place(D::z)),
        ("frame", false, &|r| half(D::frame)(r) as i32),
        ("size", false, &|r| fx::picture_size(h, half(D::sprite)(r), half(D::frame)(r))),
        ("splash", true, &|r| fx::is_splash(half(D::sprite)(r), lava) as i32),
    ];
    columns(at(a, 0), &rows, &known, o)
}

/// The first call starts the watch, and has none yet.
fn deaths(c: C, a: &[Arg], o: &mut Enc) -> Out {
    let fx = &mut running(host(c)).0.fx;
    (fx.deaths.watched, fx.hits.watched) = (true, true);
    let (all, hits) = (&fx.deaths.now, &fx.hits);
    let of = |r: u32| &all[r as usize];
    let place = |i: usize| move |r: u32| of(r).place[i] >> 16;
    let known: [Column; 7] = [
        ("byMe", true, &|r| hits.struck(of(r)) as i32),
        ("id", false, &|r| of(r).id),
        ("type", false, &|r| of(r).ty),
        ("owner", false, &|r| of(r).owner),
        ("x", false, &place(0)),
        ("y", false, &place(1)),
        ("z", false, &place(2)),
    ];
    let rows: Vec<u32> = (0..all.len() as u32).collect();
    columns(at(a, 0), &rows, &known, o)
}

/// The first call starts the watch, as that of the deaths, which tell a hit that was a unit's last.
fn hits(c: C, a: &[Arg], o: &mut Enc) -> Out {
    let fx = &mut running(host(c)).0.fx;
    (fx.deaths.watched, fx.hits.watched) = (true, true);
    let all = &fx.hits.now;
    let of = |r: u32| &all[r as usize];
    let known: [Column; 8] = [
        ("x", false, &|r| of(r).place[0]),
        ("y", false, &|r| of(r).place[1]),
        ("z", false, &|r| of(r).place[2]),
        ("target", false, &|r| of(r).target),
        ("type", false, &|r| of(r).ty),
        ("weapon", false, &|r| of(r).weapon),
        ("damage", false, &|r| of(r).damage),
        ("kill", true, &|r| of(r).kill as i32),
    ];
    let rows: Vec<u32> = (0..all.len() as u32).collect();
    columns(at(a, 0), &rows, &known, o)
}

fn features(c: C, a: &[Arg], o: &mut Enc) -> Out {
    let h: &Host = host(c);
    let m = h.mem;
    use ViewFeature as F;
    let half = |f: usize| move |r: u32| m.r16(r + f as u32) as i32;
    let middle = |r: u32| {
        let (fx, fz) = match feature_at(h, half(F::featureIndex)(r)) {
            Some(d) => (m.r16(d + L::Feature::footprintX) as i32, m.r16(d + L::Feature::footprintZ) as i32),
            None => (1, 1),
        };
        (16 * half(F::cellX)(r) + 8 * fx, 16 * half(F::cellZ)(r) + 8 * fz)
    };
    let seen = |r: u32| sight(h, 16 * half(F::cellX)(r) + 8, 16 * half(F::cellZ)(r) + 8);
    let mut v = rows(&m, PV::featureCount, PV::features_N, PV::features, F::SIZE);
    v.retain(|r| seen(*r) != 0);
    let known: [Column; 7] = [
        ("type", false, &half(F::featureIndex)),
        ("cx", false, &half(F::cellX)),
        ("cz", false, &half(F::cellZ)),
        ("x", false, &|r| middle(r).0),
        ("y", false, &|r| ground(h, middle(r).0, middle(r).1)),
        ("z", false, &|r| middle(r).1),
        ("seen", true, &|r| (seen(r) == 2) as i32),
    ];
    columns(at(a, 0), &v, &known, o)
}

fn orders(c: C, a: &[Arg], o: &mut Enc) -> Out {
    let unit = int(a, 0)?;
    let m = host(c).mem;
    let v: Vec<u32> = match unit_row(&m, unit).filter(|r| relation(&m, *r) & OWN_OR_CONTROLLED != 0) {
        Some(r) => {
            let (first, n) = (m.r32(r + ViewUnit::firstOrder as u32) as usize, m.r32(r + ViewUnit::orderCount as u32) as usize);
            let t = tables(&m);
            (first..first.saturating_add(n).min(t.orders_n)).map(|i| VIEW_BASE + (t.orders + ViewOrder::SIZE * i) as u32).collect()
        }
        None => Vec::new(),
    };
    use ViewOrder as O;
    // the view holds the target's number + 1
    let target = |r: u32| m.r16(r + O::target as u32) as i32 - 1;
    let hidden = |r: u32| target(r) >= 0 && !shown(&m, target(r));
    let place = |f: usize| move |r: u32| if hidden(r) { 0 } else { m.r32(r + f as u32) as i32 >> 16 };
    let known: [Column; 6] = [
        ("kind", false, &|r| m.r8(r + O::kind as u32) as i32),
        ("type", false, &|r| m.r16(r + O::buildDefIndex as u32) as i32),
        ("target", false, &|r| if hidden(r) { -1 } else { target(r) }),
        ("x", false, &place(O::x)),
        ("y", false, &place(O::y)),
        ("z", false, &place(O::z)),
    ];
    columns(at(a, 1), &v, &known, o)
}

fn players(c: C, a: &[Arg], o: &mut Enc) -> Out {
    let m = host(c).mem;
    use ViewPlayer as P;
    let base = VIEW_BASE + PV::players as u32;
    let index = |r: u32| (r - base) / P::SIZE as u32;
    let byte = |f: usize| move |r: u32| m.r8(r + f as u32) as i32;
    let has = |f: usize| move |r: u32| m.rf32(r + f as u32) as i32;
    let v: Vec<u32> = (0..PV::players_N as u32).map(|i| base + P::SIZE as u32 * i).filter(|r| byte(P::active)(*r) != 0).collect();
    let known: [Column; 5] = [
        ("index", false, &|r| index(r) as i32),
        ("color", false, &byte(P::color)),
        ("allied", true, &byte(P::allied)),
        ("metal", false, &has(P::metal)),
        ("energy", false, &has(P::energy)),
    ];
    columns(at(a, 0), &v, &known, o)
}

// ---- the definitions

/// A table of keys whose number is known at its end.
#[derive(Default)]
struct Table {
    n: usize,
    e: Enc,
}

impl Table {
    fn key(&mut self, k: &str) -> &mut Enc {
        self.n += 1;
        self.e.key(k)
    }
    fn end(self, o: &mut Enc) -> Out {
        o.map(self.n);
        o.0.extend(self.e.0);
        Ok(())
    }
}

fn cstr(m: &Mem, at: u32, max: usize) -> Vec<u8> {
    let mut b = m.read(at, max);
    b.truncate(b.iter().position(|c| *c == 0).unwrap_or(max));
    b
}

/// The bytes of a file of the player's namespace, or of the simulation's.
pub fn file(h: &mut Host, path: &[u8], players: bool) -> Option<Vec<u8>> {
    let path: Vec<u8> = path.iter().map(|b| if *b == b'/' { b'\\' } else { *b }).collect();
    let f = h.files.as_mut()?;
    f.set_viewing(players);
    let got = match f.load(&path) {
        files::vfs::LoadOutcome::Data(d) => Some(d),
        _ => None,
    };
    view_files(h);
    got
}

/// The custom keys of a unit type or a weapon, from the match's mod region (`specs/mods.md`).
fn custom(h: &Host, weapon: bool, k: u32, t: &mut Table) {
    let m = &h.mem;
    let list = h.mod_region.as_deref().map(|r| r.base).map_or(0, |base| {
        let table = m.r32(base + if weapon { 52 } else { 48 });
        if table != 0 && k < m.r32(table) { m.r32(table + 4 + 4 * k) } else { 0 }
    });
    let n = if list == 0 { 0 } else { m.r32(list) };
    let e = t.key("custom");
    e.map(n as usize);
    for i in 0..n {
        let at = list + 4 + 16 * i;
        e.str(&m.read(m.r32(at), m.r32(at + 4) as usize)).str(&m.read(m.r32(at + 8), m.r32(at + 12) as usize));
    }
}

pub fn def_at(h: &Host, ty: i32) -> u32 {
    h.blk(h.g32(L::Game::defs)) + L::UnitDef::SIZE * ty as u32
}

/// A unit type's footprint in cells.
pub fn footprint(h: &Host, ty: i32) -> (i32, i32) {
    let d = def_at(h, ty);
    (h.mem.r16(d + L::UnitDef::footprintx) as i32, h.mem.r16(d + L::UnitDef::footprintz) as i32)
}

/// The width and length in pixels of a unit type's model at rest, from the pieces the match has loaded: over the corners of its faces,
/// but for those of fewer than 3 and each piece's selection face, which the load makes its first.
fn model_size(h: &Host, ty: i32) -> Option<(i32, i32)> {
    use L::Object3do as O;
    const MOST: usize = 4096;
    let m = &h.mem;
    let types = h.g32(L::Game::types);
    if types == 0 {
        return None;
    }
    let (mut low, mut high) = ([i64::MAX; 2], [i64::MIN; 2]);
    let mut left = vec![(m.r32(h.blk(types) + 4 * ty as u32), [0i64; 2])];
    let mut walked = 0;
    while let Some((node, from)) = left.pop() {
        if node == 0 || !m.ok(node, O::SIZE as usize) {
            continue;
        }
        walked += 1;
        if walked > MOST {
            return None;
        }
        left.push((m.r32(node + O::sibling), from));
        let place = [from[0] + m.r32(node + O::box_x) as i32 as i64, from[1] + m.r32(node + O::box_z) as i32 as i64];
        left.push((m.r32(node + O::child), place));
        let (points, faces, n) = (m.r32(node + O::vertices), m.r32(node + O::faces), m.r32(node + O::faceCount).min(MOST as u32));
        let first = (m.r32(node + O::firstFace) as i32 != -1) as u32;
        for f in (first..n).map(|k| faces + L::PieceFrame::SIZE * k) {
            let (count, corners) = (m.r32(f + L::PieceFrame::count), m.r32(f + L::PieceFrame::indices));
            if !(3..=MOST as u32).contains(&count) {
                continue;
            }
            for v in (0..count).map(|k| points + 12 * m.r16(corners + 2 * k) as u32) {
                for (i, at) in [v, v + 8].into_iter().enumerate() {
                    let p = place[i] + m.r32(at) as i32 as i64;
                    (low[i], high[i]) = (low[i].min(p), high[i].max(p));
                }
            }
        }
    }
    let size = |i: usize| i32::try_from((high[i] - low[i] + 0xffff) >> 16).ok();
    if low[0] > high[0] { None } else { Some((size(0)?, size(1)?)) }
}

pub fn feature_at(h: &Host, k: i32) -> Option<u32> {
    (k >= 0 && (k as u32) < h.g32(L::Game::featureCount)).then(|| h.blk(h.g32(L::Game::features)) + L::Feature::SIZE * k as u32)
}

fn key_of(a: &[Arg]) -> i32 {
    a.first().and_then(number).and_then(|v| i32::try_from(v).ok()).unwrap_or(-1)
}

fn unit_def(c: C, a: &[Arg], o: &mut Enc) -> Out {
    let k = key_of(a);
    let h = host(c);
    if !is_type(h, k) {
        o.nil();
        return Ok(());
    }
    use L::UnitDef as U;
    let (m, d) = (h.mem, def_at(h, k));
    let unitname = cstr(&m, d + U::unitname, 32);
    if !running(h).0.categories.contains_key(&(k as u32)) {
        let path = [b"units\\", unitname.as_slice(), b".fbi"].concat();
        let words = file(h, &path, false).and_then(|f| files::tdf::Document::parse(&f).ok()).and_then(|f| {
            let s = f.root().section("UNITINFO")?;
            Some(crate::play::eslots_ai::category_words(s.raw_value("category")?))
        });
        running(h).0.categories.insert(k as u32, words.unwrap_or_default());
    }
    let words = running(h).0.categories[&(k as u32)].clone();
    let half = |f: u32| m.r16(d + f) as i32;
    let mut t = Table::default();
    custom(h, false, k as u32, &mut t);
    t.key("name").str(&cstr(&m, d + U::name, 32));
    t.key("unitname").str(&unitname);
    t.key("description").str(&cstr(&m, d + U::description, 64));
    t.key("side").str(&cstr(&m, d + U::side, 8));
    for (name, f) in [
        ("footprintX", U::footprintx),
        ("footprintZ", U::footprintz),
        ("buildRange", U::buildRange),
        ("radar", U::radardistance),
        ("sonar", U::sonardistance),
        ("radarJammer", U::radardistancejam),
        ("sonarJammer", U::sonardistancejam),
        ("cloakDistance", U::mincloakdistance),
        ("sight", U::range),
        ("health", 506),
    ] {
        t.key(name).int(half(f));
    }
    t.key("energy").int(m.rf32(d + U::energyCost) as i32);
    t.key("metal").int(m.rf32(d + U::metalCost) as i32);
    t.key("extractsMetal").float(m.rf32(d + U::extractsMetal) as f64);
    let flags = m.r32(d + U::flags1);
    t.key("builder").bool(flags & 1 << 6 != 0);
    t.key("flying").bool(flags & 1 << 11 != 0);
    t.key("mobile").bool(m.r8(d + U::mobile) != 0);
    t.key("canHover").bool(flags & 1 << 12 != 0);
    t.key("floater").bool(flags & 1 << 19 != 0);
    t.key("amphibious").bool(flags & 1 << 21 != 0);
    let class = m.r32(d + U::movementclass);
    let class = if class == 0 { 0 } else { m.r32(h.blk(class) + L::MovementClass::name) };
    t.key("movementClass").str(&if class == 0 { Vec::new() } else { cstr(&m, class, 100) });
    t.key("waterline").int(m.r8(d + U::draft) as i32);
    t.key("minWaterDepth").int(half(U::minwaterdepth) as i16 as i32);
    t.key("modelHeight").int(half(U::modelMaxYHigh) as i16 as i32);
    let (width, length) = model_size(h, k).unwrap_or((16 * half(U::footprintx), 16 * half(U::footprintz)));
    t.key("modelWidth").int(width);
    t.key("modelLength").int(length);
    let weapons = h.game + L::Game::weapons;
    let armed: Vec<i32> = (0..3).map(|i| m.r32(d + U::weapons + 4 * i)).filter(|w| *w != 0).map(|w| (h.blk(w).wrapping_sub(weapons) / L::WeaponDef::SIZE) as i32).filter(|w| *w != 0).collect();
    t.key("weapons").ints(&armed);
    t.key("categories").map(words.len());
    for w in &words {
        t.e.str(&w.to_ascii_uppercase()).bool(true);
    }
    t.end(o)
}

fn weapon_def(c: C, a: &[Arg], o: &mut Enc) -> Out {
    use L::WeaponDef as W;
    let k = key_of(a);
    let h = host(c);
    if !(0..256).contains(&k) {
        o.nil();
        return Ok(());
    }
    let (m, d) = (h.mem, (h.game + L::Game::weapons) + W::SIZE * k as u32);
    let mut t = Table::default();
    custom(h, true, k as u32, &mut t);
    t.key("name").str(&cstr(&m, d + W::name, 32));
    t.key("range").int(m.r32(d + W::range) as i32);
    t.key("coverage").int(m.r32(d + W::coverage) as i32);
    t.key("area").int(m.r16(d + W::areaOfEffect) as i32);
    t.key("reload").int(m.r16(d + W::reloadTime) as i32);
    t.key("kind").int(m.r8(d + W::shotKind) as i32);
    t.key("damage").int(m.r16(d + W::damage) as i32);
    t.key("velocity").float(m.r32(d + W::speed) as i32 as f64 / 65536.0);
    t.key("shake").int(m.r32(d + W::shakeMagnitude) as i32);
    let flags = m.r32(d + W::flags);
    t.key("ballistic").bool(flags & 1 << 1 != 0);
    t.key("startSmoke").bool(flags & 1 << 9 != 0);
    t.key("targetable").bool(flags & 1 << 29 != 0);
    t.key("interceptor").bool(flags & 1 << 30 != 0);
    t.end(o)
}

/// The features of the game's files, by their names in lower case, read when they are first asked for: of the first record of a name, as
/// the game takes it.
fn feature_files(h: &mut Host) -> &std::collections::HashMap<Vec<u8>, FeatureFile> {
    if h.client.as_deref().is_some_and(|cl| cl.feature_files.is_none()) {
        let mut all = std::collections::HashMap::new();
        let (mut blasts, mut others) = (std::collections::HashSet::new(), std::collections::HashSet::new());
        let paths = h.files.as_mut().map_or(Vec::new(), |f| {
            f.set_viewing(false);
            f.tree(b"features", b"*.tdf", -1, 1)
        });
        for path in paths {
            let Some(d) = file(h, &path, false).and_then(|f| files::tdf::Document::parse(&f).ok()) else { continue };
            for s in d.root().sections() {
                let word = |k: &str| s.raw_value(k).unwrap_or_default().trim_ascii().to_ascii_lowercase();
                let picture = |k: &str| [word("filename"), word(k)].join(&b':');
                if !word("seqnamedie").is_empty() {
                    blasts.insert(picture("seqnamedie"));
                }
                others.insert(picture("seqname"));
                all.entry(s.name().to_ascii_lowercase()).or_insert_with(|| FeatureFile { category: word("category"), pictures: word("filename") });
            }
        }
        view_files(h);
        if let Some(cl) = h.client.as_deref_mut() {
            cl.feature_files = Some(all);
            cl.feature_blasts = std::sync::Arc::new(&blasts - &others);
        }
    }
    h.client.as_deref().and_then(|cl| cl.feature_files.as_ref()).expect("the machine runs client mods")
}

/// The pictures of features that blow up.
pub fn feature_blasts(h: &mut Host) -> std::sync::Arc<std::collections::HashSet<Vec<u8>>> {
    feature_files(h);
    h.client.as_deref().map(|cl| cl.feature_blasts.clone()).unwrap_or_default()
}

/// What the file of the feature type at `d` says, or nothing when there is none of its name.
pub fn feature_file(h: &mut Host, d: u32) -> FeatureFile {
    let name = cstr(&h.mem, d + L::Feature::name, 32).to_ascii_lowercase();
    feature_files(h).get(&name).cloned().unwrap_or_default()
}

fn feature_def(c: C, a: &[Arg], o: &mut Enc) -> Out {
    use L::Feature as F;
    let h = host(c);
    let Some(d) = feature_at(h, key_of(a)) else {
        o.nil();
        return Ok(());
    };
    let m = h.mem;
    let mut t = Table::default();
    t.key("category").str(&feature_file(h, d).category);
    t.key("name").str(&cstr(&m, d + F::name, 32));
    t.key("height").int(m.r8(d + F::height) as i32);
    t.key("model").bool(m.r16(d + F::flags16) & 1 == 0);
    t.key("flammable").bool(m.r16(d + F::flags16) & 1 << 4 != 0);
    t.key("footprintX").int(m.r16(d + F::footprintX) as i32);
    t.key("footprintZ").int(m.r16(d + F::footprintZ) as i32);
    t.key("metal").int(m.rf32(d + F::metal) as i32);
    t.key("energy").int(m.rf32(d + F::energy) as i32);
    let flags = m.r16(d + F::flags16);
    t.key("reclaimable").bool(flags & 1 << 7 != 0);
    t.key("indestructible").bool(flags & 1 << 9 != 0);
    t.key("geothermal").bool(flags & 1 << 5 != 0);
    t.end(o)
}

// ---- the interface

pub fn to_screen(s: &State, x: i64, y: i64, z: i64) -> (i64, i64) {
    let w = |i: usize| s.w[i] as i64;
    (x - w(word::SCROLL) + w(word::RECT), z - (y >> 1) - w(word::SCROLL + 1) + w(word::RECT + 1))
}

fn ui_state(c: C, _: &[Arg], o: &mut Enc) -> Out {
    let s = &running(host(c)).0.state;
    let w = &s.w;
    let mut t = Table::default();
    for (name, i) in [
        ("pointerX", word::POINTER),
        ("pointerY", word::POINTER + 1),
        ("screenW", word::SCREEN),
        ("screenH", word::SCREEN + 1),
        ("viewX", word::RECT),
        ("viewY", word::RECT + 1),
        ("viewW", word::RECT + 2),
        ("viewH", word::RECT + 3),
        ("scrollX", word::SCROLL),
        ("scrollZ", word::SCROLL + 1),
        ("mode", word::MODE),
        ("buildType", word::BUILD_TYPE),
        ("siteX", word::SITE),
        ("siteZ", word::SITE + 1),
        ("screenX", word::SCREEN_POINTER),
        ("screenY", word::SCREEN_POINTER + 1),
    ] {
        t.key(name).int(w[i]);
    }
    t.key("scale").float(w[word::SCALE] as f64 / 1000.0);
    t.key("zoom").float(w[word::ZOOM] as f64 / 1000.0);
    for (name, on) in [
        ("left", w[word::BUTTONS] & 1 != 0),
        ("right", w[word::BUTTONS] & 2 != 0),
        ("shift", w[word::MODIFIERS] & 1 != 0),
        ("ctrl", w[word::MODIFIERS] & 2 != 0),
        ("alt", w[word::MODIFIERS] & 4 != 0),
        ("siteValid", w[word::SITE_VALID] != 0 && (!s.flag(COVERED) || w[word::GROUND_VALID] != 0)),
        ("covered", s.flag(COVERED)),
        ("rightClick", s.flag(RIGHT_CLICK)),
        ("dialog", s.flag(DIALOG)),
        ("typing", s.flag(TYPING)),
    ] {
        t.key(name).bool(on);
    }
    if w[word::HOVER] >= 0 {
        t.key("hover").int(w[word::HOVER]);
    }
    if w[word::HOVER_FEATURE] >= 0 {
        t.key("hoverFeature").ints(&[w[word::HOVER_FEATURE] & 0xffff, w[word::HOVER_FEATURE] >> 16]);
    }
    if w[word::GROUND_VALID] != 0 {
        for (i, name) in ["x", "y", "z"].into_iter().enumerate() {
            t.key(name).int(w[word::GROUND + i] >> 16);
        }
    }
    t.key("minimap").ints(&w[word::MINIMAP..word::MINIMAP + 4]);
    if s.flag(BOXED) {
        let b = &w[word::BOX..];
        t.key("box").ints(&[b[0], b[1], b[2] - b[0], b[3] - b[1]]);
    }
    t.end(o)
}

fn scale(c: C, kind: i32, words: &[i32]) -> Out {
    queue(c, kind, words)?;
    let cl = running(host(c)).0;
    cl.scaled_by[(kind - SCALE) as usize] = Some(cl.cur);
    Ok(())
}

fn queue(c: C, kind: i32, words: &[i32]) -> Out {
    let cl = running(host(c)).0;
    if cl.actions.len() >= MAX_ACTIONS {
        return bad(format!("more than {MAX_ACTIONS} actions are queued"));
    }
    if cl.actions.iter().map(Vec::len).sum::<usize>() + words.len() > MAX_ACTION_WORDS {
        return bad(format!("more than {MAX_ACTION_WORDS} numbers are queued in actions"));
    }
    let mut a = vec![kind, words.len() as i32];
    a.extend_from_slice(words);
    cl.actions.push_back(a);
    Ok(())
}

// ---- the orders

fn put(p: &mut [u8], at: usize, v: i32) {
    p[at..at + 4].copy_from_slice(&v.to_le_bytes());
}

struct Group {
    kind: u32,
    mode: i32,
    ty: i32,
    queue: bool,
    target: Option<i32>,
    place: Option<[i32; 3]>,
    p0: i32,
}

/// Sends a group order to the units of the first argument, or to the selection.
fn group(c: C, a: &[Arg], g: Group) -> Out<bool> {
    let h = host(c);
    let given = match a.first() {
        None | Some(Arg::Nil) => running(h).0.state.selection.clone(),
        _ => ints(a, 0)?.to_vec(),
    };
    let m = h.mem;
    let player = VIEW_BASE + (PV::players + ViewPlayer::SIZE * m.r8(VIEW_BASE + PV::controller as u32) as usize) as u32;
    let first = m.r16(player + ViewPlayer::firstUnit as u32) as i32;
    let ours: std::collections::HashSet<i32> = controlled(&m).into_iter().collect();
    let mut units: Vec<i32> = given.into_iter().filter(|u| ours.contains(u) && *u >= first).collect();
    units.sort_unstable();
    units.dedup();
    let (mode, ty) = match (g.kind, g.mode) {
        (K::ORDERS_GROUP_BUILD, _) => (14, g.p0),
        (_, 0) => (10, 0),
        (_, m) => (m, 0),
    };
    // orders themselves give a click in the default mode only to the units that can take it
    if mode != 1 {
        let mut can = Vec::new();
        for some in units.chunks(SET as usize) {
            can.extend(offered(c, mode, ty, g.place, g.target, some)?);
        }
        units = can;
    }
    // a command names units of 512 slots, so a large army's order is several (`specs/engine-play.md`, 4.14): all of them or none
    let sets: Vec<&[i32]> = units.chunk_by(|a, b| (a - first) / SET == (b - first) / SET).collect();
    if sets.is_empty() || !can_send(host(c), sets.len()) {
        return Ok(false);
    }
    for set in sets {
        let from = first + (set[0] - first) / SET * SET;
        send(host(c), group_payload(&g, from, set))?;
    }
    Ok(true)
}

/// The slots of a group order's set of units.
const SET: i32 = 512;

fn group_payload(g: &Group, from: i32, set: &[i32]) -> Vec<u8> {
    let mut p = vec![0u8; 112];
    for i in set.iter().map(|u| (u - from) as usize) {
        p[48 + i / 8] |= 1 << (i % 8);
    }
    for (at, v) in [(0, g.kind as i32), (4, unit_ref(from as u32) as i32), (8, g.mode), (12, g.ty), (16, g.queue as i32), (40, g.p0)] {
        put(&mut p, at, v);
    }
    if let Some(t) = g.target {
        put(&mut p, 20, unit_ref(t as u32) as i32);
    }
    if let Some(place) = g.place {
        put(&mut p, 24, 1);
        for (i, v) in place.into_iter().enumerate() {
            put(&mut p, 28 + 4 * i, v);
        }
    }
    p
}

/// Whether the running mod and lockstep have room for `n` more commands in this frame.
fn can_send(h: &Host, n: usize) -> bool {
    let (Some(present), Some(cl)) = (h.present.as_deref(), h.client.as_deref()) else { return false };
    let sent = present.requests.iter().filter(|r| matches!(r, Request::Send { .. })).count();
    cl.mods[cl.cur].commands as usize + n <= MAX_COMMANDS as usize && cl.room.is_none_or(|room| sent + n <= room)
}

fn send(h: &mut Host, payload: Vec<u8>) -> Out<bool> {
    if !can_send(h, 1) {
        return Ok(false);
    }
    let (Some(present), Some(cl)) = (h.present.as_deref_mut(), h.client.as_deref_mut()) else { return Ok(false) };
    let m = &mut cl.mods[cl.cur];
    otherimp::send(present, &payload).map_err(|e| Fail::Lua(e.into()))?;
    m.commands += 1;
    Ok(true)
}

