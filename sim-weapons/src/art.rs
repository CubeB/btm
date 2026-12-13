//! Explosion and weapon animations as load data: the frame tables of module-abi 7.1 / 9.3.
//!
//! A frame table (what `services.GetGafFrame`, `InitGafSequence`, `StepGafSequence` and `GetGafSequenceFrame` take):
//!   +0  u16 frame count          +2  u8 loop flag (0: the sequence ends after its last frame)
//!   +40 count entries of 8 bytes: u32 frame address, u32 duration in ticks
//! A frame (`GafFrame`, 24 bytes, layout `gaf_frame`): width, height, x offset, y offset (u16), transparency byte at +8,
//! compressed byte at +9 (always 0 here: the pixels are decoded), pixels address at +16 (width * height indexed bytes).
//! Everything lives in the `load_data` region and is never freed or changed. Local play-hack.
use files::gaf::{Gaf, GafFrame};
use files::vfs::Fs;
use sim::layout::{game, gaf_frame as gf, weapon_def as wd};
use sim::mem::Mem;
use std::collections::HashMap;
use std::sync::Arc;

use crate::WeaponArt;

pub const FT_ENTRIES: u32 = 40;

/// The three explosion shadow animations `weapons.InitExplosions` makes (frames, size of frame 0, step), schedule.md "The load".
pub const SHADOW_ANIMS: [(u32, u32, u32); 3] = [(12, 64, 4), (15, 128, 7), (15, 200, 11)];
/// Draws of the load stream the three animations take (one for each pixel).
pub const SHADOW_DRAWS: u32 = 391_606;

/// Pixels of the three animations: 23,456 + 107,335 + 260,815.
pub fn shadow_pixel_total() -> u32 {
    SHADOW_ANIMS.iter().map(|&(n, s0, st)| (0..n).map(|i| (s0 - st * i) * (s0 - st * i)).sum::<u32>()).sum()
}

/// One pixel of a shadow frame of side `s`; `v` is the load stream draw for it (presentation-battle.md 4.D.6.4).
pub fn shadow_pixel(s: u32, x: u32, y: u32, v: u32) -> u8 {
    let half = (s / 2) as f64;
    let dy = half - y as f64;
    let dy2 = 1.33 * (dy * dy);
    let dx = half - x as f64;
    let n = (v * 10) / 0x8000;
    let d = (dy2 + dx * dx).sqrt() + n as f64;
    let vv = ((32.0 * (d / half)) as i64 & 0xff) as u32;
    let c = 32u32.wrapping_sub(vv) & 0xff;
    if c >= 0x22 {
        255
    } else if c >= 0x20 {
        0x6e
    } else {
        ((c + 0x4f) & 0xff) as u8
    }
}

#[derive(Debug, Clone, Default)]
pub struct ArtReport {
    pub tables: u32,
    pub frames: u32,
    pub bytes: u32,
    /// frame durations seen in the GAF files: (min, max)
    pub duration_range: (u32, u32),
    pub weapons_explosion: u32,
    pub weapons_splash: u32,
    /// every frame table made from a GAF entry: (address, gaf file name without extension, entry name)
    pub names: Vec<(u32, String, String)>,
    pub warnings: Vec<String>,
}

pub struct ArtLoader<'a> {
    fs: &'a Fs,
    /// next free byte of load data
    pub next: u32,
    end: u32,
    gafs: HashMap<String, Option<Gaf>>,
    tables: HashMap<(String, String), Option<u32>>,
    frames: HashMap<*const GafFrame, u32>,
    pub rep: ArtReport,
}

impl<'a> ArtLoader<'a> {
    pub fn new(fs: &'a Fs, start: u32, end: u32) -> ArtLoader<'a> {
        ArtLoader { fs, next: (start + 7) & !7, end, gafs: HashMap::new(), tables: HashMap::new(), frames: HashMap::new(), rep: ArtReport { duration_range: (u32::MAX, 0), ..Default::default() } }
    }

    fn alloc(&mut self, n: u32) -> Option<u32> {
        let a = self.next;
        let top = a as u64 + n as u64;
        if top > self.end as u64 {
            if self.rep.warnings.len() < 8 {
                self.rep.warnings.push(format!("load data full: art needs {n} more bytes at {a:#x}"));
            }
            return None;
        }
        self.next = ((top as u32) + 7) & !7;
        self.rep.bytes += n;
        Some(a)
    }

    /// A frame record with its pixels; None when the load data is full or the frame has no pixel plane.
    fn frame(&mut self, mem: &mut Mem, f: &Arc<GafFrame>) -> Option<u32> {
        if let Some(&a) = self.frames.get(&Arc::as_ptr(f)) {
            return Some(a);
        }
        let px = f.plain_pixels();
        let n = f.width as u32 * f.height as u32;
        let rec = self.alloc(gf::SIZE as u32)?;
        let pix = self.alloc(n.max(1))?;
        mem.fill(rec, gf::SIZE as u32, 0);
        mem.w16(rec + gf::WIDTH as u32, f.width);
        mem.w16(rec + gf::HEIGHT as u32, f.height);
        mem.w16(rec + gf::X_OFFSET as u32, f.x_offset as u16);
        mem.w16(rec + gf::Y_OFFSET as u32, f.y_offset as u16);
        mem.w8(rec + gf::TRANSPARENCY as u32, f.color_key);
        mem.w32(rec + gf::PIXELS_OR_LAYERS as u32, pix);
        let m = (n as usize).min(px.len());
        mem.slice_mut(pix, m as u32).copy_from_slice(&px[..m]);
        self.frames.insert(Arc::as_ptr(f), rec);
        self.rep.frames += 1;
        Some(rec)
    }

    /// The frame table of entry `entry` of `anims/<gaf>.gaf` (cached); None when the file or entry is missing.
    pub fn table(&mut self, mem: &mut Mem, gaf: &str, entry: &str) -> Option<u32> {
        let key = (gaf.to_ascii_lowercase(), entry.to_ascii_lowercase());
        if let Some(&r) = self.tables.get(&key) {
            return r;
        }
        let r = self.make_table(mem, &key.0, entry);
        if let Some(a) = r {
            self.rep.names.push((a, key.0.clone(), entry.to_string()));
        }
        self.tables.insert(key, r);
        r
    }

    fn make_table(&mut self, mem: &mut Mem, gaf: &str, entry: &str) -> Option<u32> {
        if !self.gafs.contains_key(gaf) {
            let path = format!("anims/{gaf}.gaf");
            let g = match self.fs.read_file(&path) {
                Ok(b) => match Gaf::parse(&b) {
                    Ok(g) => Some(g),
                    Err(e) => {
                        self.rep.warnings.push(format!("{path}: {e}"));
                        None
                    }
                },
                Err(_) => {
                    self.rep.warnings.push(format!("{path}: not found"));
                    None
                }
            };
            self.gafs.insert(gaf.to_string(), g);
        }
        let g = self.gafs.get(gaf)?.as_ref()?;
        let e = match g.find(entry) {
            Some(e) => e.clone(),
            None => {
                self.rep.warnings.push(format!("anims/{gaf}.gaf: no entry {entry}"));
                return None;
            }
        };
        let n = e.frames.len() as u32;
        let t = self.alloc(FT_ENTRIES + 8 * n.max(1))?;
        mem.fill(t, FT_ENTRIES + 8 * n.max(1), 0);
        mem.w16(t, n as u16);
        // loop flag stays 0: an explosion must end (a looping animation would never leave the debris table)
        let mut ok = 0;
        for (i, r) in e.frames.iter().enumerate() {
            let Some(fa) = self.frame(mem, &r.frame) else { break };
            // the authored word beside a frame's offset is its duration in ticks when it is small and not 0; else 1
            let dur = if (1..=255).contains(&r.value) { r.value } else { 1 };
            self.rep.duration_range = (self.rep.duration_range.0.min(r.value), self.rep.duration_range.1.max(r.value));
            mem.w32(t + FT_ENTRIES + 8 * i as u32, fa);
            mem.w32(t + FT_ENTRIES + 8 * i as u32 + 4, dur);
            ok += 1;
        }
        mem.w16(t, ok as u16);
        self.rep.tables += 1;
        Some(t)
    }

    /// A frame table made from frames given as (side, pixel rows); durations 1, no loop.
    fn synth_table(&mut self, mem: &mut Mem, sides: &[u32], mut px: impl FnMut(u32, u32, u32) -> u8) -> Option<u32> {
        let n = sides.len() as u32;
        let t = self.alloc(FT_ENTRIES + 8 * n)?;
        mem.fill(t, FT_ENTRIES + 8 * n, 0);
        mem.w16(t, n as u16);
        for (i, &s) in sides.iter().enumerate() {
            let rec = self.alloc(gf::SIZE as u32)?;
            let pix = self.alloc(s * s)?;
            mem.fill(rec, gf::SIZE as u32, 0);
            mem.w16(rec + gf::WIDTH as u32, s as u16);
            mem.w16(rec + gf::HEIGHT as u32, s as u16);
            mem.w16(rec + gf::X_OFFSET as u32, (s / 2) as u16);
            mem.w16(rec + gf::Y_OFFSET as u32, (s / 2) as u16);
            mem.w8(rec + gf::TRANSPARENCY as u32, 255);
            mem.w32(rec + gf::PIXELS_OR_LAYERS as u32, pix);
            for y in 0..s {
                for x in 0..s {
                    let v = px(s, x, y);
                    mem.w8(pix + y * s + x, v);
                }
            }
            mem.w32(t + FT_ENTRIES + 8 * i as u32, rec);
            mem.w32(t + FT_ENTRIES + 8 * i as u32 + 4, 1);
            self.rep.frames += 1;
        }
        self.rep.tables += 1;
        Some(t)
    }

    /// `weapons.InitExplosions`' three explosion animations (`Game.lists[0..3]`): every pixel takes one draw from
    /// `draw` (the load stream), frame by frame and row by row. Returns the number of draws made.
    pub fn build_lists(&mut self, mem: &mut Mem, g: u32, mut draw: impl FnMut() -> u32) -> u32 {
        let mut draws = 0;
        for (k, &(n, s0, st)) in SHADOW_ANIMS.iter().enumerate() {
            let sides: Vec<u32> = (0..n).map(|i| s0 - st * i).collect();
            let t = self.synth_table(mem, &sides, |s, x, y| {
                draws += 1;
                shadow_pixel(s, x, y, draw())
            });
            mem.w32(g + game::LISTS as u32 + 4 * k as u32, t.unwrap_or(0));
            // Game.shade: 20, 50 and 100 around the three lists
            mem.w8(g + game::SHADE as u32, [20u8, 50, 100][k]);
        }
        draws
    }

    /// `Game.src1..src3` and the other fx sequences (the nine animation pointers from 0x147eb into Game, view.md "sprite
    /// catalogue" 0 to 8), then each weapon's `explosionSeq` and `splash`.
    pub fn load_fx_and_weapons(&mut self, mem: &mut Mem, g: u32, weapons: &[WeaponArt], lava: bool) {
        let fx = [
            (game::SRC1, "H2oBoom2"),
            (game::SRC2, "lavasplash"),
            (game::FLAMESTREAM_GAF, "flamestream"),
            (game::SOURCES, "Explosion"),
            (game::EXPLODE2, "Explode2"),
            (game::EXPLODE3, "Explode3"),
            (game::EXPLODE4, "Explode4"),
            (game::EXPLODE5, "Explode5"),
            (game::NUKE1, "Nuke1"),
        ];
        for (off, name) in fx {
            if let Some(t) = self.table(mem, "fx", name) {
                mem.w32(g + off as u32, t);
            }
        }
        for w in weapons {
            let rec = g + game::WEAPONS as u32 + w.index * wd::SIZE as u32;
            let seq = w.explosion.as_ref().and_then(|(f, e)| self.table(mem, f, e)).unwrap_or(0);
            let sp = if lava { w.lava.as_ref() } else { w.water.as_ref() };
            let splash = sp.and_then(|(f, e)| self.table(mem, f, e)).unwrap_or(0);
            mem.w32(rec + wd::EXPLOSION_SEQ as u32, seq);
            mem.w32(rec + wd::SPLASH as u32, splash);
            self.rep.weapons_explosion += (seq != 0) as u32;
            self.rep.weapons_splash += (splash != 0) as u32;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shadow_pixels_total_391606() {
        assert_eq!(shadow_pixel_total(), SHADOW_DRAWS);
        let one: u32 = (0..12).map(|i| (64 - 4 * i) * (64 - 4 * i)).sum();
        assert_eq!(one, 23_456);
    }

    #[test]
    fn shadow_pixel_centre() {
        // at the centre d = n; v = trunc(32 * n / half) so with n = 0: c = 32 -> 0x6e
        assert_eq!(shadow_pixel(64, 32, 32, 0), 0x6e);
    }
}
