//! The path from a finished frame to the screen without a graphics adapter: the frame is converted and scaled on the
//! processor and handed to the window system as plain pixels (`softbuffer`).
//!
//! It is for machines whose adapter cannot run the `wgpu` path of `gpu.rs`, such as a Raspberry Pi Zero 2 W (its adapter stops
//! at OpenGL ES 2.0, and the path needs integer textures). The picture is the one section 4.4 describes where the scale is
//! whole: each pixel's palette entry, as it is, in a block of the factor, with the border around. A scale that is not whole is
//! drawn nearest-neighbour here, where `gpu.rs` blends the edges of the blocks: blending two million pixels a frame is more
//! than such a machine has to spare.

use std::num::NonZeroU32;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use winit::window::Window;

use crate::display::Frame;
use crate::gpu::{Gpu, Screen, Shown};
use crate::keys::Fit;

/// The colour of the border and the letterbox: `gpu.rs`'s, as bytes.
const BORDER: u32 = 0x000d_0d14;

static PREFER: AtomicBool = AtomicBool::new(false);

/// Open the next window on the processor path even where a graphics adapter would do. The environment variable
/// `BTM_PRESENT=software` does the same, and `BTM_PRESENT=gpu` refuses the processor path.
pub fn prefer(on: bool) {
    PREFER.store(on, Ordering::Relaxed);
}

pub struct Soft {
    surface: softbuffer::Surface<Arc<Window>, Arc<Window>>,
    /// The frame's size and its pixels as the window system takes them (0x00RRGGBB).
    size: (u32, u32),
    rgb: Vec<u32>,
    /// The cursor's pixels: the place in `rgb` and the colour.
    cursor: Vec<(usize, u32)>,
    /// The window's inner size.
    window: (u32, u32),
    /// The frame column of every shown column, for the fit it was made for.
    columns: (Fit, Vec<u32>),
    /// What the last present showed, when only the cursor has changed since: the fit and the frame rows the cursor was drawn
    /// on (none for no cursor). `None` after a new frame or size, which the next present shows in full.
    shown: Option<(Fit, Option<(u32, u32)>)>,
}

impl Soft {
    pub fn new(window: Arc<Window>, size: (u32, u32)) -> Result<Soft, String> {
        let context = softbuffer::Context::new(window.clone()).map_err(|e| format!("no pixel surface for the display: {e}"))?;
        let surface = softbuffer::Surface::new(&context, window).map_err(|e| format!("no pixel surface for the window: {e}"))?;
        let frame = (crate::gpu::W, crate::gpu::H);
        Ok(Soft {
            surface,
            size: frame,
            rgb: vec![0; (frame.0 * frame.1) as usize],
            cursor: Vec::new(),
            window: (size.0.max(1), size.1.max(1)),
            columns: (Fit { frame: (0, 0), shown: (0, 0), offset: (0, 0) }, Vec::new()),
            shown: None,
        })
    }

    pub fn size(&self) -> (u32, u32) {
        self.size
    }

    pub fn resize(&mut self, w: u32, h: u32) {
        self.window = (w.max(1), h.max(1));
        self.shown = None;
    }

    /// The conversion step: each pixel's palette entry.
    pub fn set_frame(&mut self, f: &Frame) {
        let mut table = [0u32; 256];
        for (t, e) in table.iter_mut().zip(f.palette.chunks_exact(4)) {
            *t = (e[0] as u32) << 16 | (e[1] as u32) << 8 | e[2] as u32;
        }
        if self.size != f.size {
            // the cursor's places were in the old size
            self.cursor.clear();
        }
        self.size = f.size;
        self.shown = None;
        self.rgb.clear();
        self.rgb.extend(f.pixels.iter().map(|p| table[*p as usize]));
        self.rgb.resize((f.size.0 * f.size.1) as usize, 0);
    }

    pub fn set_cursor(&mut self, pixels: &[(i32, i32, [u8; 3])]) {
        let (w, h) = self.size;
        self.cursor.clear();
        for &(x, y, c) in pixels {
            if x >= 0 && y >= 0 && (x as u32) < w && (y as u32) < h {
                self.cursor.push(((y as u32 * w + x as u32) as usize, (c[0] as u32) << 16 | (c[1] as u32) << 8 | c[2] as u32));
            }
        }
    }

    /// The frame rows the cursor covers, if it is drawn.
    fn cursor_rows(&self, cursor: bool) -> Option<(u32, u32)> {
        let w = self.size.0.max(1) as usize;
        let rows = self.cursor.iter().map(|(i, _)| (i / w) as u32);
        let (lo, hi) = rows.fold((u32::MAX, 0), |(lo, hi), r| (lo.min(r), hi.max(r + 1)));
        (cursor && lo < hi).then_some((lo, hi))
    }

    /// The scaling step and the present. When only the cursor moved since the last present and the window system kept that
    /// picture, only the window rows the cursor left and entered are drawn again and sent: a pointer move then costs a strip
    /// of the window, not all of it.
    pub fn show(&mut self, cursor: bool) -> Shown {
        let (ww, wh) = self.window;
        let (Some(nw), Some(nh)) = (NonZeroU32::new(ww), NonZeroU32::new(wh)) else { return Shown::Skipped };
        if self.surface.resize(nw, nh).is_err() {
            return Shown::Again;
        }
        let fit = Fit::new(self.size, self.window);
        if self.columns.0 != fit {
            let v = (0..fit.shown.0 as u64).map(|x| (x * fit.frame.0 as u64 / fit.shown.0.max(1) as u64) as u32).collect();
            self.columns = (fit, v);
        }
        // the cursor goes over the frame for the time of the copy
        let mut under = Vec::new();
        if cursor {
            for &(i, c) in &self.cursor {
                if let Some(p) = self.rgb.get_mut(i) {
                    under.push((i, std::mem::replace(p, c)));
                }
            }
        }
        let now_rows = self.cursor_rows(cursor);
        let shown = match self.surface.buffer_mut() {
            Ok(mut buf) => {
                let strip = match self.shown {
                    Some((f, was)) if f == fit && buf.age() == 1 => Some(window_rows(fit, wh, union(was, now_rows))),
                    _ => None,
                };
                let done = match strip {
                    Some(None) => Ok(()),
                    Some(Some((y0, y1))) => {
                        scale_rows(&self.rgb, &self.columns.1, fit, (ww, wh), &mut buf, y0 as usize..y1 as usize);
                        let (h, w) = (NonZeroU32::new(y1 - y0), NonZeroU32::new(ww));
                        match (w, h) {
                            (Some(width), Some(height)) => buf.present_with_damage(&[softbuffer::Rect { x: 0, y: y0, width, height }]),
                            _ => Ok(()),
                        }
                    }
                    None => {
                        scale(&self.rgb, &self.columns.1, fit, (ww, wh), &mut buf);
                        buf.present()
                    }
                };
                if done.is_ok() {
                    self.shown = Some((fit, now_rows));
                    Shown::Done
                } else {
                    self.shown = None;
                    Shown::Again
                }
            }
            Err(_) => Shown::Again,
        };
        for &(i, c) in under.iter().rev() {
            self.rgb[i] = c;
        }
        shown
    }
}

/// Two ranges of rows as one that holds both.
fn union(a: Option<(u32, u32)>, b: Option<(u32, u32)>) -> Option<(u32, u32)> {
    match (a, b) {
        (Some(a), Some(b)) => Some((a.0.min(b.0), a.1.max(b.1))),
        (x, None) | (None, x) => x,
    }
}

/// The window rows that show frame rows `rows` at `fit`, with a row to spare at each end, within a window `wh` rows high.
fn window_rows(fit: Fit, wh: u32, rows: Option<(u32, u32)>) -> Option<(u32, u32)> {
    let (a, b) = rows?;
    let (fh, sh, oy) = (fit.frame.1.max(1) as u64, fit.shown.1 as u64, fit.offset.1 as u64);
    let y0 = (oy + a as u64 * sh / fh).saturating_sub(1);
    let y1 = (oy + (b as u64 * sh).div_ceil(fh) + 1).min(wh as u64);
    (y0 < y1).then_some((y0 as u32, y1 as u32))
}

/// The frame into the window's pixels at the size and offset of `fit`, the border elsewhere. A row of the window that shows the
/// same row of the frame as the one above it is a copy of that row, so a whole factor of n looks each pixel up once in n rows.
fn scale(rgb: &[u32], columns: &[u32], fit: Fit, (ww, wh): (u32, u32), out: &mut [u32]) {
    scale_rows(rgb, columns, fit, (ww, wh), out, 0..wh as usize);
}

/// `scale` for the window rows `ys` only; the other rows of `out` are left as they are.
fn scale_rows(rgb: &[u32], columns: &[u32], fit: Fit, (ww, wh): (u32, u32), out: &mut [u32], ys: std::ops::Range<usize>) {
    let (ww, wh) = (ww as usize, wh as usize);
    if out.len() < ww * wh || rgb.len() < (fit.frame.0 * fit.frame.1) as usize {
        return;
    }
    let (ox, oy) = (fit.offset.0 as usize, fit.offset.1 as usize);
    let (sw, sh) = ((fit.shown.0 as usize).min(ww - ox.min(ww)), (fit.shown.1 as usize).min(wh - oy.min(wh)));
    let fw = fit.frame.0 as usize;
    let mut last: Option<usize> = None;
    for y in ys.start..ys.end.min(wh) {
        let row = y * ww;
        if y < oy || y >= oy + sh {
            out[row..row + ww].fill(BORDER);
            continue;
        }
        let q = (y - oy) * fit.frame.1 as usize / fit.shown.1.max(1) as usize;
        if last == Some(q) {
            out.copy_within(row - ww..row, row);
            continue;
        }
        last = Some(q);
        let line = &rgb[q * fw..(q + 1) * fw];
        out[row..row + ox].fill(BORDER);
        if sw == fw {
            out[row + ox..row + ox + sw].copy_from_slice(line);
        } else {
            for (o, c) in out[row + ox..row + ox + sw].iter_mut().zip(columns) {
                *o = line[*c as usize];
            }
        }
        out[row + ox + sw..row + ww].fill(BORDER);
    }
}

/// What shows the frames of a window: the graphics adapter, or the processor.
pub enum Backend {
    Gpu(Gpu, Screen),
    Soft(Soft),
}

impl Backend {
    /// The graphics adapter where one can run the path of `gpu.rs` on hardware; the processor path where none can, where the
    /// only adapter is itself a program drawing on the processor (which does the same work far more slowly), or where it was
    /// asked for (`prefer`, `BTM_PRESENT`).
    pub fn open(window: Arc<Window>, size: (u32, u32)) -> Result<Backend, String> {
        let asked = std::env::var("BTM_PRESENT").unwrap_or_default();
        if asked == "software" || (PREFER.load(Ordering::Relaxed) && asked != "gpu") {
            crate::state::log_line("display: the processor path, as asked");
            return Soft::new(window, size).map(Backend::Soft);
        }
        match Screen::new(window.clone(), size) {
            Ok((gpu, screen)) => {
                if asked != "gpu" && gpu.adapter.get_info().device_type == wgpu::DeviceType::Cpu {
                    if let Ok(s) = Soft::new(window, size) {
                        crate::state::log_line("display: the processor path (the only graphics adapter draws on the processor)");
                        return Ok(Backend::Soft(s));
                    }
                }
                Ok(Backend::Gpu(gpu, screen))
            }
            Err(e) if asked == "gpu" => Err(e.to_string()),
            Err(e) => {
                crate::state::log_line(&format!("display: the processor path ({e})"));
                Soft::new(window, size).map(Backend::Soft).map_err(|s| format!("{e}; {s}"))
            }
        }
    }

    /// The size of the frame it holds.
    pub fn size(&self) -> (u32, u32) {
        match self {
            Backend::Gpu(g, _) => g.size(),
            Backend::Soft(s) => s.size(),
        }
    }

    /// The window has a new inner size.
    pub fn resize(&mut self, w: u32, h: u32) {
        match self {
            Backend::Gpu(g, s) => s.resize(g, w, h),
            Backend::Soft(s) => s.resize(w, h),
        }
    }

    pub fn set_frame(&mut self, f: &Frame) {
        match self {
            Backend::Gpu(g, _) => {
                g.resize(f.size);
                g.upload_indices(&f.pixels);
                g.upload_palette(&f.palette);
                g.convert_frame();
            }
            Backend::Soft(s) => s.set_frame(f),
        }
    }

    pub fn set_cursor(&mut self, pixels: &[(i32, i32, [u8; 3])]) {
        match self {
            Backend::Gpu(g, _) => g.set_cursor(pixels),
            Backend::Soft(s) => s.set_cursor(pixels),
        }
    }

    pub fn show(&mut self, cursor: bool, from_present: bool) -> Shown {
        match self {
            Backend::Gpu(g, s) => s.show(g, cursor, from_present),
            Backend::Soft(s) => s.show(cursor),
        }
    }

    pub fn gpu(&self) -> Option<&Gpu> {
        match self {
            Backend::Gpu(g, _) => Some(g),
            Backend::Soft(_) => None,
        }
    }

    pub fn gpu_mut(&mut self) -> Option<&mut Gpu> {
        match self {
            Backend::Gpu(g, _) => Some(g),
            Backend::Soft(_) => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fit(frame: (u32, u32), shown: (u32, u32), offset: (u32, u32)) -> (Fit, Vec<u32>) {
        let f = Fit { frame, shown, offset };
        (f, (0..shown.0 as u64).map(|x| (x * frame.0 as u64 / shown.0 as u64) as u32).collect())
    }

    #[test]
    fn a_whole_factor_makes_blocks_with_the_border_around() {
        let rgb = [1, 2, 3, 4];
        let (f, cols) = fit((2, 2), (4, 4), (1, 0));
        let mut out = vec![9; 6 * 5];
        scale(&rgb, &cols, f, (6, 5), &mut out);
        let b = BORDER;
        assert_eq!(out, [b, 1, 1, 2, 2, b, b, 1, 1, 2, 2, b, b, 3, 3, 4, 4, b, b, 3, 3, 4, 4, b, b, b, b, b, b, b]);
    }

    #[test]
    fn a_strip_of_rows_is_drawn_as_the_whole_picture_draws_those_rows() {
        let rgb: Vec<u32> = (0..12).collect();
        let (f, cols) = fit((4, 3), (7, 5), (1, 1));
        let mut whole = vec![9; 9 * 7];
        scale(&rgb, &cols, f, (9, 7), &mut whole);
        for (y0, y1) in [(0, 7), (2, 4), (3, 6), (6, 7)] {
            let mut part = vec![9; 9 * 7];
            scale_rows(&rgb, &cols, f, (9, 7), &mut part, y0..y1);
            assert_eq!(part[y0 * 9..y1 * 9], whole[y0 * 9..y1 * 9], "rows {y0}..{y1}");
            assert!(part[..y0 * 9].iter().chain(&part[y1 * 9..]).all(|p| *p == 9));
        }
    }

    #[test]
    fn the_window_rows_of_frame_rows_hold_every_row_that_shows_them() {
        let f = Fit { frame: (640, 480), shown: (1440, 1080), offset: (240, 0) };
        let (y0, y1) = window_rows(f, 1080, Some((100, 120))).unwrap();
        for y in 0..1080u32 {
            let q = y * 480 / 1080;
            if (100..120).contains(&q) {
                assert!(y0 <= y && y < y1, "window row {y} shows frame row {q}");
            }
        }
        assert_eq!(window_rows(f, 1080, None), None);
        assert_eq!(union(Some((5, 9)), Some((2, 3))), Some((2, 9)));
    }

    #[test]
    fn a_factor_of_one_copies_the_frame() {
        let rgb = [1, 2, 3, 4, 5, 6];
        let (f, cols) = fit((3, 2), (3, 2), (0, 0));
        let mut out = vec![9; 6];
        scale(&rgb, &cols, f, (3, 2), &mut out);
        assert_eq!(out, rgb);
    }

    #[test]
    fn a_scale_that_is_not_whole_takes_the_nearest_pixel() {
        let rgb = [1, 2];
        let (f, cols) = fit((2, 1), (3, 1), (0, 0));
        let mut out = vec![9; 3];
        scale(&rgb, &cols, f, (3, 1), &mut out);
        assert_eq!(out, [1, 1, 2]);
    }
}
