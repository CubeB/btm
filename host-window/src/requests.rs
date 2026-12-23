//! What the presentation asks of the host besides frames: the game's files, the sound table, the sound and stream requests.
//!
//! `host-display.md` (section 2.1, "How the other requests reach the host") leaves the interface open; these functions take
//! the fields of a sound-log line and the stream request's path as given.

use std::sync::Arc;

use btm_raster::vfs::Vfs;

use crate::mixer::TableEntry;
use crate::sound::{decode_sound, Sound};
use crate::state::{audio, lock, log_line, now_ms, shared};

/// Mount the game directory the files layer reads.
pub fn set_game_dir(path: &std::path::Path) {
    *lock(&shared().vfs) = Some(Vfs::mount(path));
}

/// A file of the game, by its path with `/` or `\` between directories.
pub fn read_game_file(path: &str) -> Option<Vec<u8>> {
    let mut v = lock(&shared().vfs);
    v.as_mut()?.read(&path.replace('\\', "/"))
}

/// The file of a table entry or a `play_file` request: `sounds/<name>.WAV` with the extension taken off, the language's
/// directory first when the language is not empty.
fn sound_file(file: &str, language: &str) -> Option<Arc<Sound>> {
    let stem = match file.rfind('.') {
        Some(i) => &file[..i],
        None => file,
    };
    let mut paths = Vec::new();
    if !language.is_empty() {
        paths.push(format!("sounds-{language}/{stem}.WAV"));
    }
    paths.push(format!("sounds/{stem}.WAV"));
    for p in paths {
        if let Some(b) = read_game_file(&p) {
            return decode_sound(&b).map(Arc::new);
        }
    }
    None
}

/// The host's copy of the sound table, as `(logical name, file name)` for each entry in order. The files are read now.
pub fn set_sound_table(entries: &[(Option<String>, String)], language: &str) {
    // The table holds at most 255 entries (host-display Q6.9).
    let table = entries
        .iter()
        .take(255)
        .map(|(logical, file)| TableEntry {
            logical: logical.clone(),
            file: file.clone(),
            sound: sound_file(file, language),
        })
        .collect();
    lock(&audio().mixer).set_table(table);
}

/// The mixing-voices setting (1 to 32).
pub fn set_mixing_voices(n: i32) {
    lock(&audio().mixer).max_voices = n.clamp(1, 32) as usize;
}

/// The map of the game in progress: its width and height in cells (words 1 and 2 of its header) set the far limit of a
/// placed sound.
pub fn set_map(name: &str) -> bool {
    let Some(h) = read_game_file(&format!("maps/{name}.tnt")) else {
        return false;
    };
    let word = |i: usize| {
        h.get(i * 4..i * 4 + 4)
            .map(|b| i32::from_le_bytes(b.try_into().unwrap()))
    };
    match (word(1), word(2)) {
        (Some(w), Some(hh)) => {
            lock(&audio().mixer).set_limits(w, hh);
            true
        }
        _ => false,
    }
}

/// One sound request: the kind, name, volume and position of a line of `docs/sound-log.md`.
pub fn sound_request(
    kind: &str,
    name: &str,
    volume: i32,
    pos: Option<(i32, i32, i32)>,
    language: &str,
) {
    let a = audio();
    let place = pos.map(|(x, _, z)| (x, z));
    match kind {
        "play" | "loop" => {
            let mut m = lock(&a.mixer);
            if let Some(e) = m.lookup(name) {
                m.play(e, kind == "loop", volume, place);
            }
        }
        "play_file" => {
            // The Test button's raw path is read as it is; any other name is `sounds/<name>.WAV`.
            let sound = if name == "explode.wav" {
                read_game_file("sounds/explode.wav")
                    .and_then(|b| decode_sound(&b))
                    .map(Arc::new)
            } else {
                sound_file(name, language)
            };
            lock(&a.mixer).play_file(sound, volume, now_ms());
        }
        "stop_all" => lock(&a.mixer).stop_all(),
        "stop_stream" => lock(&a.mixer).stream_stop(),
        "wav" | "wav_loop" | "wav_file" => {
            let sound = if kind == "wav_file" {
                sound_file(name, language)
            } else {
                let m = lock(&a.mixer);
                m.lookup(name).and_then(|e| m.entry_sound(e))
            };
            if let Some(s) = sound {
                lock(&a.mixer).plain_play(s, kind == "wav_loop");
            }
        }
        other => log_line(&format!("unknown sound request {other}")),
    }
}

/// A sound of a client script (`specs/client-lua.md`, section 4.3): its samples, its amplitude and its place from the view's middle.
pub fn client_sound(sound: Arc<Sound>, volume: f32, place: Option<(i32, i32)>) {
    lock(&audio().mixer).client_play(sound, volume as f64, place);
}

/// The stream request: play the file as the mission data names it, at the effects master, once. A stream replaces another.
pub fn stream_request(path: &str) {
    match read_game_file(path).and_then(|b| decode_sound(&b)) {
        Some(s) => lock(&audio().mixer).stream_start(Arc::new(s)),
        None => log_line(&format!("the stream file {path} cannot be read")),
    }
}
