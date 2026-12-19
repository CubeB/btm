//! The channel between the multiplayer build of the presentation module and the host program's network side
//! (docs/multiplayer-implementation.md, section 10.3): the import group `netlobby`, which only that build imports.
//!
//! The host program installs a backend (`install`); with none installed every call answers "multiplayer is not available": `State`
//! gives no record, `Act` refuses, the clipboard is empty. Nothing here runs in `core play` or any path with the plain module: the plain
//! module imports nothing of this group, and no backend is installed there.
//!
//! The calls, pull style, so that text of any length passes:
//!
//! | Call | What |
//! | --- | --- |
//! | `State(buf, cap) -> len` | the session as the module must show it, one record (its layout is the backend's and the module's: see `btm-netplay`'s `menu.rs`). The length of the whole record; it is written only when it fits `cap` |
//! | `Act(kind, a, b, ptr, len) -> ok` | asks the backend to do something (host, join, set the map, start, ...) |
//! | `ClipboardGet(buf, cap) -> len`, `ClipboardSet(ptr, len) -> ok` | the system clipboard as text |
use super::host::Host;
use super::lockstep_hook::Lockstep;
use super::machine::{ai32, au32, ret_i32, Native};
use std::sync::Mutex;
use crate::wasm::Caller;

/// What the core declares of the group, as `core/manifest.json` declares its other groups: added to the core's manifest only for a
/// machine that loads the multiplayer build (machine.rs), so that every other machine checks against the manifest unchanged.
pub fn declare(core: &mut serde_json::Value) {
    core["majors"]["netlobby"] = serde_json::json!(1);
    core["signatures"]["netlobby"] = serde_json::json!({
        "State": [["linear", "int"], "int"],
        "Act": [["int", "int", "int", "linear", "int"], "int"],
        "ClipboardGet": [["linear", "int"], "int"],
        "ClipboardSet": [["linear", "int"], "int"],
    });
}

/// A match the backend has fixed, for the core's loop to play (docs/multiplayer-implementation.md, section 10.4).
pub struct NetStart {
    /// The match's text with this machine's `local_player` line.
    pub scenario: String,
    pub hash_every: u32,
    /// Where a desync's dump goes.
    pub dump_dir: Option<String>,
    pub hook: Box<dyn Lockstep + Send>,
}

/// The network side the host program installs.
pub trait NetLobby: Send {
    /// The record `State` gives the module.
    fn state(&mut self) -> Vec<u8>;
    /// What the module asks for; false when it cannot be done now.
    fn act(&mut self, kind: i32, a: i32, b: i32, text: &[u8]) -> bool;
    /// The clipboard's text, or None when there is no clipboard or no text on it.
    fn clipboard_get(&mut self) -> Option<String>;
    fn clipboard_set(&mut self, text: &str) -> bool;
    /// The match, once it is fixed and joined: the core plays it. Taken once.
    fn take_match(&mut self) -> Option<NetStart>;
    /// The match the core played has ended, with the reason in a sentence; `failed` when it ended by a fault (a lost connection, a
    /// desync) and not by its decision or the player.
    fn match_over(&mut self, why: &str, failed: bool);
    /// True once the player has left the screens after a match (the score screen's button): the core goes back to the menus.
    fn left_score(&mut self) -> bool;
}

static LOBBY: Mutex<Option<Box<dyn NetLobby>>> = Mutex::new(None);

/// Installs the backend for every session of this process that loads the multiplayer build of the presentation module.
pub fn install(b: Box<dyn NetLobby>) {
    *LOBBY.lock().unwrap_or_else(|e| e.into_inner()) = Some(b);
}

pub fn installed() -> bool {
    LOBBY.lock().map(|g| g.is_some()).unwrap_or(false)
}

/// Runs `f` with the backend, when one is installed. The lock is held only for `f`: the module never runs inside it.
pub fn with<R>(f: impl FnOnce(&mut dyn NetLobby) -> R) -> Option<R> {
    let mut g = LOBBY.lock().unwrap_or_else(|e| e.into_inner());
    g.as_mut().map(|b| f(b.as_mut()))
}

/// The host functions of the group.
pub fn resolve(name: &str) -> Option<Native> {
    Some(match name {
        "State" => |c, p, r| {
            let (buf, cap) = (au32(p, 0), au32(p, 1));
            let rec = with(|b| b.state()).unwrap_or_default();
            let h = c.data();
            if !rec.is_empty() && rec.len() <= cap as usize && h.mem.ok(buf, rec.len()) {
                h.mem.write(buf, &rec);
            }
            ret_i32(r, rec.len() as i32);
            Ok(())
        },
        "Act" => |c, p, r| {
            let (kind, a, b, ptr, len) = (ai32(p, 0), ai32(p, 1), ai32(p, 2), au32(p, 3), au32(p, 4).min(4096));
            let text = read(c, ptr, len);
            let ok = with(|lb| lb.act(kind, a, b, &text)).unwrap_or(false);
            ret_i32(r, ok as i32);
            Ok(())
        },
        "ClipboardGet" => |c, p, r| {
            let (buf, cap) = (au32(p, 0), au32(p, 1));
            let t = with(|b| b.clipboard_get()).flatten().unwrap_or_default();
            let bytes = t.as_bytes();
            let n = bytes.len().min(cap as usize);
            let h = c.data();
            if n > 0 && h.mem.ok(buf, n) {
                h.mem.write(buf, &bytes[..n]);
                ret_i32(r, n as i32);
            } else {
                ret_i32(r, 0);
            }
            Ok(())
        },
        "ClipboardSet" => |c, p, r| {
            let (ptr, len) = (au32(p, 0), au32(p, 1).min(4096));
            let text = read(c, ptr, len);
            let t = String::from_utf8_lossy(&text).into_owned();
            let ok = with(|b| b.clipboard_set(&t)).unwrap_or(false);
            ret_i32(r, ok as i32);
            Ok(())
        },
        _ => return None,
    })
}

/// The bytes the module passed, or none when they lie outside its memory.
fn read(c: &mut Caller<'_, Host>, ptr: u32, len: u32) -> Vec<u8> {
    let h = c.data();
    if len == 0 || !h.mem.ok(ptr, len as usize) {
        return Vec::new();
    }
    h.mem.read(ptr, len as usize)
}
