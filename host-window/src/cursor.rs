//! The cursor line of a frame: which pixels of the picture shown the cursor's sprite covers (section 4.4, "The cursor").

use std::collections::HashMap;

use btm_raster::raster::{decode_name, name_str, Renderer, Target};

/// A made, unknown or target picture: one frame, named as it is.
fn is_single(picture: &str) -> bool {
    picture.starts_with('@') || picture.starts_with('?') || picture.starts_with("target:")
}

/// The frames' durations of each cursor entry seen, and the two scratch frames the cursor is drawn on (kept between calls).
#[derive(Default)]
pub struct FrameCounts(HashMap<String, Vec<u16>>, [Vec<u8>; 2]);

impl FrameCounts {
    /// The durations of a GAF entry's frames, up to the first that cannot be read.
    fn durations(&mut self, r: &mut Renderer, picture: &str) -> &[u16] {
        if !self.0.contains_key(picture) {
            let d = read_durations(r, picture).unwrap_or_default();
            // An entry with no frame is not kept: it may load later.
            if d.is_empty() {
                return &[];
            }
            self.0.insert(picture.to_string(), d);
        }
        &self.0[picture]
    }
}

fn read_durations(r: &mut Renderer, picture: &str) -> Option<Vec<u16>> {
    let (file, entry) = picture.rsplit_once(':')?;
    let gaf = r.gaf(&name_str(&decode_name(file)))?;
    let frames = &gaf
        .entries
        .get(gaf.find(&name_str(&decode_name(entry)))?)?
        .frames;
    Some(
        frames
            .iter()
            .enumerate()
            .take_while(|(k, _)| r.picture(&format!("{picture}:{k}")).is_some())
            .map(|(_, f)| f.1)
            .collect(),
    )
}

/// The frame of a looping animation at `t_ms`: a duration counts thirtieths of a second, and 0 lasts one.
fn frame_at(durations: &[u16], t_ms: u32) -> usize {
    let total: u64 = durations.iter().map(|&d| d.max(1) as u64).sum();
    let mut left = (t_ms as u64 * 30 / 1000) % total.max(1);
    for (k, &d) in durations.iter().enumerate() {
        let d = d.max(1) as u64;
        if left < d {
            return k;
        }
        left -= d;
    }
    0
}

/// The pixels of `picture` at `t_ms`, as `picture_pixels` gives them: of a GAF entry, the frame its durations put there.
pub fn cursor_pixels(
    r: &mut Renderer,
    counts: &mut FrameCounts,
    picture: &str,
    x: i32,
    y: i32,
    t_ms: u32,
) -> Vec<(i32, i32, u8)> {
    if picture == "-" {
        return Vec::new();
    }
    if is_single(picture) {
        return picture_pixels(r, counts, picture, x, y);
    }
    let durations = counts.durations(r, picture);
    if durations.is_empty() {
        return Vec::new();
    }
    let k = frame_at(durations, t_ms);
    picture_pixels(r, counts, &format!("{picture}:{k}"), x, y)
}

/// The pixels of `picture` at `t_ms` relative to its origin, for a cursor that is placed when it is shown.
pub fn cursor_sprite(
    r: &mut Renderer,
    counts: &mut FrameCounts,
    picture: &str,
    t_ms: u32,
) -> Vec<(i32, i32, u8)> {
    // Drawn in the middle of the frame, where its edges clip nothing.
    let (x, y) = (r.frame.0 / 2, r.frame.1 / 2);
    let mut pixels = cursor_pixels(r, counts, picture, x, y, t_ms);
    for p in &mut pixels {
        p.0 -= x;
        p.1 -= y;
    }
    pixels
}

/// The pixels, as `(x, y, index)`, that `pic` draws as a `sprite` item would with its origin at `(x, y)`, clipped to the
/// renderer's frame.
///
/// The sprite is drawn twice, on a target filled with 0 and on one filled with 255: a pixel the sprite wrote is the same
/// in both.
pub fn picture_pixels(
    r: &mut Renderer,
    counts: &mut FrameCounts,
    pic: &str,
    x: i32,
    y: i32,
) -> Vec<(i32, i32, u8)> {
    const SCRATCH: &str = "\u{1}cursor";
    let (w, h) = r.frame;
    // Only the rectangle the sprite can reach is looked at (its size around the origin, whatever its offsets).
    let (bx0, by0, bx1, by1) = match r.picture(pic) {
        Some(p) => {
            let (rx, ry) = (p.w.abs() + p.xo.abs(), p.h.abs() + p.yo.abs());
            (
                (x - rx).max(0),
                (y - ry).max(0),
                (x + rx).min(w),
                (y + ry).min(h),
            )
        }
        None => (0, 0, w, h),
    };
    if bx0 >= bx1 || by0 >= by1 {
        return Vec::new();
    }
    let (xs, ys) = (x.to_string(), y.to_string());
    let (ws, hs) = (w.to_string(), h.to_string());
    let size = (w * h) as usize;
    for (k, fill) in [0u8, 255u8].into_iter().enumerate() {
        let mut pix = std::mem::take(&mut counts.1[k]);
        pix.clear();
        pix.resize(size, fill);
        r.targets.insert(
            SCRATCH.to_string(),
            Target {
                w,
                h,
                pix,
                ext: None,
            },
        );
        // A panic inside the item loses the cursor, as it loses an item of a frame; the scratch target does not stay behind.
        let drawn = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            r.item(&["sprite", SCRATCH, "0", "0", &ws, &hs, pic, &xs, &ys])
        }));
        counts.1[k] = r.targets.remove(SCRATCH).map(|t| t.pix).unwrap_or_default();
        if drawn.is_err() {
            return Vec::new();
        }
    }
    let mut out = Vec::new();
    let [a, b] = &counts.1;
    if a.len() == size && b.len() == size {
        for yy in by0..by1 {
            for xx in bx0..bx1 {
                let i = (yy * w + xx) as usize;
                if a[i] == b[i] {
                    out.push((xx, yy, a[i]));
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_frame_stays_for_its_duration_in_thirtieths_of_a_second() {
        let at = |d: &[u16], ticks: u32| frame_at(d, (ticks * 1000).div_ceil(30));
        let shown: Vec<usize> = (0..7).map(|t| at(&[2, 1, 3], t)).collect();
        assert_eq!(shown, [0, 0, 1, 2, 2, 2, 0]);
        assert_eq!(at(&[8; 8], 7), 0);
        assert_eq!(at(&[8; 8], 8), 1);
        assert_eq!(at(&[8; 8], 64), 0);
        assert_eq!([at(&[0, 0], 0), at(&[0, 0], 1), at(&[0, 0], 2)], [0, 1, 0]);
        assert_eq!(frame_at(&[10], u32::MAX), 0);
    }
}
