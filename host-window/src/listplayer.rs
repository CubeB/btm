//! A display list played through the host's own slots: each frame line is drawn by the rasteriser and presented.
//!
//! This is the glue between the gate host's rasteriser code and the display slots; the engine's live mode is to use the
//! same path for the frames of the presentation module.

use std::path::Path;
use std::sync::Arc;

use btm_raster::run::{make_renderer, next_frame, Run};

use crate::cursor::{cursor_pixels, FrameCounts};
use crate::display::{CursorAt, Under};
use crate::fx::FxFrame;
use crate::slots::{
    host_frame_lock, host_frame_present, host_frame_present_rect, host_frame_unlock,
    host_palette_create, host_palette_get, HostFrame,
};
use crate::state::{lock, now_ms, shared};

pub struct ListPlayer {
    run: Run,
    text: String,
    counts: FrameCounts,
}

/// The cursor pixels of a frame: `(x, y, colour)`.
pub type Overlay = Vec<(i32, i32, u8)>;

/// What one frame line of the list was.
pub struct Played {
    pub tick: i32,
    /// The frame's indices as the rasteriser made them (before the cursor).
    pub pixels: Vec<u8>,
    pub palette: Vec<u8>,
}

impl ListPlayer {
    /// `None` when the game directory has no palette.
    pub fn new(game_dir: &Path, list: &Path) -> Option<ListPlayer> {
        let r = make_renderer(game_dir.to_str()?)?;
        let text: String = std::fs::read(list)
            .ok()?
            .iter()
            .map(|&c| c as char)
            .collect();
        Some(ListPlayer {
            run: Run {
                r,
                pos: 0,
                done: Default::default(),
                trace: -1,
            },
            text,
            counts: FrameCounts::default(),
        })
    }

    /// Draw the next frame line of the list and present it. `None` at the end of the list.
    pub fn play_next(&mut self) -> Option<Played> {
        let (played, overlay) = self.render_next()?;
        present(&played.pixels, &played.palette, overlay);
        Some(played)
    }

    /// Draw the next frame line of the list and give the frame and its cursor, not yet presented.
    pub fn render_next(&mut self) -> Option<(Played, Overlay)> {
        let lines: Vec<&str> = self.text.lines().collect();
        let (tick, cursor) = next_frame(&mut self.run, &lines)?;
        let pixels = self
            .run
            .r
            .targets
            .get("screen")
            .map(|t| t.pix.clone())
            .unwrap_or_else(|| vec![0; 640 * 480]);
        let palette = self.run.r.tab.pal.to_vec();
        // The cursor line closes the frame: `cursor <picture> <x> <y>`, or `cursor - - -`.
        // Under `HOST_DISPLAY_WINDOWED` the system's pointer is shown and the cursor sprite is not drawn, so it is not made.
        let windowed = lock(&shared().display).kind() == Some(crate::display::Kind::Windowed);
        let overlay = match (cursor.get(1), cursor.get(2), cursor.get(3)) {
            (Some(&p), Some(x), Some(y)) if p != "-" && !windowed => cursor_pixels(
                &mut self.run.r,
                &mut self.counts,
                p,
                btm_raster::raster::pnum(x),
                btm_raster::raster::pnum(y),
                now_ms(),
            ),
            _ => Vec::new(),
        };
        Some((
            Played {
                tick,
                pixels,
                palette,
            },
            overlay,
        ))
    }
}

/// Copy a finished frame into the back frame through the slots and present it with its cursor.
pub fn present(pixels: &[u8], palette: &[u8], cursor: Overlay) {
    present_at(pixels, palette, cursor, CursorAt::Fixed(0, 0));
}

/// `present` with the cursor's pixels relative to `at`.
pub fn present_at(pixels: &[u8], palette: &[u8], cursor: Overlay, at: CursorAt) {
    present_over(pixels, palette, cursor, at, None, None);
}

/// `present_at` with a picture under the frame, or with effects: a frame with such a picture has none.
pub fn present_over(
    pixels: &[u8],
    palette: &[u8],
    cursor: Overlay,
    at: CursorAt,
    under: Option<Under>,
    fx: Option<Arc<FxFrame>>,
) {
    unsafe {
        // The palette is sent when the display's own differs (or there is no display to ask yet): a display closed and set
        // up again starts with a zero palette, whatever was sent before.
        let mut now = [0u8; 1024];
        if host_palette_get(now.as_mut_ptr()) == 0 || now.as_slice() != palette {
            host_palette_create(palette.as_ptr());
        }
        let mut f = HostFrame {
            pixels: std::ptr::null_mut(),
            pitch: 0,
            width: 0,
            height: 0,
        };
        if host_frame_lock(0, &mut f) == 0 {
            let w = f.width as usize;
            for (y, row) in pixels.chunks_exact(w).take(f.height as usize).enumerate() {
                std::ptr::copy_nonoverlapping(
                    row.as_ptr(),
                    f.pixels.offset(y as isize * f.pitch as isize),
                    w,
                );
            }
            host_frame_unlock(0);
        }
    }
    let windowed = {
        let mut d = lock(&shared().display);
        d.set_cursor(cursor, at);
        d.set_under(under);
        d.set_fx(fx);
        d.kind() == Some(crate::display::Kind::Windowed)
    };
    if windowed {
        host_frame_present_rect(0, 0, 640, 480);
    } else {
        host_frame_present(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::slots::{host_display_close, host_display_mode_set, host_palette_set};

    /// The one test that uses the shared display: it runs the slot paths that no other check takes.
    #[test]
    fn the_palette_is_sent_again_after_a_close_and_a_huge_palette_set_reads_only_what_it_takes() {
        let pal: Vec<u8> = (0..1024).map(|i| (i % 251) as u8 + 1).collect();
        let px = vec![3u8; 640 * 480];
        // No display yet: the palette is not taken, and is sent once there is one.
        present(&px, &pal, Vec::new());
        unsafe { host_display_mode_set(640, 480, 0, std::ptr::null()) };
        present(&px, &pal, Vec::new());
        let mut got = [0u8; 1024];
        assert_eq!(unsafe { host_palette_get(got.as_mut_ptr()) }, 1);
        assert_eq!(got.as_slice(), pal.as_slice());
        host_display_close();
        unsafe { host_display_mode_set(640, 480, 0, std::ptr::null()) };
        present(&px, &pal, Vec::new());
        assert_eq!(unsafe { host_palette_get(got.as_mut_ptr()) }, 1);
        assert_eq!(got.as_slice(), pal.as_slice());
        // A count of i32::MAX over a buffer of 8 entries: only entries 250 to 255 are read, the buffer holds more than that.
        let buf = [9u8; 4 * 8];
        assert_eq!(unsafe { host_palette_set(250, i32::MAX, buf.as_ptr()) }, 1);
        assert_eq!(unsafe { host_palette_get(got.as_mut_ptr()) }, 1);
        assert_eq!(&got[250 * 4..], &[9u8; 24][..]);
        host_display_close();
    }
}