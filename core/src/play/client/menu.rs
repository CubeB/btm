//! The mod menu (`specs/client-lua.md`, section 4.10): a panel over the battle with each script mod's switch and client settings. The
//! host draws it and takes its input before any mod's, so a mod can neither hide nor imitate a change.
use super::draw::{spell, NO_BACKGROUND};
use super::{Client, State, DIALOG, MIDDLE_DOWN, WHEEL};
use crate::mods::manifest::SettingKind;
use crate::mods::session::{self, Change, ScriptMod, Setting};
use crate::play::host::Host;
use crate::play::present::display::Rect;

const KEY_F10: i32 = 121;
const KEY_ESCAPE: i32 = 27;

const WIDTH: i32 = 360;
const HEAD: i32 = 24;
const FOOT: i32 = 20;
const ROW: i32 = 16;
/// Between the panel and the battle rect's top and bottom.
const MARGIN: i32 = 8;
/// From the panel's left edge: where a row's value starts, with its "less" button.
const VALUE: i32 = 210;
const BUTTON: i32 = 16;

#[derive(Default)]
pub struct Menu {
    open: bool,
    /// The first row shown.
    top: usize,
    /// The press of Escape that is held closed the menu, so its repeats aren't the game's.
    escape: bool,
}

/// A row: the mod, and its setting; None for the mod's own switch.
type Row = (usize, Option<usize>);

fn rows(defs: &[ScriptMod]) -> Vec<Row> {
    let of = |(i, d): (usize, &ScriptMod)| {
        let own = d.settings.iter().enumerate().filter(|(_, s)| s.change != Change::Never).map(move |(k, _)| (i, Some(k)));
        std::iter::once((i, None)).chain(own).collect::<Vec<Row>>()
    };
    defs.iter().enumerate().flat_map(of).collect()
}

/// The panel in the middle of the battle rect, and how many of `n` rows it shows.
fn place(state: &State, n: usize) -> (Rect, usize) {
    let r = state.shown_rect();
    let room = (r[3] - r[1] - 2 * MARGIN - HEAD - FOOT) / ROW;
    let shown = n.min(room.max(1) as usize);
    let (w, h) = (WIDTH.min(r[2] - r[0]), HEAD + FOOT + ROW * shown as i32);
    let (x, y) = ((r[0] + r[2] - w) / 2, (r[1] + r[3] - h) / 2);
    ([x, y, x + w, y + h], shown)
}

/// Takes a press, or a turn of the wheel, that is the menu's.
pub fn take(cl: &mut Client, kind: i32, a: i32, repeated: bool) -> bool {
    let [shift, ctrl, alt] = cl.modifiers();
    if kind == 1 {
        let menu = &mut cl.menu;
        let toggles = a == KEY_F10 && !ctrl && !alt;
        if toggles && !repeated {
            menu.open = !menu.open;
        }
        if a == KEY_ESCAPE && !repeated {
            menu.escape = std::mem::take(&mut menu.open);
        }
        return toggles || a == KEY_ESCAPE && menu.escape;
    }
    if !cl.menu.open || !matches!(kind, 5 | 7 | MIDDLE_DOWN | WHEEL) {
        return false;
    }
    let all = rows(&cl.defs);
    let (panel, shown) = place(&cl.state, all.len());
    let (x, y) = cl.pointer;
    if !(panel[0]..panel[2]).contains(&x) || !(panel[1]..panel[3]).contains(&y) {
        return false;
    }
    let last = all.len() - shown;
    cl.menu.top = cl.menu.top.min(last);
    if kind == WHEEL {
        cl.menu.top = (cl.menu.top as i64 - a as i64).clamp(0, last as i64) as usize;
    }
    if kind != 5 {
        return true;
    }
    let line = (y - panel[1] - HEAD).div_euclid(ROW);
    if line < 0 && x >= panel[2] - HEAD {
        cl.menu.open = false;
    }
    if !(0..shown as i32).contains(&line) {
        return true;
    }
    let (i, setting) = all[cl.menu.top + line as usize];
    let def = &mut cl.defs[i];
    let changed = match setting {
        None => {
            def.on = !def.on;
            true
        }
        Some(k) => {
            let steps = match x {
                _ if (panel[0] + VALUE..panel[0] + VALUE + BUTTON).contains(&x) => -1,
                _ if x >= panel[2] - BUTTON => 1,
                _ => 0,
            };
            let size = if ctrl { 100 } else if shift { 10 } else { 1 };
            change(&mut def.settings[k], steps, size)
        }
    };
    if changed {
        session::choose(def);
        cl.mods[i].stale = true;
    }
    true
}

/// Changes a setting for a click on its row: `steps` is -1 or 1 on a button of its value, else 0. Whether it has another value now.
fn change(s: &mut Setting, steps: i32, size: i32) -> bool {
    if s.change != Change::Any {
        return false;
    }
    let to = match &s.kind {
        SettingKind::Bool { .. } => s.word ^ 1,
        SettingKind::Int { min, max, .. } => (s.word as i32 as i64 + (steps * size) as i64).clamp(*min as i64, *max as i64) as i32 as u32,
        SettingKind::Choice { choices, .. } => (s.word as i32 + steps).rem_euclid(choices.len() as i32) as u32,
    };
    std::mem::replace(&mut s.word, to) != to
}

fn value(s: &Setting) -> String {
    match &s.kind {
        SettingKind::Bool { .. } => on_off(s.word != 0).to_string(),
        SettingKind::Int { .. } => (s.word as i32).to_string(),
        SettingKind::Choice { choices, .. } => choices.get(s.word as usize).cloned().unwrap_or_default(),
    }
}

fn on_off(on: bool) -> &'static str {
    if on { "On" } else { "Off" }
}

/// Whether the menu is on the screen; a dialog hides it, since the dialog has the input then.
pub fn shown(cl: &Client) -> bool {
    cl.menu.open && !cl.state.flag(DIALOG)
}

/// Draws the open menu.
pub fn draw(h: &mut Host) {
    let Some(cl) = h.client.as_deref_mut().filter(|cl| shown(cl)) else { return };
    let Some(p) = h.present.as_deref_mut() else { return };
    let (d, files) = (&mut p.disp, h.files.as_ref());
    let [back, bar, edge, plain, dim, good, poor] =
        [[16, 16, 24], [44, 48, 72], [150, 150, 160], [230, 230, 230], [130, 130, 130], [90, 220, 90], [230, 90, 70]].map(|c| cl.ground.nearest(c));
    let all = rows(&cl.defs);
    let (r, shown) = place(&cl.state, all.len());
    let top = cl.menu.top.min(all.len() - shown);
    d.target(b"screen");
    d.set_clip(r[0], r[1], r[2], r[3]);
    d.add("fill", d.clip, &back.to_string(), None);
    d.add("fill", [r[0], r[1], r[2], r[1] + HEAD - 4], &bar.to_string(), None);
    d.add("outline", d.clip, &format!("{} {} {} {} {edge}", r[0], r[1], r[2] - 1, r[3] - 1), None);
    // a text is cut to its room: the display leaves out one that passes the clip
    let mut text = |font: &[u8], x: i32, y: i32, end: i32, t: &str, color: i32| {
        let mut left = end - x;
        let Some(f) = d.font(files, font) else { return };
        let fits = |b: &&u8| {
            left -= f.glyph(**b).map_or(0, |g| g.width as i32);
            left > 0
        };
        let cut: Vec<u8> = t.as_bytes().iter().take_while(fits).copied().collect();
        d.text(files, font, [color, NO_BACKGROUND, NO_BACKGROUND], x, y, &spell(&cut));
    };
    text(b"comix", r[0] + 8, r[1] + 3, r[2] - HEAD, "Mods", plain);
    text(b"comix", r[2] - 14, r[1] + 3, r[2], "x", plain);
    for (line, (i, setting)) in all.iter().skip(top).take(shown).enumerate() {
        let (y, def) = (r[1] + HEAD + ROW * line as i32 + 2, &cl.defs[*i]);
        let (from, to) = (r[0] + VALUE, r[2] - BUTTON);
        let Some(s) = setting.map(|k| &def.settings[k]) else {
            let failed = def.used().next().is_some() && cl.mods.get(*i).is_some_and(|m| m.inst.is_none() && !m.stale);
            let (state, color) = if failed { ("Stopped by an error", poor) } else { (on_off(def.on), if def.on { good } else { dim }) };
            text(b"smlfont", r[0] + 8, y, from, &def.name, plain);
            text(b"smlfont", from + BUTTON, y, r[2], state, color);
            continue;
        };
        let locked = s.change != Change::Any;
        let color = if locked || !def.on { dim } else { plain };
        text(b"smlfont", r[0] + 20, y, from, &s.name.replace('_', " "), color);
        text(b"smlfont", from + BUTTON, y, to, &if locked { format!("{} (set before a match)", value(s)) } else { value(s) }, color);
        if !locked && !matches!(s.kind, SettingKind::Bool { .. }) {
            text(b"smlfont", from + 4, y, from + BUTTON, "<", color);
            text(b"smlfont", to + 4, y, r[2], ">", color);
        }
    }
    let more = if shown < all.len() { format!("{}-{} of {}: turn the wheel. F10 closes", top + 1, top + shown, all.len()) } else { "F10 closes".to_string() };
    text(b"smlfont", r[0] + 8, r[3] - FOOT + 4, r[2], &more, dim);
}
