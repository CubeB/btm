//! The sound output: a small software mixer. Nothing judges the mixed output (specs/host-display.md, section 1).

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

pub const RATE: i32 = 22050;

pub struct Voice {
    pub data: Arc<Vec<i16>>,
    pub pos: f64,
    pub step: f64,
    pub gain: f32,
    pub looping: bool,
    pub stream: bool,
}

#[derive(Default)]
pub struct Mixer {
    pub voices: Vec<Voice>,
}

impl Mixer {
    pub fn mix(&mut self, out: &mut [i16]) {
        for s in out.iter_mut() {
            *s = 0;
        }
        for v in self.voices.iter_mut() {
            let n = v.data.len() as f64;
            if n < 1.0 {
                v.pos = -1.0;
                continue;
            }
            for s in out.iter_mut() {
                if v.pos >= n {
                    if v.looping {
                        v.pos -= n;
                    } else {
                        v.pos = -1.0;
                        break;
                    }
                }
                let x = v.data[v.pos as usize] as f32 * v.gain;
                *s = (*s as f32 + x).clamp(-32768.0, 32767.0) as i16;
                v.pos += v.step;
            }
        }
        self.voices.retain(|v| v.pos >= 0.0);
    }
}

pub type Shared = Arc<Mutex<Mixer>>;

/// A decoded sound: mono samples and their rate.
pub struct Sound {
    pub data: Arc<Vec<i16>>,
    pub rate: u32,
}

/// RIFF WAVE with PCM of 8 or 16 bits; anything else is taken as raw unsigned 8-bit samples at 11025 Hz.
pub fn decode(b: &[u8]) -> Sound {
    let raw = |d: &[u8]| Sound { data: Arc::new(d.iter().map(|&v| ((v as i16) - 128) << 8).collect()), rate: 11025 };
    if b.len() < 12 || &b[0..4] != b"RIFF" || &b[8..12] != b"WAVE" {
        return raw(b);
    }
    let (mut ch, mut rate, mut bits) = (1usize, 11025u32, 8usize);
    let mut at = 12;
    while at + 8 <= b.len() {
        let id = &b[at..at + 4];
        let len = u32::from_le_bytes([b[at + 4], b[at + 5], b[at + 6], b[at + 7]]) as usize;
        let body = &b[at + 8..(at + 8 + len).min(b.len())];
        if id == b"fmt " && body.len() >= 16 {
            ch = u16::from_le_bytes([body[2], body[3]]).max(1) as usize;
            rate = u32::from_le_bytes([body[4], body[5], body[6], body[7]]).max(1);
            bits = u16::from_le_bytes([body[14], body[15]]) as usize;
        } else if id == b"data" {
            let mut out = Vec::new();
            if bits == 16 {
                for f in body.chunks_exact(2 * ch) {
                    let mut s = 0i32;
                    for c in 0..ch {
                        s += i16::from_le_bytes([f[2 * c], f[2 * c + 1]]) as i32;
                    }
                    out.push((s / ch as i32) as i16);
                }
            } else {
                for f in body.chunks_exact(ch) {
                    let s: i32 = f.iter().map(|&v| v as i32 - 128).sum();
                    out.push(((s / ch as i32) << 8) as i16);
                }
            }
            return Sound { data: Arc::new(out), rate };
        }
        at += 8 + len + (len & 1);
    }
    raw(&[])
}

/// The sound table of `gamedata/allsound.tdf`: logical name (upper case) -> file name.
pub fn sound_table(text: &[u8]) -> HashMap<String, String> {
    let s: String = text.iter().map(|&c| c as char).collect();
    let mut out = HashMap::new();
    let mut section = String::new();
    for line in s.lines() {
        let line = line.split("//").next().unwrap_or("");
        let mut rest = line;
        while let Some(i) = rest.find('[') {
            if let Some(j) = rest[i..].find(']') {
                section = rest[i + 1..i + j].trim().to_ascii_uppercase();
                rest = &rest[i + j + 1..];
            } else {
                break;
            }
        }
        for stmt in rest.split(';') {
            if let Some((k, v)) = stmt.split_once('=') {
                let k = k.trim().trim_start_matches('{').trim();
                if k.eq_ignore_ascii_case("sound") && !section.is_empty() {
                    out.entry(section.clone()).or_insert_with(|| v.trim().to_string());
                }
            }
        }
    }
    out
}

/// Hundredths of a decibel to a linear gain.
pub fn gain(vol: i32) -> f32 {
    10f32.powf(vol.clamp(-10000, 0) as f32 / 2000.0)
}
