//! The initial missions of the mission's units (engine-play.md 4.3, row 16, "Initial missions").
use super::cmds::{scratch_str, Ev};
use super::host::*;
use super::layout_gen as L;
use super::machine::*;
use super::routes::{kind, Module};
use crate::wasm::AsContextMut;

fn is_blank(b: u8) -> bool {
    b == b' ' || (9..=13).contains(&b)
}

fn is_name_char(b: u8, underscore: bool) -> bool {
    b.is_ascii_alphanumeric() || b == b'.' || (underscore && b == b'_')
}

/// C's `%f` read at the start of `s` (after blanks): the value and the bytes used, or None.
fn scan_float(s: &[u8]) -> Option<(f64, usize)> {
    let mut i = 0;
    while i < s.len() && is_blank(s[i]) {
        i += 1;
    }
    let st = i;
    if i < s.len() && (s[i] == b'+' || s[i] == b'-') {
        i += 1;
    }
    let ds = i;
    while i < s.len() && s[i].is_ascii_digit() {
        i += 1;
    }
    if i < s.len() && s[i] == b'.' {
        i += 1;
        while i < s.len() && s[i].is_ascii_digit() {
            i += 1;
        }
    }
    if i == ds || (i == ds + 1 && s[ds] == b'.') {
        return None;
    }
    if i < s.len() && (s[i] == b'e' || s[i] == b'E') {
        let mut j = i + 1;
        if j < s.len() && (s[j] == b'+' || s[j] == b'-') {
            j += 1;
        }
        if j < s.len() && s[j].is_ascii_digit() {
            while j < s.len() && s[j].is_ascii_digit() {
                j += 1;
            }
            i = j;
        }
    }
    let txt = std::str::from_utf8(&s[st..i]).ok()?;
    Some((txt.parse::<f64>().ok()?, i))
}

fn scan_int(s: &[u8]) -> Option<(i32, usize)> {
    let mut i = 0;
    while i < s.len() && is_blank(s[i]) {
        i += 1;
    }
    let st = i;
    if i < s.len() && (s[i] == b'+' || s[i] == b'-') {
        i += 1;
    }
    let ds = i;
    while i < s.len() && s[i].is_ascii_digit() {
        i += 1;
    }
    if i == ds {
        return None;
    }
    let v: i64 = std::str::from_utf8(&s[st..i]).ok()?.parse().ok()?;
    Some((v as i32, i))
}

/// `_ftol` of the era: the low 32 bits of the truncation toward zero.
fn ftol(v: f64) -> i32 {
    (v.trunc() as i64) as i32
}

fn read_name(s: &[u8], underscore: bool) -> (Vec<u8>, usize) {
    let mut i = 0;
    while i < s.len() && is_blank(s[i]) {
        i += 1;
    }
    let st = i;
    while i < s.len() && is_name_char(s[i], underscore) {
        i += 1;
    }
    (s[st..i].to_vec(), i)
}

struct Ctx<'a> {
    unit: u32,
    /// the mission's units that have a unit: (ident, name, unit address) in mission order
    mission: &'a [(Vec<u8>, Vec<u8>, u32)],
}

fn pos_of(cx: f64, cz: f64) -> [i32; 3] {
    [ftol(cx * 65536.0), 0, ftol(cz * 65536.0)]
}

thread_local! {
    /// Probe: the orders the initial missions published, by type.
    pub static ADDED: std::cell::RefCell<std::collections::BTreeMap<i32, u32>> = Default::default();
}

#[allow(clippy::too_many_arguments)]
fn add_order<C: AsContextMut<Data = Host>>(c: &mut C, unit: u32, ty: i32, target: u32, pos: Option<[i32; 3]>, params: [i32; 2]) -> Result<(), crate::wasm::Error> {
    ADDED.with(|a| *a.borrow_mut().entry(ty).or_default() += 1);
    let mut e = Ev::new(kind::ORDERS_ADD).u("unit", unit - BLOCK_BASE).i("type", ty).u("queue", 1).u("target", if target == 0 { 0 } else { target - BLOCK_BASE });
    if let Some(p) = pos {
        e = e.u("hasPos", 1).i("pos[0]", p[0]).i("pos[1]", p[1]).i("pos[2]", p[2]);
    }
    e = e.i("params[0]", params[0]).i("params[1]", params[1]);
    publish(c, Module::Units, &e.b)
}

fn mission_type<C: AsContextMut<Data = Host>>(c: &mut C, name: &str) -> Result<i32, crate::wasm::Error> {
    let h = host(c);
    let mark = h.scratch_top;
    let p = scratch_str(h, name.as_bytes());
    let r = call_i(c, Module::Orders, "MissionTypeFromName", &[p as i32]);
    host(c).scratch_top = mark;
    r
}

fn order_type<C: AsContextMut<Data = Host>>(c: &mut C, mode: i32, unit: u32, target: u32, pos: [i32; 3]) -> Result<i32, crate::wasm::Error> {
    let h = host(c);
    let mark = h.scratch_top;
    let mut v = Vec::new();
    for x in pos {
        v.extend_from_slice(&x.to_le_bytes());
    }
    let p = h.scratch_put(&v).unwrap_or(0);
    let r = call_i(c, Module::Orders, "GetOrderType", &[mode, unit as i32, target as i32, p as i32]);
    host(c).scratch_top = mark;
    r
}

fn find_unit_type<C: AsContextMut<Data = Host>>(c: &mut C, name: &[u8]) -> Result<i32, crate::wasm::Error> {
    let h = host(c);
    let mark = h.scratch_top;
    let p = scratch_str(h, name);
    let r = call_i(c, Module::Units, "FindUnitTypeId", &[p as i32]);
    host(c).scratch_top = mark;
    r
}

fn find_mission_unit(cx: &Ctx, name: &[u8]) -> u32 {
    cx.mission.iter().find(|(id, n, _)| id.eq_ignore_ascii_case(name) || n.eq_ignore_ascii_case(name)).map(|(_, _, u)| *u).unwrap_or(0)
}

/// Runs one unit's initial mission text; `carry` is the pair of numbers shared by the units of the pass.
pub fn run_text<C: AsContextMut<Data = Host>>(c: &mut C, unit: u32, text: &[u8], mission: &[(Vec<u8>, Vec<u8>, u32)], carry: &mut (f64, f64)) -> Result<(), crate::wasm::Error> {
    let cx0 = Ctx { unit, mission };
    let (mut cx, mut cz) = *carry;
    let mut processed = false;
    let mut selectable = false;
    let mut p = 0;
    while p < text.len() {
        while p < text.len() && is_blank(text[p]) {
            p += 1;
        }
        if p >= text.len() {
            break;
        }
        let end = text[p..].iter().position(|b| *b == b',').map(|i| p + i).unwrap_or(text.len());
        let item = &text[p..end];
        p = if end < text.len() { end + 1 } else { end };
        if item.is_empty() {
            continue;
        }
        let letter = item[0].to_ascii_lowercase();
        let rest = &item[1..];
        let second = item.get(1).map(|b| b.to_ascii_lowercase());
        match letter {
            b'o' => {
                let h = host(c);
                let f = h.mem.r32(unit + L::Unit::flags);
                let (cm, cf) = ((f >> 18) & 3, (f >> 20) & 3);
                let (a, n1) = scan_int(rest).map(|(v, n)| (v as u32, n)).unwrap_or((cm, 0));
                let b = if n1 > 0 { scan_int(&rest[n1..]).map(|(v, _)| v as u32).unwrap_or(cf) } else { cf };
                let nf = (f & !(3 << 18) & !(3 << 20)) | ((a & 3) << 18) | ((b & 3) << 20);
                h.mem.w32(unit + L::Unit::flags, nf);
            }
            b'm' | b'u' | b'p' | b'a' => {
                let mode = match letter {
                    b'm' => 2,
                    b'u' => 5,
                    b'p' => 9,
                    _ => 3,
                };
                // read cx, cz (and the seconds of a patrol)
                let mut used;
                let mut got = 0;
                let mut secs = 0.0;
                if let Some((v, n)) = scan_float(rest) {
                    cx = v;
                    used = n;
                    got = 1;
                    if let Some((v2, n2)) = scan_float(&rest[used..]) {
                        cz = v2;
                        used += n2;
                        got = 2;
                        if letter == b'p' {
                            if let Some((v3, _)) = scan_float(&rest[used..]) {
                                secs = v3;
                            }
                        }
                    }
                }
                if letter == b'a' && got < 2 {
                    // the name form: ATTACKUTYPE of the unit type of that name
                    let (name, _) = read_name(rest, true);
                    let id = find_unit_type(c, &name)?;
                    if id != 0 {
                        let t = mission_type(c, "ATTACKUTYPE")?;
                        add_order(c, unit, t, 0, None, [id, 0])?;
                        processed = true;
                    }
                    continue;
                }
                let pos = pos_of(cx, cz);
                let t = order_type(c, mode, unit, 0, pos)?;
                let params = if letter == b'p' { [ftol(secs * 30.0), 0] } else { [0, 0] };
                add_order(c, unit, t, 0, Some(pos), params)?;
                processed = true;
                if letter == b'p' || letter == b'a' {
                    selectable = true;
                }
            }
            b'g' => {
                let (name, _) = read_name(rest, true);
                let target = find_mission_unit(&cx0, &name);
                if target != 0 {
                    let t = order_type(c, 7, unit, target, [0, 0, 0])?;
                    add_order(c, unit, t, target, None, [0, 0])?;
                    processed = true;
                }
            }
            b'b' if second == Some(b'w') => {
                let count = scan_int(&item[2..]).map(|(v, _)| v).unwrap_or(1);
                let t = mission_type(c, "BUILDWEAPON")?;
                add_order(c, unit, t, 0, None, [0, count])?;
            }
            b'b' => {
                let (name, n) = read_name(rest, true);
                let mut q = n;
                let count = match scan_int(&rest[q..]) {
                    Some((v, k)) => {
                        q += k;
                        v
                    }
                    None => 1,
                };
                if let Some((v, k)) = scan_float(&rest[q..]) {
                    cx = v;
                    q += k;
                    if let Some((v2, _)) = scan_float(&rest[q..]) {
                        cz = v2;
                    }
                }
                let id = find_unit_type(c, &name)?;
                if id != 0 {
                    let h = host(c);
                    // "for a unit that moves": the unit that runs the text, not the type it builds
                    let own = h.mem.r16(unit + L::Unit::unitDefIndex) as u32;
                    let def = super::cmds::defs_base(h) + L::UnitDef::SIZE * own;
                    let mobile = h.mem.r8(def + L::UnitDef::mobile) != 0;
                    if mobile {
                        let t = mission_type(c, "MOBILEBUILD")?;
                        add_order(c, unit, t, 0, Some(pos_of(cx, cz)), [id, count])?;
                    } else {
                        let t = mission_type(c, "BUILDINGBUILD")?;
                        add_order(c, unit, t, 0, None, [id, count])?;
                    }
                    processed = true;
                }
            }
            b'w' if second == Some(b'a') => {
                // an empty name is never looked up: a mission unit with an empty identifier would match it
                let (name, _) = read_name(&item[2..], false);
                let found = if name.is_empty() { 0 } else { find_mission_unit(&cx0, &name) };
                let target = if found == 0 { unit } else { found };
                let t = mission_type(c, "WAITFORATTACK")?;
                add_order(c, unit, t, target, None, [0, 0])?;
                processed = true;
            }
            b'w' => {
                let secs = scan_float(rest).map(|(v, n)| (v, n));
                let (s, n) = secs.unwrap_or((0.0, 0));
                let i2 = scan_int(&rest[n..]).map(|(v, _)| v).unwrap_or(0);
                let t = mission_type(c, "WAIT")?;
                add_order(c, unit, t, 0, None, [ftol(s * 30.0), i2])?;
                processed = true;
            }
            b'd' => {
                let t = mission_type(c, "SELFDESTRUCTFG")?;
                add_order(c, unit, t, 0, None, [1, 0])?;
                processed = true;
                selectable = true;
            }
            b's' => {
                let t = mission_type(c, "MAKESELECTABLE")?;
                add_order(c, unit, t, 0, None, [0, 0])?;
                processed = true;
                selectable = true;
            }
            b'i' => {
                let (name, _) = read_name(rest, true);
                let target = find_mission_unit(&cx0, &name);
                if target != 0 {
                    let e = Ev::new(kind::UNITS_ATTACH_TO_PIECE).u("unit", unit - BLOCK_BASE).u("target", target - BLOCK_BASE).i("piece", -1).u("mode", 0);
                    publish(c, Module::Engine, &e.b)?;
                }
            }
            _ => {}
        }
    }
    if processed {
        let h = host(c);
        let f = h.mem.r32(unit + L::Unit::flags);
        h.mem.w32(unit + L::Unit::flags, f & !0x20);
        if !selectable {
            let t = mission_type(c, "MAKESELECTABLE")?;
            add_order(c, unit, t, 0, None, [0, 0])?;
        }
    }
    *carry = (cx, cz);
    Ok(())
}

