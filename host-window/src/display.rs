//! The display slots of section 4.4 as plain state: the frames, the palette, and what was last shown.
//!
//! None of this needs a window: the slots work whether or not one is open, and the window code shows what `shown` holds.

use std::sync::Arc;

use crate::fx::FxFrame;

/// The frame's size after `mode_set`.
pub const W: usize = 640;
pub const H: usize = 480;

pub const FRAME_OK: i32 = 0;
pub const FRAME_FAILED: i32 = 2;
pub const FRAME_BACK: i32 = 0;
pub const FRAME_FRONT: i32 = 1;

pub const DISPLAY_PRIMARY_ONLY: i32 = 1;
pub const DISPLAY_WINDOWED: i32 = 2;
pub const DISPLAY_FAILED: i32 = 0;
pub const DISPLAY_OK: i32 = 1;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    /// The back frame is a bitmap that `present_rect` shows whole.
    Windowed,
    /// A back frame and a frame on the screen.
    Plain,
}

/// Where the origin of the cursor's pixels is put in the frame.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum CursorAt {
    Fixed(i32, i32),
    /// At the pointer, wherever it is when the window is drawn.
    Pointer,
}

/// A picture of its own resolution that shows through the frame (specs/host-window.md, section 4.4, "A picture under the frame").
#[derive(PartialEq, Eq, Debug)]
pub struct Under {
    pub size: (u32, u32),
    pub pixels: Vec<u8>,
    /// Where it lies in the frame: x, y, width and height.
    pub rect: (u32, u32, u32, u32),
    /// A byte for each frame pixel of `rect`: not 0 where the picture shows.
    pub clear: Vec<u8>,
}

impl Under {
    /// Whether its parts fit each other and a frame of the size.
    pub fn fits(&self, (w, h): (u32, u32)) -> bool {
        let (x, y, rw, rh) = self.rect;
        let area = |w: u32, h: u32| w as usize * h as usize;
        rw > 0
            && rh > 0
            && x.checked_add(rw).is_some_and(|r| r <= w)
            && y.checked_add(rh).is_some_and(|b| b <= h)
            && self.clear.len() == area(rw, rh)
            && !self.pixels.is_empty()
            && self.pixels.len() == area(self.size.0, self.size.1)
    }
}

pub struct Display {
    kind: Option<Kind>,
    size: (usize, usize),
    back: Vec<u8>,
    front: Vec<u8>,
    pal: [u8; 1024],
    shown: Vec<u8>,
    shown_pal: [u8; 1024],
    /// The cursor's pixels as `(x, y, index)` from `cursor_at`, drawn over the picture shown only.
    cursor: Vec<(i32, i32, u8)>,
    cursor_at: CursorAt,
    /// The effects of the next frame presented, and of the one shown.
    next_fx: Option<Arc<FxFrame>>,
    shown_fx: Option<Arc<FxFrame>>,
    under: Option<Arc<Under>>,
    /// Changes whenever what the window shows changes: the frame, the palette, the cursor or the mode.
    serial: u64,
    /// The frame on the screen was locked since it was last shown.
    pub front_touched: bool,
    /// The palette changed since it was last shown.
    pub palette_dirty: bool,
}

impl Default for Display {
    fn default() -> Self {
        Display {
            kind: None,
            size: (W, H),
            back: Vec::new(),
            front: Vec::new(),
            pal: [0; 1024],
            shown: vec![0; W * H],
            shown_pal: [0; 1024],
            cursor: Vec::new(),
            cursor_at: CursorAt::Fixed(0, 0),
            next_fx: None,
            shown_fx: None,
            under: None,
            serial: 0,
            front_touched: false,
            palette_dirty: false,
        }
    }
}

/// What the window code needs to show a frame, copied out so that no lock is held while it is drawn.
pub struct Snapshot {
    pub serial: u64,
    /// Under `HOST_DISPLAY_WINDOWED` the system's pointer is shown and no cursor sprite is drawn.
    pub windowed: bool,
    /// The frame and its palette; `None` when nothing changed since the serial the caller has.
    pub frame: Option<Frame>,
    /// The cursor's pixels in the frame, with their colours; `None` when the caller has them.
    pub cursor: Option<Vec<(i32, i32, [u8; 3])>>,
    /// The origin of the cursor's pixels.
    pub cursor_origin: (i32, i32),
}

pub struct Frame {
    pub size: (u32, u32),
    pub pixels: Vec<u8>,
    pub palette: [u8; 1024],
    pub fx: Option<Arc<FxFrame>>,
    pub under: Option<Arc<Under>>,
}

impl Display {
    pub fn kind(&self) -> Option<Kind> {
        self.kind
    }

    /// What is shown with the pointer at `pointer`, less what the caller has: the frame of serial `have` with the cursor's
    /// origin at `have_origin`.
    pub fn snapshot(&self, have: u64, have_origin: (i32, i32), pointer: (i32, i32)) -> Snapshot {
        let windowed = self.kind == Some(Kind::Windowed);
        let frame = (have != self.serial).then(|| Frame {
            size: (self.size.0 as u32, self.size.1 as u32),
            pixels: self.shown.clone(),
            palette: self.shown_pal,
            fx: self.shown_fx.clone(),
            under: self.under.clone(),
        });
        let origin = match self.cursor_at {
            CursorAt::Fixed(x, y) => (x, y),
            CursorAt::Pointer => pointer,
        };
        let cursor = (frame.is_some() || origin != have_origin).then(|| {
            let pixels: &[_] = if windowed { &[] } else { &self.cursor };
            pixels
                .iter()
                .map(|&(x, y, i)| {
                    let e = &self.shown_pal[i as usize * 4..][..3];
                    (origin.0 + x, origin.1 + y, [e[0], e[1], e[2]])
                })
                .collect()
        });
        Snapshot {
            serial: self.serial,
            windowed,
            frame,
            cursor,
            cursor_origin: origin,
        }
    }

    pub fn cursor_follows_pointer(&self) -> bool {
        self.cursor_at == CursorAt::Pointer
    }

    /// The cursor's pixels for the frame last presented.
    pub fn set_cursor(&mut self, pixels: Vec<(i32, i32, u8)>, at: CursorAt) {
        self.cursor = pixels;
        self.cursor_at = at;
        self.serial += 1;
    }

    /// The effects of the next frame presented; the one after it has none again.
    pub fn set_fx(&mut self, fx: Option<Arc<FxFrame>>) {
        self.next_fx = fx;
    }

    /// The picture under the frames from here on, unless it does not fit them.
    pub fn set_under(&mut self, under: Option<Under>) {
        let size = (self.size.0 as u32, self.size.1 as u32);
        self.under = under.filter(|u| u.fits(size)).map(Arc::new);
        self.serial += 1;
    }

    pub fn is_set_up(&self) -> bool {
        self.kind.is_some()
    }

    /// `host_display_mode_set`.
    pub fn mode_set(&mut self, width: i32, height: i32, flags: i32, palette: Option<&[u8]>) -> i32 {
        if width != W as i32 || height != H as i32 || flags & DISPLAY_PRIMARY_ONLY != 0 {
            return DISPLAY_FAILED;
        }
        self.kind = Some(if flags & DISPLAY_WINDOWED != 0 {
            Kind::Windowed
        } else {
            Kind::Plain
        });
        self.resize(W, H);
        self.shown_pal = [0; 1024];
        if let Some(p) = palette {
            self.pal.copy_from_slice(&p[..1024]);
            self.palette_dirty = true;
        }
        DISPLAY_OK
    }

    pub fn size(&self) -> (usize, usize) {
        self.size
    }

    /// The frames take another size and are blank; the palette stays.
    pub fn resize(&mut self, w: usize, h: usize) {
        self.size = (w, h);
        self.serial += 1;
        self.under = None;
        self.cursor.clear();
        (self.next_fx, self.shown_fx) = (None, None);
        self.shown = vec![0; w * h];
        self.back = vec![0; if self.kind.is_some() { w * h } else { 0 }];
        self.front = vec![
            0;
            if self.kind == Some(Kind::Plain) {
                w * h
            } else {
                0
            }
        ];
        self.front_touched = false;
    }

    /// `host_display_close`.
    pub fn close(&mut self) {
        self.kind = None;
        self.back = Vec::new();
        self.front = Vec::new();
        self.pal = [0; 1024];
        self.under = None;
        self.cursor.clear();
        (self.next_fx, self.shown_fx) = (None, None);
        self.shown.fill(0);
        self.shown_pal = [0; 1024];
        self.front_touched = false;
        self.serial += 1;
    }

    /// `host_display_is_open`: a display other than the windowed frame is set up.
    pub fn is_open(&self) -> bool {
        self.kind == Some(Kind::Plain)
    }

    pub fn has_back_buffer(&self) -> bool {
        self.kind.is_some()
    }

    /// `host_frame_lock`: the first pixel of the frame, or the failing result.
    pub fn lock(&mut self, which: i32) -> Result<*mut u8, i32> {
        match (self.kind, which) {
            (Some(_), FRAME_BACK) => Ok(self.back.as_mut_ptr()),
            (Some(Kind::Plain), FRAME_FRONT) => {
                self.front_touched = true;
                Ok(self.front.as_mut_ptr())
            }
            _ => Err(FRAME_FAILED),
        }
    }

    /// `host_frame_unlock`: 1 for a frame that exists, whether or not it is locked.
    pub fn unlock(&mut self, which: i32) -> i32 {
        match (self.kind, which) {
            (Some(_), FRAME_BACK) => 1,
            (Some(Kind::Plain), FRAME_FRONT) => {
                self.front_touched = true;
                1
            }
            _ => 0,
        }
    }

    /// `host_frame_present`: the frame to show, or the failing result.
    pub fn present(&mut self, flip: bool) -> Result<(), i32> {
        match self.kind {
            None => Err(FRAME_FAILED),
            Some(Kind::Windowed) => {
                self.remember(true);
                Ok(())
            }
            Some(Kind::Plain) => {
                if flip {
                    std::mem::swap(&mut self.back, &mut self.front);
                } else {
                    self.front.copy_from_slice(&self.back);
                }
                self.remember(false);
                Ok(())
            }
        }
    }

    /// `host_frame_present_rect`: the whole windowed bitmap, whatever the rectangle.
    pub fn present_rect(&mut self) -> Result<(), i32> {
        if self.kind != Some(Kind::Windowed) {
            return Err(FRAME_FAILED);
        }
        self.remember(true);
        Ok(())
    }

    fn remember(&mut self, from_back: bool) {
        let src = if from_back { &self.back } else { &self.front };
        self.shown.copy_from_slice(src);
        self.shown_pal = self.pal;
        self.shown_fx = self.next_fx.take();
        self.palette_dirty = false;
        self.front_touched = false;
        self.serial += 1;
    }

    /// The frame on the screen that was written to by the caller is taken as shown now.
    pub fn refresh_front(&mut self) -> bool {
        if self.kind == Some(Kind::Plain) && self.front_touched {
            self.remember(false);
            return true;
        }
        false
    }

    /// The palette changed: what is shown uses it from the next redraw.
    pub fn refresh_palette(&mut self) -> bool {
        if self.palette_dirty {
            self.shown_pal = self.pal;
            self.palette_dirty = false;
            self.serial += 1;
            return true;
        }
        false
    }

    /// The frame pixels and palette last presented, for `host_frame_read`.
    pub fn read(&self) -> Option<(&[u8], &[u8])> {
        self.kind.map(|_| (&self.shown[..], &self.shown_pal[..]))
    }

    /// `host_frame_fill`.
    pub fn fill(&mut self, which: i32, colour: u32) -> i32 {
        match (self.kind, which) {
            (Some(_), FRAME_BACK) => {
                self.back.fill(colour as u8);
                1
            }
            (Some(Kind::Plain), FRAME_FRONT) => {
                self.front.fill(colour as u8);
                self.front_touched = true;
                1
            }
            _ => 0,
        }
    }

    /// `host_palette_create`.
    pub fn palette_create(&mut self, entries: &[u8]) -> i32 {
        if !self.is_set_up() {
            return 0;
        }
        self.pal.copy_from_slice(&entries[..1024]);
        self.palette_dirty = true;
        1
    }

    /// `host_palette_set`: only the entries below 256 are taken.
    pub fn palette_set(&mut self, start: i32, count: i32, entries: &[u8]) -> i32 {
        if !self.is_set_up() {
            return 0;
        }
        // Only the indices that land on entries 0 to 255 are visited, whatever `count` is.
        let first = (-(start as i64)).max(0);
        let end = (count as i64).min(256 - start as i64);
        for i in first..end.max(first) {
            let at = start as i64 + i;
            let (d, s) = (at as usize * 4, i as usize * 4);
            self.pal[d..d + 4].copy_from_slice(&entries[s..s + 4]);
        }
        self.palette_dirty = true;
        1
    }

    pub fn palette_get(&self) -> Option<&[u8; 1024]> {
        self.is_set_up().then_some(&self.pal)
    }

    pub fn palette_apply(&mut self) -> i32 {
        if !self.is_set_up() {
            return 0;
        }
        self.palette_dirty = true;
        1
    }

    /// The nearest entry of the display palette to the colour `0xrrggbb`.
    pub fn nearest(&self, rgb: u32) -> u8 {
        let (r, g, b) = (
            ((rgb >> 16) & 255) as i32,
            ((rgb >> 8) & 255) as i32,
            (rgb & 255) as i32,
        );
        let mut best = (i32::MAX, 0u8);
        for i in 0..256 {
            let e = &self.pal[i * 4..i * 4 + 3];
            let d = (e[0] as i32 - r).pow(2) + (e[1] as i32 - g).pow(2) + (e[2] as i32 - b).pow(2);
            if d < best.0 {
                best = (d, i as u8);
            }
        }
        best.1
    }

    /// `host_frame_text`: the string in the host's own 8 by 8 font, in the nearest palette entry to `rgb`.
    pub fn text(&mut self, which: i32, x: i32, y: i32, text: &[u8], rgb: u32) -> i32 {
        let c = self.nearest(rgb);
        let (w, h) = self.size;
        let frame = match (self.kind, which) {
            (Some(_), FRAME_BACK) => &mut self.back,
            (Some(Kind::Plain), FRAME_FRONT) => {
                self.front_touched = true;
                &mut self.front
            }
            _ => return 0,
        };
        for (n, &ch) in text.iter().enumerate() {
            let glyph = crate::font::glyph(ch);
            for (row, bits) in glyph.iter().enumerate() {
                for col in 0..8 {
                    if bits >> col & 1 == 1 {
                        let (px, py) = (x + n as i32 * 8 + col, y + row as i32);
                        if px >= 0 && py >= 0 && (px as usize) < w && (py as usize) < h {
                            frame[py as usize * w + px as usize] = c;
                        }
                    }
                }
            }
        }
        1
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_display_shows_zeros_and_a_huge_palette_count_is_cheap() {
        let mut d = Display::default();
        d.mode_set(640, 480, 0, None);
        d.back.fill(7);
        d.present(false).unwrap();
        assert!(d.shown.iter().all(|&p| p == 7));
        d.close();
        d.mode_set(640, 480, 0, None);
        assert!(d.shown.iter().all(|&p| p == 0));
        // Entries 250 to 255 are taken from a start of 250, and a negative start skips the entries below 0.
        let entries = vec![9u8; 4 * 8];
        assert_eq!(d.palette_set(250, i32::MAX, &entries), 1);
        assert_eq!(d.pal[250 * 4], 9);
        assert_eq!(d.pal[255 * 4 + 3], 9);
        assert_eq!(d.palette_set(-4, 6, &[5u8; 24]), 1);
        assert_eq!((d.pal[0], d.pal[4], d.pal[8]), (5, 5, 0));
    }

    #[test]
    fn a_resized_frame_is_blank_and_a_mode_set_takes_the_size_back() {
        let mut d = Display::default();
        d.mode_set(640, 480, 0, None);
        d.fill(FRAME_BACK, 7);
        d.present(false).unwrap();
        d.resize(1024, 768);
        assert_eq!(
            d.snapshot(0, (0, 0), (0, 0)).frame.unwrap().size,
            (1024, 768)
        );
        assert!(d.read().unwrap().0.iter().all(|&p| p == 0));
        d.fill(FRAME_BACK, 9);
        d.present(true).unwrap();
        assert_eq!(d.read().unwrap().0, vec![9; 1024 * 768]);
        d.mode_set(640, 480, 0, None);
        assert_eq!(
            (d.size(), d.read().unwrap().0.len()),
            ((640, 480), 640 * 480)
        );
    }

    #[test]
    fn a_cursor_at_the_pointer_moves_without_a_new_frame() {
        let mut d = Display::default();
        d.mode_set(640, 480, 0, None);
        d.palette_set(5, 1, &[10, 20, 30, 0]);
        d.set_cursor(vec![(-1, 2, 5)], CursorAt::Pointer);
        d.present(true).unwrap();
        let first = d.snapshot(0, (0, 0), (100, 50));
        assert!(first.frame.is_some());
        assert_eq!(first.cursor.unwrap(), [(99, 52, [10, 20, 30])]);
        let still = d.snapshot(first.serial, first.cursor_origin, (100, 50));
        assert!(still.frame.is_none() && still.cursor.is_none());
        let moved = d.snapshot(first.serial, first.cursor_origin, (101, 50));
        assert!(moved.frame.is_none());
        assert_eq!(moved.cursor.unwrap(), [(100, 52, [10, 20, 30])]);

        d.set_cursor(vec![(0, 0, 5)], CursorAt::Fixed(320, 240));
        let fixed = d.snapshot(0, (0, 0), (7, 7));
        assert_eq!(fixed.cursor.unwrap(), [(320, 240, [10, 20, 30])]);
        assert!(d
            .snapshot(fixed.serial, fixed.cursor_origin, (8, 8))
            .cursor
            .is_none());
    }

    #[test]
    fn effects_are_one_frames() {
        let mut d = Display::default();
        d.mode_set(640, 480, 0, None);
        d.set_fx(Some(Arc::default()));
        d.present(true).unwrap();
        assert!(d.snapshot(0, (0, 0), (0, 0)).frame.unwrap().fx.is_some());
        // a palette of the same frame keeps them; the next frame has its own
        d.palette_apply();
        assert!(d.refresh_palette());
        assert!(d.snapshot(0, (0, 0), (0, 0)).frame.unwrap().fx.is_some());
        d.present(true).unwrap();
        assert!(d.snapshot(0, (0, 0), (0, 0)).frame.unwrap().fx.is_none());
        d.set_fx(Some(Arc::default()));
        d.present(true).unwrap();
        d.resize(1024, 768);
        assert!(d.snapshot(0, (0, 0), (0, 0)).frame.unwrap().fx.is_none());
    }

    #[test]
    fn modes() {
        let mut d = Display::default();
        assert_eq!(d.mode_set(800, 600, 0, None), DISPLAY_FAILED);
        assert_eq!(
            d.mode_set(640, 480, DISPLAY_PRIMARY_ONLY, None),
            DISPLAY_FAILED
        );
        assert!(!d.has_back_buffer());
        assert_eq!(d.mode_set(640, 480, DISPLAY_WINDOWED, None), DISPLAY_OK);
        assert!(!d.is_open() && d.has_back_buffer());
        assert_eq!(d.lock(FRAME_FRONT), Err(FRAME_FAILED));
        assert_eq!(d.unlock(FRAME_FRONT), 0);
        assert_eq!(d.fill(FRAME_FRONT, 1), 0);
        assert_eq!(d.mode_set(640, 480, 0, None), DISPLAY_OK);
        assert!(d.is_open());
        assert!(d.lock(FRAME_FRONT).is_ok());
        assert_eq!(d.present_rect(), Err(FRAME_FAILED));
        d.close();
        assert!(!d.is_open() && !d.has_back_buffer());
        assert_eq!(d.present(true), Err(FRAME_FAILED));
        assert_eq!(d.lock(FRAME_BACK), Err(FRAME_FAILED));
        assert_eq!(d.palette_create(&[0; 1024]), 0);
    }

    #[test]
    fn flip_swaps_and_copy_keeps() {
        let mut d = Display::default();
        d.mode_set(640, 480, 0, None);
        d.set_cursor(vec![(1, 1, 5)], CursorAt::Fixed(0, 0));
        d.mode_set(640, 480, 0, None);
        assert!(d.snapshot(0, (0, 0), (0, 0)).cursor.unwrap().is_empty());

        let mut d = Display::default();
        d.mode_set(640, 480, 0, None);
        d.fill(FRAME_BACK, 7);
        d.present(false).unwrap();
        assert_eq!(d.read().unwrap().0[0], 7);
        d.fill(FRAME_BACK, 9);
        d.present(true).unwrap();
        assert_eq!(d.read().unwrap().0[100], 9);
        // After a flip the new back frame holds what the screen had; the screen holds what was drawn.
        assert_eq!(d.fill(FRAME_FRONT, 3), 1);
        assert!(d.refresh_front());
        assert_eq!(d.read().unwrap().0[5], 3);
    }

    #[test]
    fn palettes_take_entries_below_256() {
        let mut d = Display::default();
        d.mode_set(640, 480, DISPLAY_WINDOWED, None);
        assert_eq!(d.palette_get().unwrap()[..4], [0, 0, 0, 0]);
        let e: Vec<u8> = (0..16).collect();
        assert_eq!(d.palette_set(254, 4, &e), 1);
        let p = d.palette_get().unwrap();
        assert_eq!(&p[254 * 4..], &e[..8]);
        assert_eq!(d.nearest(0), 0);
    }
}
