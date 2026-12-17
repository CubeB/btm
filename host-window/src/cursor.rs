//! The cursor line of a frame: which pixels of the picture shown the cursor's sprite covers (section 4.4, "The cursor").

use std::collections::HashMap;

use btm_raster::raster::{Renderer, Target};

/// The number of frames of each cursor picture seen, so that an entry is counted once.
/// A made, unknown or target picture: one frame, named as it is.
fn is_single(picture: &str) -> bool {
    picture.starts_with('@') || picture.starts_with('?') || picture.starts_with("target:")
}

/// The frame counts, and the two scratch frames the cursor is drawn on (kept between calls).
#[derive(Default)]
pub struct FrameCounts(HashMap<String, usize>, [Vec<u8>; 2]);

impl FrameCounts {
    /// The frames of a cursor picture: one for a made, unknown or target picture, and for a GAF entry the frames it holds.
    fn count(&mut self, r: &mut Renderer, picture: &str) -> usize {
        if is_single(picture) {
            return 1;
        }
        if let Some(&n) = self.0.get(picture) {
            return n;
        }
        let n = (0..1024)
            .take_while(|k| r.picture(&format!("{picture}:{k}")).is_some())
            .count();
        // A count of 0 is not kept: the entry may load later.
        if n > 0 {
            self.0.insert(picture.to_string(), n);
        }
        n
    }
}

/// The pixels, as `(x, y, index)`, that one frame of `picture` draws as a `sprite` item would with its origin at `(x, y)`,
/// clipped to the renderer's frame. The frame is number `(t div 33) mod n` of the entry's `n` frames, `t` being `t_ms`.
///
/// The sprite is drawn twice, on a target filled with 0 and on one filled with 255: a pixel the sprite wrote is the same
/// in both.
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
    let n = counts.count(r, picture);
    if n == 0 {
        return Vec::new();
    }
    let pic = if is_single(picture) {
        picture.to_string()
    } else {
        format!("{picture}:{}", (t_ms / 33) as usize % n)
    };
    const SCRATCH: &str = "\u{1}cursor";
    let (w, h) = r.frame;
    // Only the rectangle the sprite can reach is looked at (its size around the origin, whatever its offsets).
    let (bx0, by0, bx1, by1) = match r.picture(&pic) {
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
            r.item(&["sprite", SCRATCH, "0", "0", &ws, &hs, &pic, &xs, &ys])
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
