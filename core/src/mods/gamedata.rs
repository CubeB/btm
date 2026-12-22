//! The game data digest (`specs/mods.md`, section 5.2): the archives the mount sequence mounted, by name and content.
use super::{sha256, Digest};

/// The digest of the archives `(file name, bytes)`, in mount order.
pub fn digest_of(archives: &[(String, Vec<u8>)]) -> Digest {
    let mut b = b"btm game data ".to_vec();
    b.extend_from_slice(&1u32.to_le_bytes());
    b.extend_from_slice(&(archives.len() as u32).to_le_bytes());
    for (name, bytes) in archives {
        let n = name.to_ascii_lowercase();
        b.extend_from_slice(&(n.len() as u32).to_le_bytes());
        b.extend_from_slice(n.as_bytes());
        b.extend_from_slice(&sha256(bytes));
    }
    sha256(&b)
}

/// The game data digest of a mounted namespace: every archive is read whole.
pub fn of_files(files: &files::vfs::GameFiles) -> Result<Digest, String> {
    let mut v = Vec::new();
    for (name, path) in files.mounted_archives() {
        let b = std::fs::read(&path).map_err(|e| format!("mods: cannot read the archive {}: {e}", path.display()))?;
        v.push((name, b));
    }
    Ok(digest_of(&v))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_encoding_is_pinned() {
        let mut want = b"btm game data ".to_vec();
        want.extend_from_slice(&[1, 0, 0, 0, 1, 0, 0, 0, 9, 0, 0, 0]);
        want.extend_from_slice(b"rev31.gp3");
        want.extend_from_slice(&sha256(b"abc"));
        assert_eq!(digest_of(&[("REV31.GP3".to_string(), b"abc".to_vec())]), sha256(&want));
        assert_eq!(super::super::hex(&digest_of(&[])), super::super::hex(&sha256(b"btm game data \x01\0\0\0\0\0\0\0")));
    }
}
