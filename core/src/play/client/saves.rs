//! What the mods keep from one match to the next on the player's machine (`specs/client-lua.md`, section 4.3, `Client.save`): a text a
//! mod, in a file of the player's data folder.
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

pub const MAX_TEXT: usize = 4096;
/// The variable that names the folder; without it only a run with a player at it keeps texts, in the player's own.
const FOLDER: &str = "BTM_CLIENT_SAVES";
const PAUSE: Duration = Duration::from_secs(1);

#[derive(Default)]
pub struct Saves {
    folder: Option<PathBuf>,
    texts: HashMap<String, Text>,
    /// A write goes on beside the frames, one at a time.
    writing: Option<JoinHandle<()>>,
}

struct Text {
    text: Option<Vec<u8>>,
    changed: bool,
    written: Option<Instant>,
}

/// The file of a mod: letters and digits of its name to tell it by, and a digest that no other name has.
fn file_name(of: &str) -> String {
    let plain: String = of.chars().take(40).map(|c| if c.is_ascii_alphanumeric() { c } else { '_' }).collect();
    format!("{plain}-{}.txt", &crate::mods::hex(&crate::mods::sha256(of.as_bytes()))[..16])
}

fn read(path: &Path) -> Option<Vec<u8>> {
    use std::io::Read;
    let mut b = Vec::new();
    std::fs::File::open(path).ok()?.take(MAX_TEXT as u64 + 1).read_to_end(&mut b).ok()?;
    Some(b).filter(|b| b.len() <= MAX_TEXT)
}

/// Writes the file whole or leaves the one that is there.
fn write(path: &Path, text: &[u8]) {
    let part = path.with_extension(format!("{}.tmp", std::process::id()));
    let done = path.parent().map_or(Ok(()), std::fs::create_dir_all).and_then(|_| std::fs::write(&part, text)).and_then(|_| std::fs::rename(&part, path));
    if let Err(e) = done {
        let _ = std::fs::remove_file(&part);
        eprintln!("mods: {} is not written: {e}", path.display());
    }
}

impl Saves {
    #[cfg(test)]
    fn at(folder: &Path) -> Saves {
        let mut s = Saves::default();
        s.folder = Some(folder.to_path_buf());
        s
    }

    /// A match starts. `player`: a player sits at it, not a script.
    pub fn open(&mut self, player: bool) {
        let given = std::env::var_os(FOLDER).filter(|v| !v.is_empty()).map(PathBuf::from);
        self.folder = given.or_else(|| crate::mods::store::client_saves().filter(|_| player));
    }

    fn of(&mut self, name: &str) -> Option<&mut Text> {
        let folder = self.folder.as_ref()?;
        Some(self.texts.entry(name.to_string()).or_insert_with(|| Text { text: read(&folder.join(file_name(name))), changed: false, written: None }))
    }

    pub fn get(&mut self, name: &str) -> Option<Vec<u8>> {
        self.of(name)?.text.clone()
    }

    /// Whether the text is kept: not one that is too long, nor any without a folder.
    pub fn put(&mut self, name: &str, text: &[u8]) -> bool {
        let Some(t) = self.of(name).filter(|_| text.len() <= MAX_TEXT) else { return false };
        if t.text.as_deref() != Some(text) {
            (t.text, t.changed) = (Some(text.to_vec()), true);
        }
        true
    }

    fn next(&mut self, all: bool) -> Option<(PathBuf, Vec<u8>)> {
        let folder = self.folder.as_ref()?;
        let (name, t) = self.texts.iter_mut().find(|(_, t)| t.changed && (all || t.written.is_none_or(|w| w.elapsed() >= PAUSE)))?;
        (t.changed, t.written) = (false, Some(Instant::now()));
        Some((folder.join(file_name(name)), t.text.clone()?))
    }

    /// Once a frame: starts writing a changed text, each mod's at most once a second.
    pub fn frame(&mut self) {
        if self.writing.as_ref().is_some_and(|w| !w.is_finished()) {
            return;
        }
        if let Some((path, text)) = self.next(false) {
            self.writing = std::thread::Builder::new().spawn(move || write(&path, &text)).ok();
        }
    }

    /// Writes all that is changed, and forgets it: another process may write before the next match.
    pub fn close(&mut self) {
        if let Some(w) = self.writing.take() {
            let _ = w.join();
        }
        while let Some((path, text)) = self.next(true) {
            write(&path, &text);
        }
        self.texts.clear();
        self.folder = None;
    }
}

impl Drop for Saves {
    fn drop(&mut self) {
        self.close();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_text_is_kept_by_the_mods_name_inside_the_folder() {
        let store = crate::mods::store::TestStore::new("saves");
        let folder = store.dir.join("new");
        let open = || Saves::at(&folder);
        let mut s = open();
        assert_eq!(s.get("An Example"), None);
        assert!(s.put("An Example", b"a") && s.put("..\\..\\x/y:z", b"b") && s.put("An Example", b"c\0\xff"));
        assert!(!s.put("An Example", &[0; MAX_TEXT + 1]));
        drop(s);
        let names: Vec<_> = std::fs::read_dir(&folder).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap()).collect();
        assert_eq!(names.len(), 2, "{names:?}");
        assert!(names.iter().all(|n| n.bytes().all(|b| b.is_ascii_alphanumeric() || b"_-.".contains(&b))));
        let mut s = open();
        assert_eq!((s.get("An Example"), s.get("..\\..\\x/y:z"), s.get("an example")), (Some(b"c\0\xff".to_vec()), Some(b"b".to_vec()), None));
        // a file that is no text of ours, and one that can't be read
        std::fs::write(folder.join(file_name("Long")), [0; MAX_TEXT + 1]).unwrap();
        std::fs::create_dir(folder.join(file_name("Folder"))).unwrap();
        assert_eq!((s.get("Long"), s.get("Folder")), (None, None));
    }

    #[test]
    fn a_mods_text_is_written_once_a_second_at_most() {
        let store = crate::mods::store::TestStore::new("saves");
        let mut s = Saves::at(&store.dir);
        assert!(s.put("M", b"1"));
        assert!(s.next(false).is_some());
        assert!(s.put("M", b"2"));
        assert!(s.next(false).is_none());
        assert_eq!(s.next(true).unwrap().1, b"2");
        assert!(s.put("M", b"2") && s.next(true).is_none());
    }

    #[test]
    fn without_a_folder_nothing_is_kept() {
        let mut s = Saves::default();
        assert!(!s.put("M", b"1"));
        assert_eq!(s.get("M"), None);
    }
}
