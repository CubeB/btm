//! The sound files of `host-display.md`, section Audio, "The sound files": the three layouts and the samples they hold.

/// A decoded sound: signed 16-bit samples, `channels` of them to a frame, interleaved.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sound {
    pub rate: u32,
    pub channels: usize,
    pub data: Vec<i16>,
}

impl Sound {
    pub fn frames(&self) -> usize {
        self.data.len() / self.channels.max(1)
    }

    /// The sample of frame `i` for the left (`ch` 0) or right (`ch` 1) channel; a mono sound is both.
    pub fn sample(&self, i: usize, ch: usize) -> i16 {
        let c = if self.channels > 1 {
            ch.min(self.channels - 1)
        } else {
            0
        };
        self.data.get(i * self.channels + c).copied().unwrap_or(0)
    }
}

fn u16at(b: &[u8], i: usize) -> Option<u16> {
    Some(u16::from_le_bytes(b.get(i..i + 2)?.try_into().ok()?))
}

fn u32at(b: &[u8], i: usize) -> Option<u32> {
    Some(u32::from_le_bytes(b.get(i..i + 4)?.try_into().ok()?))
}

fn unsigned8(b: &[u8]) -> Vec<i16> {
    b.iter().map(|&s| (s as i16 - 128) * 256).collect()
}

/// Read a sound file: headered raw, RIFF WAVE or anything else (raw 8-bit mono at 11025).
pub fn decode_sound(b: &[u8]) -> Option<Sound> {
    if b.len() >= 36 && &b[0..4] == b"DIGI" && &b[8..12] == b"HSHD" && &b[32..36] == b"SDAT" {
        let mut rate = u32at(b, 22)?;
        if rate == 11000 {
            rate = 11025;
        }
        if rate == 0 {
            return None;
        }
        let body = b.get(40..).unwrap_or(&[]);
        return Some(Sound {
            rate,
            channels: 1,
            data: unsigned8(body),
        });
    }
    if b.len() >= 12 && &b[0..4] == b"RIFF" && &b[8..12] == b"WAVE" {
        return decode_wave(b);
    }
    Some(Sound {
        rate: 11025,
        channels: 1,
        data: unsigned8(b),
    })
}

/// The chunk of this tag, searched from the first chunk: its data offset and size. The chunk data is not padded.
fn find_chunk(b: &[u8], limit: usize, tag: &[u8; 4]) -> Option<(usize, u32)> {
    let mut pos = 12usize;
    while pos < limit {
        let t = b.get(pos..pos + 4)?;
        let size = u32at(b, pos + 4)?;
        if t == tag {
            return Some((pos + 8, size));
        }
        pos = pos.checked_add(8)?.checked_add(size as usize)?;
    }
    None
}

fn decode_wave(b: &[u8]) -> Option<Sound> {
    let limit = (u32at(b, 4)? as usize).saturating_add(8);
    let (f, fsize) = find_chunk(b, limit, b"fmt ")?;
    if fsize < 16 {
        return None;
    }
    let channels = u16at(b, f + 2)? as usize;
    let rate = u32at(b, f + 4)?;
    if rate == 0 {
        return None;
    }
    let bits = u16at(b, f + 14)?;
    let (d, dsize) = find_chunk(b, limit, b"data")?;
    if (dsize as i32) <= 0 {
        return None;
    }
    let body = b.get(d..d.checked_add(dsize as usize)?)?;
    let channels = channels.max(1);
    let data = match bits {
        8 => unsigned8(body),
        16 => body
            .as_chunks::<2>()
            .0
            .iter()
            .map(|c| i16::from_le_bytes(*c))
            .collect(),
        _ => return None,
    };
    Some(Sound {
        rate,
        channels,
        data,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wave(extra: &[u8], data: &[u8], size_field: Option<u32>) -> Vec<u8> {
        let mut v = b"RIFF".to_vec();
        v.extend_from_slice(&[0; 4]);
        v.extend_from_slice(b"WAVE");
        v.extend_from_slice(extra);
        v.extend_from_slice(b"fmt ");
        v.extend_from_slice(&16u32.to_le_bytes());
        v.extend_from_slice(&1u16.to_le_bytes());
        v.extend_from_slice(&1u16.to_le_bytes());
        v.extend_from_slice(&11025u32.to_le_bytes());
        v.extend_from_slice(&11025u32.to_le_bytes());
        v.extend_from_slice(&1u16.to_le_bytes());
        v.extend_from_slice(&8u16.to_le_bytes());
        v.extend_from_slice(b"data");
        v.extend_from_slice(&(data.len() as u32).to_le_bytes());
        v.extend_from_slice(data);
        let total = size_field.unwrap_or(v.len() as u32 - 8);
        v[4..8].copy_from_slice(&total.to_le_bytes());
        v
    }

    #[test]
    fn a_rate_of_zero_is_not_a_sound() {
        let mut v = b"RIFF".to_vec();
        v.extend_from_slice(&[0; 4]);
        v.extend_from_slice(b"WAVEfmt ");
        v.extend_from_slice(&16u32.to_le_bytes());
        v.extend_from_slice(&[1, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 0, 8, 0]);
        v.extend_from_slice(b"data");
        v.extend_from_slice(&2u32.to_le_bytes());
        v.extend_from_slice(&[1, 2]);
        let n = v.len() as u32 - 8;
        v[4..8].copy_from_slice(&n.to_le_bytes());
        assert!(decode_sound(&v).is_none());
        let mut d = vec![0u8; 42];
        d[0..4].copy_from_slice(b"DIGI");
        d[8..12].copy_from_slice(b"HSHD");
        d[32..36].copy_from_slice(b"SDAT");
        assert!(decode_sound(&d).is_none());
    }

    #[test]
    fn eight_bit_wave() {
        let s = decode_sound(&wave(&[], &[0x80, 0xFF, 0x00, 0x90], None)).unwrap();
        assert_eq!((s.rate, s.channels), (11025, 1));
        assert_eq!(s.data, vec![0, 32512, -32768, 4096]);
    }

    #[test]
    fn a_size_field_cuts_the_chunk_search() {
        // The limit is the field at offset 4 plus 8: a data chunk past it is not found.
        assert!(decode_sound(&wave(&[], &[1, 2, 3, 4], Some(20))).is_none());
    }

    #[test]
    fn a_truncated_data_chunk_plays_nothing() {
        let mut w = wave(&[], &[1, 2, 3, 4], None);
        w.truncate(w.len() - 2);
        assert!(decode_sound(&w).is_none());
    }

    #[test]
    fn headerless_files_are_raw() {
        let s = decode_sound(&[0x80, 0x81]).unwrap();
        assert_eq!((s.rate, s.data), (11025, vec![0, 256]));
    }

    #[test]
    fn headered_raw_reads_11000_as_11025() {
        let mut v = vec![0u8; 40];
        v[0..4].copy_from_slice(b"DIGI");
        v[8..12].copy_from_slice(b"HSHD");
        v[32..36].copy_from_slice(b"SDAT");
        v[22..26].copy_from_slice(&11000u32.to_le_bytes());
        v.extend_from_slice(&[0x90]);
        let s = decode_sound(&v).unwrap();
        assert_eq!((s.rate, s.data), (11025, vec![4096]));
    }
}
