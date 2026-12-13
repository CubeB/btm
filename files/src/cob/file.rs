//! The reading of a COB file the files gate judges: the header, the tables and the code
//! as the game loads them (`docs/files-gate.md`, "COB, GAF and 3DO"), without the checks
//! of [`super::Program::load`]. The game reads nothing it is not asked for, so every
//! count is a signed word and a negative one gives an empty list.
//!
//! This file is not ported from Nanolathe; it is written for this crate from the files
//! gate's page.

use std::fmt;

/// The words of a COB file: eleven header words, then tables at their offsets.
const HEADER_WORDS: usize = 11;

/// Why a table or a name lies outside the file. The game reads outside the file then,
/// which gives no value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FileError {
    /// The file is shorter than the header.
    HeaderTooShort,
    /// A table of this name does not lie inside the file.
    TableOutsideFile(&'static str),
    /// A name has no NUL inside the file.
    NameOutsideFile,
}

impl fmt::Display for FileError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            FileError::HeaderTooShort => f.write_str("cob: file is shorter than its header"),
            FileError::TableOutsideFile(what) => {
                write!(f, "cob: the {what} lies outside the file")
            }
            FileError::NameOutsideFile => f.write_str("cob: a name lies outside the file"),
        }
    }
}

impl std::error::Error for FileError {}

/// What the game reads of a COB file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CobFile {
    pub version: i32,
    /// Each script's name and the index of its first code word.
    pub scripts: Vec<(Vec<u8>, i32)>,
    pub pieces: Vec<Vec<u8>>,
    /// The static variable count as the file states it, negative included.
    pub statics: i32,
    /// The two words of each pair.
    pub pairs: Vec<(i32, i32)>,
    pub code: Vec<i32>,
}

fn word(data: &[u8], at: usize) -> Option<i32> {
    let bytes = data.get(at..at.checked_add(4)?)?;
    let [a, b, c, d] = *bytes else {
        return None;
    };
    Some(i32::from_le_bytes([a, b, c, d]))
}

/// The `count` words from `offset`, `count` and `offset` as signed words; a count of
/// 0 or less is an empty table whatever the offset.
fn table(
    data: &[u8],
    what: &'static str,
    offset: i32,
    count: i32,
    stride: usize,
) -> Result<Vec<usize>, FileError> {
    let Ok(count) = usize::try_from(count) else {
        return Ok(Vec::new());
    };
    if count == 0 {
        return Ok(Vec::new());
    }
    let outside = FileError::TableOutsideFile(what);
    let start = usize::try_from(offset).map_err(|_| outside)?;
    let size = count.checked_mul(stride).ok_or(outside)?;
    let end = start.checked_add(size).ok_or(outside)?;
    if end > data.len() {
        return Err(outside);
    }
    Ok((0..count).map(|n| start + n * stride).collect())
}

fn name(data: &[u8], offset: i32) -> Result<Vec<u8>, FileError> {
    let start = usize::try_from(offset).map_err(|_| FileError::NameOutsideFile)?;
    let tail = data.get(start..).ok_or(FileError::NameOutsideFile)?;
    let end = tail
        .iter()
        .position(|&b| b == 0)
        .ok_or(FileError::NameOutsideFile)?;
    Ok(tail.get(..end).unwrap_or(&[]).to_vec())
}

/// Reads the COB file `data` as the game does.
pub fn read_file(data: &[u8]) -> Result<CobFile, FileError> {
    if data.len() < HEADER_WORDS * 4 {
        return Err(FileError::HeaderTooShort);
    }
    let header = |n: usize| word(data, n * 4).ok_or(FileError::HeaderTooShort);
    let version = header(0)?;
    let script_count = header(1)?;
    let piece_count = header(2)?;
    let code_length = header(3)?;
    let statics = header(4)?;
    let pair_count = header(5)?;
    let start_table = header(6)?;
    let script_names = header(7)?;
    let piece_names = header(8)?;
    let code_offset = header(9)?;
    let pair_table = header(10)?;

    let starts = table(data, "script start table", start_table, script_count, 4)?;
    let script_name_slots = table(data, "script name table", script_names, script_count, 4)?;
    let mut scripts = Vec::with_capacity(starts.len());
    for (&start_at, &name_at) in starts.iter().zip(&script_name_slots) {
        let start =
            word(data, start_at).ok_or(FileError::TableOutsideFile("script start table"))?;
        let at = word(data, name_at).ok_or(FileError::TableOutsideFile("script name table"))?;
        scripts.push((name(data, at)?, start));
    }
    let piece_slots = table(data, "piece name table", piece_names, piece_count, 4)?;
    let mut pieces = Vec::with_capacity(piece_slots.len());
    for &slot in &piece_slots {
        let at = word(data, slot).ok_or(FileError::TableOutsideFile("piece name table"))?;
        pieces.push(name(data, at)?);
    }
    let pair_slots = table(data, "pair table", pair_table, pair_count, 8)?;
    let mut pairs = Vec::with_capacity(pair_slots.len());
    for &slot in &pair_slots {
        let first = word(data, slot).ok_or(FileError::TableOutsideFile("pair table"))?;
        let second = word(data, slot + 4).ok_or(FileError::TableOutsideFile("pair table"))?;
        pairs.push((first, second));
    }
    let code_slots = table(data, "code", code_offset, code_length, 4)?;
    let code = code_slots
        .iter()
        .map(|&slot| word(data, slot).ok_or(FileError::TableOutsideFile("code")))
        .collect::<Result<Vec<_>, _>>()?;
    Ok(CobFile {
        version,
        scripts,
        pieces,
        statics,
        pairs,
        code,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn words(values: &[i32]) -> Vec<u8> {
        values.iter().flat_map(|v| v.to_le_bytes()).collect()
    }

    #[test]
    fn a_negative_count_gives_an_empty_list_and_a_negative_static_count_is_kept() {
        let data = words(&[4, -1, -3, -1, -2, -1, 0, 0, 0, 0, 0]);
        let file = read_file(&data);
        assert_eq!(
            file,
            Ok(CobFile {
                version: 4,
                scripts: vec![],
                pieces: vec![],
                statics: -2,
                pairs: vec![],
                code: vec![],
            })
        );
    }

    #[test]
    fn scripts_pieces_pairs_and_code_are_read_from_their_tables() {
        // The header is 44 bytes: starts at 44, script names at 52, piece names at 60,
        // code at 64, pairs at 72 and the strings at 80.
        let mut data = words(&[4, 2, 1, 2, 7, 1, 44, 52, 60, 64, 72]);
        data.extend(words(&[0, 3]));
        data.extend(words(&[80, 82]));
        data.extend(words(&[84]));
        data.extend(words(&[-5, 9]));
        data.extend(words(&[11, 22]));
        data.extend(b"A\0B\0P\0");
        let file = read_file(&data);
        assert_eq!(
            file,
            Ok(CobFile {
                version: 4,
                scripts: vec![(b"A".to_vec(), 0), (b"B".to_vec(), 3)],
                pieces: vec![b"P".to_vec()],
                statics: 7,
                pairs: vec![(11, 22)],
                code: vec![-5, 9],
            })
        );
    }

    #[test]
    fn a_table_past_the_end_is_an_error() {
        let data = words(&[4, 100000, 0, 0, 0, 0, 44, 44, 44, 44, 44]);
        assert_eq!(
            read_file(&data),
            Err(FileError::TableOutsideFile("script start table"))
        );
        assert_eq!(read_file(&[0u8; 8]), Err(FileError::HeaderTooShort));
    }
}
