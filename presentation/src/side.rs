//! The side panel and the build menu (interface spec 4.4): which layer the panel shows, the order bits and the order buttons, the build
//! pages and their count texts, the page stepping and the placing of a build site.

use crate::defs;
use crate::gui::{self, Layer, LK_BUILD, LK_ORDERS};
use crate::mem::*;
use crate::ordercur::{self, row};
use crate::ui::{self, u};
use crate::view::*;
use crate::send;

pub const R_SIDE: usize = R_UI + 0x4_0000;
const NID: usize = UNIT_IDS;
const DL_MAX: usize = 3000;
/// A download entry: UNITMENU (63 characters and NUL), MENU, BUTTON, UNITNAME (31 and NUL).
const DL_E: usize = 104;
/// The page bits of a saved game: the count, then 4 bytes for each unit.
const PB_ADDR: usize = R_UI + 0x6_0000;
const PB_LEN: usize = 4 + 4 * NID;
const _: () = assert!(R_SIDE + core::mem::size_of::<S>() <= PB_ADDR && PB_ADDR + PB_LEN <= R_UI + 0xB_0000);

#[repr(C)]
pub struct S {
    /// The prefixes of the sides (`nameprefix` of `SIDE<n>`), 8 bytes each, lower case.
    pub prefix: [[u8; 8]; 6],
    pub prefix_ok: i32,
    // the order bits of the panel's units
    pub fire: i32,
    pub mv: i32,
    pub onoff: i32,
    pub cloak: i32,
    pub can: [i32; 10],
    pub dl_loaded: i32,
    pub dl_n: i32,
    pub dl: u32,
    pub pc_cache: [i16; 1025],
    pub has0: [i8; 1025],
    pub req: [i32; 4],
    pub seen_n: i32,
    pub page_open: [u8; NID],
    pub page: [u8; NID],
    pub live: [u8; NID],
    pub frame_seen: i32,
    /// The unit whose count texts are to be written once the frame's view holds the order just sent (id + 1, 0 none).
    pub counts_unit: i32,
}

#[inline(always)]
pub fn s() -> &'static mut S {
    unsafe { &mut *(R_SIDE as *mut S) }
}

pub unsafe fn load() {
    zero(R_SIDE, core::mem::size_of::<S>());
    // the page bits of a loaded saved game are kept from the load record (the scratch area does not outlive the call)
    zero(PB_ADDR, PB_LEN);
}

/// The load record's page bits: `count` entries of (unit u32, bits u32).
#[inline(never)]
pub unsafe fn keep_page_bits(count: usize, p: usize) {
    let n = count.min(NID);
    w32(PB_ADDR, n as u32);
    for i in 0..n {
        w16(PB_ADDR + 4 + i * 4, r32(p + i * 8));
        w16(PB_ADDR + 4 + i * 4 + 2, r32(p + i * 8 + 4));
    }
}

#[inline(never)]
unsafe fn page_bits_of(id: u32) -> Option<u32> {
    let n = r32(PB_ADDR) as usize;
    for i in 0..n {
        if r16(PB_ADDR + 4 + i * 4) == id {
            return Some(r16(PB_ADDR + 6 + i * 4));
        }
    }
    None
}

#[inline(never)]
pub unsafe fn match_start() {
    let t = s();
    t.dl_loaded = 0;
    t.dl_n = 0;
    t.dl = 0;
    t.pc_cache = [-1; 1025];
    t.has0 = [-1; 1025];
    t.page_open = [0; NID];
    t.page = [0; NID];
    t.live = [0; NID];
    t.req = [0; 4];
    t.frame_seen = 0;
    t.counts_unit = 0;
    t.prefix_ok = 0;
}

// ---------------------------------------------------------------------------------------------------------------------
// The sides' prefixes.

#[inline(never)]
unsafe fn read_prefixes() {
    let t = s();
    if t.prefix_ok != 0 {
        return;
    }
    t.prefix_ok = 1;
    let m = tmp_mark();
    if let Some(sd) = crate::tdf::load_tmp(b"gamedata/sidedata.tdf") {
        for i in 0..6 {
            let mut nb = Sb::new();
            nb.s(b"SIDE").i(i);
            let sec = sd.sec(0, nb.bytes());
            if sec == 0 {
                break;
            }
            if let Some(p) = sd.get(sec, b"nameprefix") {
                let n = p.len().min(7);
                for k in 0..n {
                    t.prefix[i as usize][k] = p[k];
                }
            }
        }
    }
    tmp_release(m);
}

/// The prefix of player `p`'s side (`ARM`, `COR`), as the file spells it.
#[inline(never)]
pub unsafe fn prefix_of(p: usize) -> &'static [u8] {
    read_prefixes();
    let v = g().view;
    let side = if v != 0 { r8(v + V_PLAYERS + p.min(9) * P_SIZE + P_SIDE) as usize } else { g().side as usize };
    let t = s();
    let pre = &t.prefix[side.min(5)];
    let mut n = 0;
    while n < 8 && pre[n] != 0 {
        n += 1;
    }
    bytes(pre.as_ptr() as usize, n)
}

#[inline(never)]
pub unsafe fn controller() -> usize {
    let v = g().view;
    if v == 0 {
        0
    } else {
        r8(v + V_CONTROLLER) as usize
    }
}

// ---------------------------------------------------------------------------------------------------------------------
/// The unit type's `UnitName` as the FBI writes it (the page files are named by it).
#[inline(never)]
pub unsafe fn type_name(d: &defs::UnitDef) -> &'static [u8] {
    match d.key(b"unitname") {
        Some(n) => n,
        None => d.name(),
    }
}

// The pages of a unit type (4.4.1).

#[inline(never)]
unsafe fn load_downloads() {
    let t = s();
    if t.dl_loaded != 0 {
        return;
    }
    t.dl_loaded = 1;
    t.dl = alloc(DL_MAX * DL_E) as u32;
    let m = tmp_mark();
    let (arr, n) = crate::fs::list(b"download/*.tdf");
    for i in 0..n {
        let fname = crate::fs::list_name(arr, i);
        let mut b = Sb::new();
        b.s(b"download/").s(fname);
        let m2 = tmp_mark();
        if let Some(tf) = crate::tdf::load_tmp(b.bytes()) {
            let mut c = tf.first(0);
            while c != 0 {
                if tf.is_sec(c) && (t.dl_n as usize) < DL_MAX {
                    let e = t.dl as usize + t.dl_n as usize * DL_E;
                    zero(e, DL_E);
                    if let Some(um) = tf.get(c, b"unitmenu") {
                        for (k, &ch) in um.iter().take(63).enumerate() {
                            w8(e + k, lc(ch) as u32);
                        }
                    }
                    w32(e + 64, tf.int(c, b"menu").max(0) as u32);
                    w32(e + 68, tf.int(c, b"button") as u32);
                    if let Some(un) = tf.get(c, b"unitname") {
                        for (k, &ch) in un.iter().take(31).enumerate() {
                            w8(e + 72 + k, ch as u32);
                        }
                    }
                    t.dl_n += 1;
                }
                c = tf.next(c);
            }
        }
        tmp_release(m2);
    }
    tmp_release(m);
}

/// The page count of a unit definition (4.4.1).
#[inline(never)]
pub unsafe fn page_count(def: u32) -> i32 {
    let t = s();
    if def == 0 || def as usize > 1024 {
        return 0;
    }
    if t.pc_cache[def as usize] >= 0 {
        return t.pc_cache[def as usize] as i32;
    }
    let ud = match defs::unit(def) {
        Some(d) => d,
        None => return 0,
    };
    let name = type_name(ud);
    let exists = |k: i32| -> bool {
        let mut nb = Sb::new();
        nb.s(name).i(k).s(b".GUI");
        gui::gui_exists(nb.bytes())
    };
    let has0 = exists(0);
    t.has0[def as usize] = has0 as i8;
    let mut count = 0;
    if exists(1) {
        let mut k = 2;
        while k < 30000 && exists(k) {
            k += 1;
        }
        count = k;
    } else if has0 {
        count = 1;
    }
    load_downloads();
    let mut best = count;
    for i in 0..t.dl_n as usize {
        let e = t.dl as usize + i * DL_E;
        let um = cstr_at(e);
        if eq_ci(um, ud.name()) {
            best = best.max(r32(e + 64) as i32);
        }
    }
    let best = best.min(30000);
    t.pc_cache[def as usize] = best as i16;
    best
}

pub unsafe fn has_page0(def: u32) -> bool {
    page_count(def);
    s().has0.get(def as usize).copied().unwrap_or(0) > 0
}

/// Whether the type has build pages (its page count is above 0).
pub unsafe fn has_pages(def: u32) -> bool {
    page_count(def) > 0
}

// ---------------------------------------------------------------------------------------------------------------------
// The page state of each unit (4.4.1).

/// Called in every frame with a view: units that appear live get their page state.
#[inline(never)]
pub unsafe fn page_state_update() {
    let v = g().view;
    if v == 0 {
        return;
    }
    let t = s();
    let n = r32(v + V_UNIT_COUNT) as usize;
    // the ids live in this frame
    let live_now = tmp_alloc(NID);
    zero(live_now, NID);
    let from_save = g().from_save != 0;
    for i in 0..n {
        let ur = v + V_UNITS + i * U_SIZE;
        let id = r16(ur + U_ID) as usize;
        if id >= NID {
            continue;
        }
        let def = r16(ur + U_UNIT_DEF_INDEX);
        if def == 0 {
            continue;
        }
        w8(live_now + id, 1);
        if t.live[id] == 0 {
            // first appears live
            let mut done = false;
            if from_save {
                if let Some(bits) = page_bits_of(id as u32) {
                    t.page_open[id] = (bits & 1) as u8;
                    t.page[id] = ((bits >> 1) & 7) as u8;
                    done = true;
                }
            }
            if !done {
                if page_count(def) > 1 {
                    t.page_open[id] = 1;
                    t.page[id] = 1;
                } else {
                    t.page_open[id] = 0;
                    t.page[id] = 0;
                }
            }
        }
    }
    copy(t.live.as_mut_ptr() as usize, live_now, NID);
}

// ---------------------------------------------------------------------------------------------------------------------
// Back to the main layout and the refresh (4.4.2).

pub unsafe fn dialog_open() -> bool {
    let s = u();
    s.options_flag != 0 || s.tab_open != 0 || s.chat_open != 0 || s.share_open != 0 || s.yesno_open != 0
}

/// Back to the main layout (4.4.2): true when it succeeds.
#[inline(never)]
pub unsafe fn back_to_main() -> bool {
    if dialog_open() {
        u().refresh = 1;
        return false;
    }
    gui::pop_to_main();
    u().focus_unit = -1;
    true
}

pub unsafe fn set_refresh() {
    u().refresh = 1;
}

/// A change of the selection that selects a unit: the focus unit goes and the refresh is asked for.
pub unsafe fn selection_changed() {
    let s = u();
    s.focus_unit = -1;
    s.refresh = 1;
}

/// The abilities' keys (4.4.3).
unsafe fn ability(d: &defs::UnitDef, k: &[u8]) -> bool {
    d.int(k) != 0
}

/// The order bits of the panel's units (the refresh's step 1).
#[inline(never)]
unsafe fn compute_bits(units: &[usize], n: usize) {
    let t = s();
    t.fire = 4;
    t.mv = 4;
    t.onoff = 3;
    t.cloak = 3;
    t.can = [0; 10];
    for k in 0..n {
        let ur = units[k];
        let d = match ordercur::def_of(ur) {
            Some(d) => d,
            None => continue,
        };
        if ability(d, b"firestandorders") {
            let f = r8(ur + U_FIRE_ORDER) as i32;
            if t.fire == 4 {
                t.fire = f;
            } else if t.fire != f {
                t.fire = 3;
            }
        }
        if ability(d, b"mobilestandorders") {
            let m = r8(ur + U_MOVE_ORDER) as i32;
            if t.mv == 4 {
                t.mv = m;
            } else if t.mv != m {
                t.mv = 3;
            }
        }
        if ability(d, b"onoffable") {
            let a = (r8(ur + U_ACTIVATE_FLAGS) & 1) as i32;
            if t.onoff == 3 {
                t.onoff = a;
            } else if t.onoff != a {
                t.onoff = 2;
            }
        }
        if d.int(b"cloakcost") > 0 {
            if t.cloak == 3 {
                t.cloak = r8(ur + U_CLOAK_ORDER) as i32;
            } else {
                t.cloak = 2;
            }
        }
        // can move, stop, attack, guard, patrol, load, repair, reclaim, capture, d-gun
        let a = [
            ability(d, b"canmove"),
            ability(d, b"canstop"),
            ability(d, b"canattack"),
            ability(d, b"canguard"),
            ability(d, b"canpatrol"),
            ability(d, b"canload"),
            ability(d, b"canreclamate"),
            ability(d, b"canreclamate"),
            ability(d, b"cancapture"),
            ability(d, b"candgun"),
        ];
        for (i, x) in a.iter().enumerate() {
            if *x {
                t.can[i] = 1;
            }
        }
    }
}

const C_MOVE: usize = 0;
const C_STOP: usize = 1;
const C_ATTACK: usize = 2;
const C_GUARD: usize = 3;
const C_PATROL: usize = 4;
const C_LOAD: usize = 5;
const C_REPAIR: usize = 6;
const C_RECLAIM: usize = 7;
const C_CAPTURE: usize = 8;
const C_DGUN: usize = 9;

/// Applies the order bits to the top layer with the unit (or none) (4.4.3).
#[inline(never)]
pub unsafe fn apply_bits(l: &Layer, unit: Option<usize>) {
    let t = s();
    // a status or a gray mark changes the layer: the update redraws it (4.3.13, step 5)
    gui::w().changed = 1;
    let gray = |name: &[u8]| {
        if let Some(i) = gui::find(l, name) {
            gui::gray(l, i);
        }
    };
    // 1. BUILD
    if let Some(i) = gui::find(l, b"BUILD") {
        match unit {
            Some(ur) if has_pages(r16(ur + U_UNIT_DEF_INDEX)) => {
                let id = r16(ur + U_ID) as usize;
                gui::set_status(l, i, if id < NID { t.page_open[id] as i32 } else { 0 });
            }
            _ => gui::gray(l, i),
        }
    }
    // 2. ORDERS
    if let Some(i) = gui::find(l, b"ORDERS") {
        match unit {
            Some(ur) if has_pages(r16(ur + U_UNIT_DEF_INDEX)) => {
                let id = r16(ur + U_ID) as usize;
                gui::set_status(l, i, 1 - if id < NID { t.page_open[id] as i32 } else { 0 });
            }
            _ => gui::gray(l, i),
        }
    }
    // 3 to 6
    if let Some(i) = gui::find(l, b"CLOAK") {
        if t.cloak == 3 {
            gui::gray(l, i);
        } else {
            gui::set_status(l, i, t.cloak);
        }
    }
    if let Some(i) = gui::find(l, b"ONOFF") {
        if t.onoff == 3 {
            gui::gray(l, i);
        } else {
            gui::set_status(l, i, t.onoff);
        }
    }
    if let Some(i) = gui::find(l, b"MOVEORD") {
        if t.mv == 4 {
            gui::gray(l, i);
        } else {
            gui::set_status(l, i, t.mv);
        }
    }
    if let Some(i) = gui::find(l, b"FIREORD") {
        if t.fire == 4 {
            gui::gray(l, i);
        } else {
            gui::set_status(l, i, t.fire);
        }
    }
    // 7
    let pairs: [(&[u8], usize); 8] = [
        (b"MOVE", C_MOVE),
        (b"STOP", C_STOP),
        (b"ATTACK", C_ATTACK),
        (b"DEFEND", C_GUARD),
        (b"PATROL", C_PATROL),
        (b"RECLAIM", C_RECLAIM),
        (b"REPAIR", C_REPAIR),
        (b"CAPTURE", C_CAPTURE),
    ];
    for (nm, c) in pairs {
        if t.can[c] == 0 {
            gray(nm);
        }
    }
    // 8
    if t.can[C_LOAD] == 0 {
        if let Some(i) = gui::find(l, b"LOAD") {
            gui::set_active(l, i, false);
        }
        gray(b"UNLOAD");
        if t.can[C_DGUN] == 0 {
            gray(b"BLAST");
        }
    } else if let Some(i) = gui::find(l, b"BLAST") {
        gui::set_active(l, i, false);
    }
}

/// Whether some selected unit could be given the order mode with a button: its type has the ability of the mode's button, or for a
/// build site a button of the type `ty` on a build page. Mode 11 has no button.
#[cfg(feature = "mods")]
#[inline(never)]
pub unsafe fn mode_usable(mode: i32, ty: i32) -> bool {
    let key: &[u8] = match mode {
        1 => return true,
        2 => b"canmove",
        3 => b"canattack",
        4 => b"candgun",
        5 | 6 => b"canload",
        7 => b"canguard",
        8 | 12 => b"canreclamate",
        9 => b"canpatrol",
        13 => b"cancapture",
        14 => b"",
        _ => return false,
    };
    let site = match defs::unit(ty as u32) {
        Some(d) if mode == 14 && d.int(b"bmcode") & 255 == 0 => d.name(),
        _ if mode == 14 => return false,
        _ => b"",
    };
    let mut last = 0;
    for i in 0..ui::sel_count() {
        let ur = row(ui::sel_at(i));
        if ur == 0 {
            continue;
        }
        let def = r16(ur + U_UNIT_DEF_INDEX);
        // the units of one type stand together in most selections
        if def == last {
            continue;
        }
        let usable = match ordercur::def_of(ur) {
            None => false,
            Some(d) if mode != 14 => ability(d, key),
            Some(_) => ordercur::mobile(ur) && builds(def, site),
        };
        if usable {
            return true;
        }
        last = def;
    }
    false
}

/// Whether a build page of the type has a button of the type named `name`.
#[cfg(feature = "mods")]
#[inline(never)]
pub unsafe fn builds(def: u32, name: &[u8]) -> bool {
    let uname = defs::unit(def).map(|d| type_name(d)).unwrap_or(b"");
    let pages = page_count(def);
    for p in 0..pages {
        let mut nb = Sb::new();
        nb.s(uname).i(p).s(b".GUI");
        if gui::has_build_button(nb.bytes(), name) {
            return true;
        }
    }
    load_downloads();
    let t = s();
    (0..t.dl_n as usize).map(|i| t.dl as usize + i * DL_E).any(|e| eq_ci(cstr_at(e), uname) && eq_ci(cstr_at(e + 72), name) && (r32(e + 64) as i32) <= pages)
}

/// The panel's units: the live units of the local player that are selected, in the order of the unit array.
#[inline(never)]
unsafe fn panel_units(out: &mut [usize; 64]) -> usize {
    let v = g().view;
    let ctl = controller();
    let n = r32(v + V_UNIT_COUNT) as usize;
    let mut k = 0;
    for i in 0..n {
        let ur = v + V_UNITS + i * U_SIZE;
        if r8(ur + U_OWNER) as usize == ctl && r16(ur + U_UNIT_DEF_INDEX) != 0 && ui::sel_has(r16(ur + U_ID)) && k < 64 {
            out[k] = ur;
            k += 1;
        }
    }
    k
}

/// Opens the orders page `<Q>GEN.GUI` (4.4.2, step 4).
#[inline(never)]
unsafe fn open_orders(unit: Option<usize>) {
    let q = prefix_of(controller());
    let mut nb = Sb::new();
    nb.s(q).s(b"GEN.GUI");
    if !gui::open(nb.bytes(), 0, LK_ORDERS) {
        return;
    }
    if let Some(l) = gui::top() {
        apply_bits(l, unit);
        ui::target_layer(l);
        gui::redraw(l, true, false);
    }
}

/// The count texts a queue build asked for, written from the view that holds the order (4.4.4).
#[inline(never)]
pub unsafe fn flush_counts() {
    let t = s();
    if t.counts_unit <= 0 {
        return;
    }
    let id = (t.counts_unit - 1) as u32;
    t.counts_unit = 0;
    let ur = row(id);
    if ur != 0 {
        if let Some(l) = gui::top() {
            write_counts(l, ur);
        }
    }
}

/// The refresh (4.4.2), once in each frame after the keys.
#[inline(never)]
pub unsafe fn refresh() {
    let s0 = u();
    if s0.refresh == 0 {
        return;
    }
    if dialog_open() {
        s0.focus_unit = -1;
        return;
    }
    s0.refresh = 0;
    let v = g().view;
    if v == 0 {
        return;
    }
    let mut pu = [0usize; 64];
    let n;
    if s0.focus_unit >= 0 {
        let ur = row(s0.focus_unit as u32);
        if ur == 0 || r16(ur + U_UNIT_DEF_INDEX) == 0 {
            s0.focus_unit = -1;
            return;
        }
        pu[0] = ur;
        n = 1;
        // the order bits keep their values (QS1)
    } else {
        n = panel_units(&mut pu);
        compute_bits(&pu, n);
    }
    // 2. no unit
    if n == 0 {
        back_to_main();
        return;
    }
    // 3. one unit with build pages
    if n == 1 {
        let ur = pu[0];
        let def = r16(ur + U_UNIT_DEF_INDEX);
        if has_pages(def) {
            let id = r16(ur + U_ID) as usize;
            let t = s();
            let p = if id < NID && t.page_open[id] != 0 { t.page[id] as i32 } else { 0 };
            if p > 0 || has_page0(def) {
                let mut nb = Sb::new();
                nb.s(defs::unit(def).map(|d| type_name(d)).unwrap_or(b"")).i(p).s(b".GUI");
                let same = gui::top_is(nb.bytes()) && s0.focus_unit == id as i32;
                if !same {
                    if back_to_main() {
                        open_build_page(p, ur);
                    }
                }
                return;
            }
        }
    }
    // 4. otherwise
    if back_to_main() {
        open_orders(if n == 1 { Some(pu[0]) } else { None });
        s0.focus_unit = if n == 1 { r16(pu[0] + U_ID) as i32 } else { -1 };
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// The build page (4.4.5).

/// The queued count of the type `def_index` for the unit (4.4.5): the sum of `ViewOrder.count` over its orders of both lists whose
/// flags have bit 0x100 and whose `buildDefIndex` is the type (the stockpile builds are type 0). The interface keeps no queue of its own.
#[inline(never)]
unsafe fn queued_count(ur: usize, def_index: i32) -> i32 {
    let v = g().view;
    let row_i = (ur - (v + V_UNITS)) / U_SIZE;
    let um = v + V_UNITS_MORE + row_i * UM_SIZE;
    let lists = [
        (r32(ur + U_FIRST_ORDER) as usize, r32(ur + U_ORDER_COUNT) as usize),
        (r32(um + UM_FIRST_ORDER2) as usize, r32(um + UM_ORDER_COUNT2) as usize),
    ];
    let mut sum = 0i32;
    for (first, count) in lists {
        for k in 0..count {
            let oi = first + k;
            let o = v + V_ORDERS + oi * O_SIZE;
            if r32(v + V_ORDER_FLAGS + oi * 4) & 0x100 != 0 && r16(o + O_BUILD_DEF_INDEX) as i32 == def_index {
                sum += r16(o + O_COUNT) as i16 as i32;
            }
        }
    }
    sum
}

/// The count texts of the top layer for the unit (4.4.5).
#[inline(never)]
pub unsafe fn write_counts(l: &Layer, ur: usize) {
    for i in 1..l.ngad as usize {
        let g = gui::gad(l, i);
        if g.kind != gui::K_BUTTON {
            continue;
        }
        if g.cattribs & 4 != 0 {
            if let Some(d) = find_type(g.name()) {
                let q = queued_count(ur, d as i32);
                let mut nb = Sb::new();
                if q != 0 {
                    nb.c(b'+').i(q);
                }
                gui::set_text(l, i, nb.bytes(), false);
            }
        } else if g.cattribs & 8 != 0 {
            let mut nb = Sb::new();
            let sp = r8(ur + U_STOCKPILE) as i32;
            if sp != 0 {
                nb.i(sp);
            }
            let q0 = queued_count(ur, 0);
            if q0 != 0 {
                nb.c(b' ').c(b'+').i(q0);
            }
            gui::set_text(l, i, nb.bytes(), false);
        }
    }
    gui::w().changed = 1;
}

/// The unit definition number of the type whose `UnitName` is `name` (without regard to case); None when no definition has it.
#[inline(never)]
pub unsafe fn find_type(name: &[u8]) -> Option<u32> {
    let n = defs::unit_count();
    for i in 0..n {
        if let Some(d) = defs::unit(i as u32 + 1) {
            if eq_ci(d.name(), name) {
                return Some(i as u32 + 1);
            }
        }
    }
    None
}

/// Opens the build page `p` for the unit (4.4.5).
#[inline(never)]
unsafe fn open_build_page(p: i32, ur: usize) {
    if rf32(ur + U_BUILD_LEFT) != 0.0 {
        return;
    }
    let def = r16(ur + U_UNIT_DEF_INDEX);
    let uname = defs::unit(def).map(|d| type_name(d)).unwrap_or(b"");
    let mut nb = Sb::new();
    nb.s(uname).i(p).s(b".GUI");
    let opened = if gui::gui_exists(nb.bytes()) {
        gui::open(nb.bytes(), 0, LK_BUILD)
    } else {
        let mut db = Sb::new();
        // 4.4.5, step 1: the name has no extension (`ARMDL`, `ARMDL#2`), the file read is `guis/ARMDL.GUI`
        db.s(prefix_of(controller())).s(b"DL");
        gui::open(db.bytes(), 0, LK_BUILD)
    };
    if !opened {
        return;
    }
    let l = match gui::top() {
        Some(l) => l,
        None => return,
    };
    // 2. the download entries of the page
    load_downloads();
    let t = s();
    let mut applied = false;
    for i in 0..t.dl_n as usize {
        let e = t.dl as usize + i * DL_E;
        if eq_ci(cstr_at(e), uname) && r32(e + 64) as i32 - 1 == p {
            let gi = (r32(e + 68) as i32).saturating_add(4);
            if gi >= 1 && (gi as usize) < l.ngad as usize {
                let gi = gi as usize;
                let g = gui::gad(l, gi);
                g.set_name(cstr_at(e + 72));
                g.cattribs |= 4;
                g.gaffile |= 1;
                g.grayed = 0;
                g.active = 1;
                g.laid = 0;
                applied = true;
            }
        }
    }
    if applied {
        gui::relayout_full_draw(l);
    }
    // 3. PREV and NEXT of a type with fewer than two pages
    if page_count(def) < 2 {
        let o = prefix_of(r8(ur + U_OWNER) as usize);
        let mut pn = Sb::new();
        pn.s(o).s(b"PREV");
        let mut nn = Sb::new();
        nn.s(o).s(b"NEXT");
        if let Some(i) = gui::find_exact(l, pn.bytes()) {
            gui::set_active(l, i, false);
        }
        if let Some(i) = gui::find_exact(l, nn.bytes()) {
            gui::set_active(l, i, false);
        }
    }
    // 4. the order bits
    apply_bits(l, Some(ur));
    // 5. the count texts
    write_counts(l, ur);
    // 6. an immobile unit's ONOFF
    if r8(ur + U_IMMOBILE) != 0 {
        if let Some(i) = gui::find(l, b"ONOFF") {
            gui::set_status(l, i, (r8(ur + U_ACTIVATE_FLAGS) & 1) as i32);
        }
    }
    // 7. on a page other than page 0, the build buttons whose name is not a unit type are grayed
    if p != 0 {
        for i in 0..l.ngad as usize {
            let g = gui::gad(l, i);
            if g.cattribs & 4 != 0 {
                g.grayed = if find_type(g.name()).is_some() { 0 } else { 1 };
            }
        }
    }
    // 8. the layer is redrawn; the focus unit becomes the unit
    ui::target_layer(l);
    gui::redraw(l, true, false);
    u().focus_unit = r16(ur + U_ID) as i32;
}

// ---------------------------------------------------------------------------------------------------------------------
// A selected gadget of an orders or build page (4.4.4).

unsafe fn sound(n: &[u8]) {
    crate::request_named(n, -585);
}

fn contains(h: &[u8], n: &[u8]) -> bool {
    gui::contains(h, n)
}

#[inline(never)]
pub unsafe fn selected(l: &Layer, gi: usize, btn: i32) -> bool {
    let gd = &*gui::gad(l, gi);
    let t = gd.name();
    let s0 = u();
    let ww = gui::w();
    ww.hot = -1;
    let pressed = gd.status != 0;
    let uref = if s0.focus_unit >= 0 { row(s0.focus_unit as u32) } else { 0 };
    let st = s();
    let shift = ui::shift_held();
    let end_box = || {
        u().box_on = 0;
    };
    if contains(t, b"PREV") {
        st.req[1] = 1;
        return true;
    }
    if contains(t, b"NEXT") {
        st.req[0] = 1;
        return true;
    }
    if contains(t, b"ORDERS") {
        st.req[3] = 1;
        sound(b"ordersbutton");
        return true;
    }
    if contains(t, b"BUILD") {
        st.req[2] = 1;
        sound(b"buildbutton");
        return true;
    }
    if let Some(d) = find_type(t) {
        if defs::unit(d).map(|x| x.int(b"bmcode") & 255 == 0).unwrap_or(false) {
            let s1 = u();
            s1.omode = 14;
            s1.build_def = d as i32;
            sound(b"addbuild");
            return true;
        }
    }
    let send_std = |ty: i32, p0: i32| {
        let target = ui::hover_unit();
        send::group_command(send::ORDERS_GROUP_COMMAND, 0, ty, shift as i32, target, None, p0, 0);
    };
    if contains(t, b"MOVEORD") {
        let new = match st.mv {
            0 => 1,
            1 => 2,
            _ => 0,
        };
        if st.mv != 4 {
            send_std(send::T_STANDING_MOVEORDER, new);
            st.mv = new;
        }
        sound(b"setmoveorders");
        reapply(l, uref);
        return true;
    }
    if contains(t, b"FIREORD") {
        let new = match st.fire {
            0 => 1,
            1 => 2,
            _ => 0,
        };
        if st.fire != 4 {
            send_std(send::T_STANDING_FIREORDER, new);
            st.fire = new;
        }
        sound(b"setfireorders");
        reapply(l, uref);
        return true;
    }
    if contains(t, b"STATUS") || contains(t, b"ONOFF") {
        if st.onoff == 0 || st.onoff == 2 {
            send_std(send::T_ACTIVATE, 0);
            st.onoff = 1;
        } else if st.onoff == 1 {
            send_std(send::T_DEACTIVATE, 0);
            st.onoff = 0;
        }
        sound(b"specialorders");
        reapply(l, uref);
        return true;
    }
    if contains(t, b"CLOAK") {
        if st.cloak != 0 {
            send_std(send::T_CLOAK_OFF, 0);
            st.cloak = 0;
        } else {
            send_std(send::T_CLOAK_ON, 0);
            st.cloak = 1;
        }
        sound(b"specialorders");
        reapply(l, uref);
        return true;
    }
    let mode = |m: i32| -> i32 {
        if pressed {
            m
        } else {
            1
        }
    };
    let set_mode = |m: i32, snd: &[u8]| {
        u().omode = mode(m);
        end_box();
        sound(snd);
    };
    if contains(t, b"MOVE") {
        set_mode(2, b"immediateorders");
    } else if contains(t, b"STOP") {
        u().omode = 1;
        end_box();
        send_std(send::T_STOP, 0);
        sound(b"immediateorders");
    } else if contains(t, b"ATTACK") {
        set_mode(3, b"immediateorders");
    } else if contains(t, b"BLAST") {
        set_mode(4, b"immediateorders");
    } else if contains(t, b"DEFEND") {
        set_mode(7, b"immediateorders");
    } else if contains(t, b"REPAIR") {
        set_mode(8, b"specialorders");
    } else if contains(t, b"PATROL") {
        set_mode(9, b"immediateorders");
    } else if contains(t, b"RECLAIM") {
        set_mode(12, b"specialorders");
    } else if contains(t, b"CAPTURE") {
        set_mode(13, b"specialorders");
    } else if contains(t, b"UNLOAD") {
        set_mode(5, b"specialorders");
    } else if contains(t, b"LOAD") {
        set_mode(6, b"immediateorders");
    } else if uref != 0 {
        // a queue build
        let n = if shift { 5 } else { 1 };
        let count = if btn != 0 { -n } else { n };
        #[cfg(feature = "mods")]
        let count = match find_type(t) {
            Some(d) => crate::mods::build_count(d, count),
            None => count,
        };
        #[cfg(feature = "mods")]
        if count == 0 {
            ww.changed = 1;
            return true;
        }
        send::queue_build(r16(uref + U_ID), count, t);
        let v = g().view;
        if r8(uref + U_OWNER) == r8(v + V_VIEWER) {
            sound(if count > 0 { b"addbuild" } else { b"subbuild" });
            crate::note_click_add(u().pass_tick as u32);
        }
        let weapon_stock = ordercur::def_of(uref)
            .and_then(|d| ordercur::weapon(d, 1))
            .map(|w| w.0.int(w.1, b"stockpile") == 1)
            .unwrap_or(false);
        if r8(uref + U_IMMOBILE) != 0 || weapon_stock {
            // the order is in the view of the next frame (the command is applied at once, the view is taken at the end of a tick)
            st.counts_unit = r16(uref + U_ID) as i32 + 1;
        }
        ww.changed = 1;
    }
    true
}

#[inline(never)]
unsafe fn reapply(l: &Layer, uref: usize) {
    apply_bits(l, if uref != 0 { Some(uref) } else { None });
    if let Some(top) = gui::top() {
        ui::target_layer(top);
        gui::redraw(top, true, false);
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// Page stepping (4.4.6).

#[inline(never)]
pub unsafe fn take_page_request() {
    let t = s();
    let order = [0usize, 1, 2, 3];
    for &k in order.iter() {
        if t.req[k] != 0 {
            t.req[k] = 0;
            let uid = u().focus_unit;
            let ur = if uid >= 0 { row(uid as u32) } else { 0 };
            match k {
                0 | 1 => {
                    if ur != 0 {
                        let def = r16(ur + U_UNIT_DEF_INDEX);
                        let last = page_count(def) - 1;
                        let id = r16(ur + U_ID) as usize;
                        if id < NID {
                            let cur = t.page[id] as i32;
                            let np = if k == 0 {
                                if cur == last { 1 } else { cur + 1 }
                            } else if cur < 2 {
                                last
                            } else {
                                cur - 1
                            };
                            t.page[id] = (np & 7) as u8;
                            t.page_open[id] = 1;
                        }
                        u().refresh = 1;
                    }
                    sound(b"nextbuildmenu");
                }
                2 => {
                    if ur != 0 {
                        let id = r16(ur + U_ID) as usize;
                        if id < NID {
                            t.page_open[id] = 1;
                        }
                        u().refresh = 1;
                    }
                }
                _ => {
                    if ur != 0 {
                        let id = r16(ur + U_ID) as usize;
                        if id < NID {
                            t.page_open[id] = 0;
                        }
                        u().refresh = 1;
                    }
                }
            }
            return;
        }
    }
}

/// The keys `.`, `,` and a digit (4.4.6): they act at once.
#[inline(never)]
pub unsafe fn page_key(code: u32) {
    let t = s();
    let uid = u().focus_unit;
    let ur = if uid >= 0 { row(uid as u32) } else { 0 };
    if code == b'.' as u32 || code == b',' as u32 {
        if ur != 0 {
            let def = r16(ur + U_UNIT_DEF_INDEX);
            let last = page_count(def) - 1;
            let id = r16(ur + U_ID) as usize;
            if id < NID {
                let open = t.page_open[id] != 0;
                let cur = t.page[id] as i32;
                if code == b'.' as u32 {
                    if !open {
                        t.page_open[id] = 1;
                        t.page[id] = 1;
                    } else if cur == last {
                        t.page_open[id] = 0;
                    } else {
                        t.page[id] = ((cur + 1) & 7) as u8;
                    }
                } else if !open {
                    t.page_open[id] = 1;
                    t.page[id] = (last & 7) as u8;
                } else if cur == 1 {
                    t.page_open[id] = 0;
                } else {
                    t.page[id] = ((cur - 1) & 7) as u8;
                }
            }
            u().refresh = 1;
        }
        sound(b"nextbuildmenu");
    } else if (b'1' as u32..=b'9' as u32).contains(&code) {
        if ur != 0 {
            let def = r16(ur + U_UNIT_DEF_INDEX);
            let n = code as i32 - b'1' as i32;
            if n < page_count(def) {
                let id = r16(ur + U_ID) as usize;
                if id < NID {
                    t.page_open[id] = (n > 0) as u8;
                    if n > 0 {
                        t.page[id] = n as u8;
                    }
                }
                u().refresh = 1;
                sound(b"nextbuildmenu");
            }
        }
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// Sim events (4.4.8).

#[inline(never)]
pub unsafe fn event(ev: usize, _tick: i32) {
    use crate::frame::*;
    let kind = ev_kind(ev);
    match kind {
        15 => {
            // SIM_EVENT_SELECTION_ORDERS_DIRTY
            let id = ev_arg(ev, 0) as u32;
            let ur = row(id);
            if ur != 0 && r8(ur + U_OWNER) as usize == controller() && ui::sel_has(id) {
                set_refresh();
            }
        }
        16 => {
            // SIM_EVENT_BUILD_MENU_UPDATE
            let id = ev_arg(ev, 0);
            if id >= 0 && u().focus_unit == id {
                let ur = row(id as u32);
                if ur != 0 {
                    if let Some(l) = gui::top() {
                        write_counts(l, ur);
                    }
                }
            }
        }
        18 => {
            // SIM_EVENT_GUI_CHANGED_IF_SCREEN: ignored unless the top layer is named BUILDER.GUI (QS8)
            if gui::top_is(b"BUILDER.GUI") {
                gui::w().changed = 1;
            }
        }
        20 => {
            // SIM_EVENT_POP_TO_GAME_LAYOUT: closes to the main layout, whether or not a dialog is open
            gui::pop_to_main();
            u().focus_unit = -1;
        }
        17 => {
            // SIM_EVENT_DESELECT_IF_INELIGIBLE: the unit leaves the selection when it is no longer an own selectable unit
            let id = ev_arg(ev, 0) as u32;
            if ui::sel_has(id) {
                let ur = row(id);
                if ur == 0 || !ordercur::own_selectable(ur) {
                    ui::sel_remove(id);
                }
                set_refresh();
            }
        }
        25 | 26 => {
            // SIM_EVENT_WATCH_PROMPT, SIM_EVENT_WATCH_MODE_NOTICE (4.8.7): for the controller only
            if ev_arg(ev, 0) as usize == controller() {
                // the watch flag of the speed page (frontend spec 4.D.4)
                crate::a::st().watch = 1;
                if kind == 25 {
                    crate::dlg::watch_prompt();
                } else {
                    crate::dlg::watch_notice();
                }
            }
        }
        _ => {}
    }
}

/// After the frame's ticks and its drawing (4.4.2, "The focus unit dies").
#[inline(never)]
pub unsafe fn focus_dies() {
    let s0 = u();
    if s0.focus_unit < 0 {
        return;
    }
    let ur = row(s0.focus_unit as u32);
    if ur == 0 || r16(ur + U_UNIT_DEF_INDEX) == 0 {
        back_to_main();
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// Placing a build site (4.4.7).

pub unsafe fn site_values(p: (i32, i32, i32)) {
    crate::site::values(p);
}

pub unsafe fn place_click(shift: bool) {
    crate::site::click(shift);
}
