//! The local store (`specs/mods.md`, section 4.2): a folder btm only reads, each file at `blobs/<2 hex>/<64 hex>`.
use super::{hex, sha256, Digest};
use std::path::PathBuf;

#[derive(Clone, Debug)]
pub struct Store {
    pub root: Option<PathBuf>,
}

/// Why a file of the store can't be read.
#[derive(Debug, PartialEq)]
pub enum Missing {
    NotThere,
    /// The file's bytes don't have the digest of its name.
    Mismatch,
}

impl Missing {
    pub fn text(&self, d: &Digest) -> String {
        match self {
            Missing::NotThere => format!("{} is not in the store", hex(d)),
            Missing::Mismatch => format!("{} in the store doesn't match its digest", hex(d)),
        }
    }
}

fn env(k: &str) -> Option<String> {
    std::env::var(k).ok().filter(|v| !v.is_empty())
}

impl Store {
    /// The store: `--mod-store`, else `BTM_MOD_STORE`, else the per-user data folder of the system.
    pub fn locate(arg: Option<&str>) -> Store {
        if let Some(a) = arg {
            return Store { root: Some(PathBuf::from(a)) };
        }
        if let Some(e) = env("BTM_MOD_STORE") {
            return Store { root: Some(PathBuf::from(e)) };
        }
        Store { root: default_root() }
    }

    pub fn at(dir: impl Into<PathBuf>) -> Store {
        Store { root: Some(dir.into()) }
    }

    pub fn path_of(&self, d: &Digest) -> Option<PathBuf> {
        let h = hex(d);
        Some(self.root.as_ref()?.join("blobs").join(&h[..2]).join(&h))
    }

    /// The file of digest `d`, its digest checked.
    pub fn read(&self, d: &Digest) -> Result<Vec<u8>, Missing> {
        let p = self.path_of(d).ok_or(Missing::NotThere)?;
        let b = std::fs::read(p).map_err(|_| Missing::NotThere)?;
        if sha256(&b) != *d {
            return Err(Missing::Mismatch);
        }
        Ok(b)
    }
}

#[cfg(windows)]
fn default_root() -> Option<PathBuf> {
    env("LOCALAPPDATA").map(|a| PathBuf::from(a).join("btm").join("store"))
}

#[cfg(target_os = "macos")]
fn default_root() -> Option<PathBuf> {
    env("HOME").map(|h| PathBuf::from(h).join("Library").join("Application Support").join("btm").join("store"))
}

#[cfg(not(any(windows, target_os = "macos")))]
fn default_root() -> Option<PathBuf> {
    match env("XDG_DATA_HOME") {
        Some(x) => Some(PathBuf::from(x).join("btm").join("store")),
        None => env("HOME").map(|h| PathBuf::from(h).join(".local").join("share").join("btm").join("store")),
    }
}

/// The player's own folder for what client mods keep, beside the default store (`specs/client-lua.md`, section 4.3).
pub fn client_saves() -> Option<PathBuf> {
    default_root().map(|r| r.with_file_name("client-saves"))
}

/// A store in a fresh folder of the system's temporary directory, for tests.
#[cfg(test)]
pub struct TestStore {
    pub dir: PathBuf,
}

#[cfg(test)]
impl TestStore {
    pub fn new(tag: &str) -> TestStore {
        static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        let n = N.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        let dir = std::env::temp_dir().join(format!("btm-mods-{tag}-{}-{n}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        TestStore { dir }
    }
    pub fn store(&self) -> Store {
        Store::at(&self.dir)
    }
    /// Puts `bytes` in the store under their digest.
    pub fn put(&self, bytes: &[u8]) -> Digest {
        let d = sha256(bytes);
        let h = hex(&d);
        let p = self.dir.join("blobs").join(&h[..2]);
        std::fs::create_dir_all(&p).unwrap();
        std::fs::write(p.join(&h), bytes).unwrap();
        d
    }
}

#[cfg(test)]
impl Drop for TestStore {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_is_read_by_its_digest_and_checked() {
        let t = TestStore::new("read");
        let d = t.put(b"hello");
        let s = t.store();
        assert_eq!(s.read(&d).unwrap(), b"hello");
        let h = hex(&d);
        assert!(s.path_of(&d).unwrap().ends_with(format!("blobs/{}/{h}", &h[..2])));
        assert_eq!(s.read(&sha256(b"other")), Err(Missing::NotThere));
        std::fs::write(s.path_of(&d).unwrap(), b"tampered").unwrap();
        assert_eq!(s.read(&d), Err(Missing::Mismatch));
        assert!(Missing::Mismatch.text(&d).contains("doesn't match"));
    }

    #[test]
    fn the_argument_comes_before_the_environment() {
        assert_eq!(Store::locate(Some("/x/store")).root, Some(PathBuf::from("/x/store")));
    }
}
