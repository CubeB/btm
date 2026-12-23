//! Draws a frame's operations with the gate host's rasteriser.
use crate::holo::Holo;
use crate::tags::{picture, Tagger, Tags};
use btm_raster::formats::Picture;
use btm_raster::raster::{Renderer, Target};
use btm_raster::run::make_renderer;
use btm_raster::surface::Surface;
use engine_core::play::present::display::LiveOp;
use engine_core::play::session::live::Packet;
use host_window::fx::FxFrame;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::rc::Rc;

pub struct Drawer {
    pub r: Renderer,
    pub palette: Vec<u8>,
    /// The match's map file: a campaign's `terrain` items carry the settings' map name instead.
    map: String,
    tagger: Tagger,
    surface: Surface,
    /// For `--hd-units`, the window that shows the frames; none draws the models with the frame's own pixels.
    pub window: Option<Window>,
    /// The frame last drawn was a match's.
    pub battle: bool,
}

/// The largest side of a picture that every graphics adapter takes.
const MOST_SIDE: u32 = 8192;

#[derive(Clone, Copy)]
pub struct Window {
    pub size: (u32, u32),
    /// `--whole-steps`
    pub whole_steps: bool,
}

impl Window {
    /// How many pixels of the window a frame's pixel has in each direction, as far as the rasteriser goes along.
    pub fn detail(&self, frame: (u32, u32)) -> u32 {
        let (w, h) = (frame.0.max(1), frame.1.max(1));
        let k = (self.size.0 / w).min(self.size.1 / h).max(1);
        let most = k.min(4).min(MOST_SIDE / w.max(h));
        // shown at whole steps alone, the finer frame must fit as often as the frame did
        (1..=most).rev().find(|d| !self.whole_steps || k.is_multiple_of(*d)).unwrap_or(1)
    }
}

impl Drawer {
    pub fn new(game: &str) -> Option<Drawer> {
        let mut r = make_renderer(game)?;
        r.read_ahead();
        let palette = r.tab.pal.to_vec();
        Some(Drawer { r, palette, map: String::new(), tagger: Tagger::default(), surface: Surface::default(), window: None, battle: false })
    }

    /// The size of the pixels last drawn: the frame's, times `detail`.
    pub fn size(&self) -> (u32, u32) {
        let k = self.detail();
        (self.r.frame.0 as u32 * k, self.r.frame.1 as u32 * k)
    }

    pub fn detail(&self) -> u32 {
        self.r.detail()
    }

    /// The detail for a packet's frame: a match's alone, as the menus keep to their pixels.
    fn detail_of(&mut self, p: &Packet) -> u32 {
        self.battle = p.ops.iter().any(|o| matches!(o, LiveOp::Line(l) if l.starts_with("terrain screen ")));
        let size = p.ops.iter().rev().find_map(|o| if let LiveOp::Screen(w, h) = o { Some((*w, *h)) } else { None }).unwrap_or(self.r.frame);
        match self.window {
            Some(w) if self.battle => w.detail((size.0.max(1) as u32, size.1.max(1) as u32)),
            _ => 1,
        }
    }

    fn keep(&mut self, keys: Vec<String>, p: Picture) {
        let p = Rc::new(p);
        for k in keys {
            self.r.pics.insert(k, p.clone());
        }
    }

    /// The frame's pixels, and what the effects pass is to draw over them when the packet asks for effects.
    pub fn draw(&mut self, p: &mut Packet) -> (Vec<u8>, Option<FxFrame>) {
        let k = self.detail_of(p);
        self.r.set_detail(k);
        let mut tagger = std::mem::take(&mut self.tagger);
        let mut tags = p.fx.as_deref().map(|fx| Tags::new(&mut tagger, fx));
        if let Some(m) = &p.map {
            self.map = m.replace('%', "%25").replace(' ', "%20");
        }
        self.r.clock += p.steps as u64;
        self.r.tick = p.tick as i32;
        self.r.scroll = (0, 0);
        self.r.cur_map = None;
        let mut ops = std::mem::take(&mut p.ops);
        // the models' shapes, for the effects that light and shade them; the shadows from them take the place of the game's
        let shaped = p.fx.is_some();
        self.r.surface = shaped.then(|| std::mem::take(&mut self.surface));
        self.r.flat_shadows = !p.fx.as_deref().is_some_and(|fx| fx.shadows.is_some());
        self.r.begin_surface();
        self.r.prepare(ops.iter().filter_map(|o| if let LiveOp::Line(l) = o { Some(l.as_str()) } else { None }));
        let mut holo = Holo::new(p.fx.as_deref());
        for i in 0..ops.len() {
            // the tags and the holograms read the screen before and after some operations: only the others are gathered
            let read = !matches!(ops[i], LiveOp::Line(_))
                || tags.as_ref().is_some_and(|t| t.wants(i))
                || p.fx.as_deref().is_some_and(|fx| i == fx.terrain_end || i == fx.world_end || crate::holo::shows(fx, &ops, i));
            if read {
                self.r.paint();
            }
            if let Some(t) = &mut tags {
                t.reach(i, &self.r);
            }
            holo.reach(i, &self.r);
            if let Some(t) = &mut tags {
                t.shapes(i, &mut self.r);
            }
            if !read {
                self.r.gather();
            }
            if let LiveOp::Line(l) = &ops[i] {
                crate::poses::at(&mut self.r, p.fx.as_deref(), &ops, i);
                let built = holo.before(i, &ops, &mut self.r);
                if holo.carries() {
                    let (pose, marks) = (self.r.pose, std::mem::take(&mut self.r.cargo_marks));
                    self.line(l, p.tick as i32, &[]);
                    holo.alone(&mut self.r);
                    (self.r.pose, self.r.cargo_marks) = (pose, marks);
                }
                match &mut tags {
                    Some(t) if t.wants(i) => self.tagged(t, i, l, p.tick as i32, &ops[i + 1..]),
                    _ => self.line(l, p.tick as i32, &ops[i + 1..]),
                }
                if built {
                    holo.after(&self.r);
                }
                continue;
            }
            // the operation is taken out: a line looks only at the operations after it
            match std::mem::replace(&mut ops[i], LiveOp::Screen(0, 0)) {
                LiveOp::Line(_) => {}
                LiveOp::Palette(b) => self.palette = b,
                LiveOp::Screen(w, h) => self.r.resize_screen(w, h),
                LiveOp::Picture { keys, w, h, xo, yo, transparent, pix } => {
                    self.keep(keys, Picture { w, h, xo, yo, transparent: transparent as u8, pix, ..Default::default() })
                }
                LiveOp::FromTarget { keys, target, rect } => {
                    let [x0, y0, x1, y1] = rect;
                    let t = self.r.target_mut(&target);
                    let mut pix = Vec::new();
                    for y in y0..=y1 {
                        for x in x0..=x1 {
                            pix.push(t.get(x, y));
                        }
                    }
                    self.keep(keys, Picture { w: x1 - x0 + 1, h: y1 - y0 + 1, pix, ..Default::default() })
                }
            }
        }
        self.r.paint();
        if let Some(t) = &mut tags {
            t.reach(ops.len(), &self.r);
        }
        holo.reach(ops.len(), &self.r);
        let (pix, mut fx) = match tags {
            Some(mut t) => {
                t.shapes(ops.len(), &mut self.r);
                t.finish(&mut self.r)
            }
            None => (picture(&self.r), None),
        };
        if let Some(fx) = &mut fx {
            holo.put(fx);
        }
        self.tagger = tagger;
        if let Some(s) = self.r.surface.take() {
            self.surface = s;
        }
        self.r.flat_shadows = true;
        (pix, fx)
    }

    /// `line`, with what it drew tagged for the effects pass.
    pub fn tagged(&mut self, t: &mut Tags, i: usize, l: &str, tick: i32, rest: &[LiveOp]) {
        let tk: Vec<&str> = l.split(' ').collect();
        t.before(i, &tk, &self.r);
        let light = t.light(i, &tk, &mut self.r);
        self.line(l, tick, rest);
        if let Some(a) = light {
            t.lit(a, &tk, &self.r);
        }
        t.over(&tk, &mut self.r);
    }

    /// A backing picture that the module makes a target for and sends no pixels of (`bitmaps\Skirmsetup4x.PCX`,
    /// `bitmaps\DSELECTMAP2.PCX`: specs/presentation-frontend.md, C-Q1): the host fills the target from the game's file,
    /// with the file's colour numbers as they are (its palette is not used).
    fn backing(&mut self, target: &str) {
        let low = target.to_ascii_lowercase();
        if !low.starts_with("bitmaps\\") || !low.ends_with(".pcx") || self.r.targets.contains_key(target) {
            return;
        }
        let file = target.replace("%20", " ").replace("%25", "%").replace('\\', "/");
        let t = match self.r.vfs.read(&file).and_then(|d| files::pcx::Pcx::parse(&d).ok()) {
            Some(p) if p.pixels.len() == p.width as usize * p.height as usize => {
                Target { w: p.width as i32, h: p.height as i32, pix: p.pixels, ext: None }
            }
            // Asked for once: a picture that cannot be read stays blank.
            _ => Target::new(640, 480),
        };
        self.r.targets.insert(target.to_string(), t);
    }

    fn line(&mut self, l: &str, tick: i32, rest: &[LiveOp]) {
        if l.starts_with("blit ") {
            if let Some(source) = l.split(' ').nth(6) {
                self.backing(source);
            }
        }
        let mut tk: Vec<&str> = l.split(' ').collect();
        if tk[0] == "terrain" && tk.len() > 6 && !self.map.is_empty() {
            tk[6] = &self.map;
        }
        let r = &mut self.r;
        let drawn = match tk[0] {
            "cargo" => return,
            "model" => {
                let cargos: Vec<Vec<&str>> = rest
                    .iter()
                    .filter_map(|o| if let LiveOp::Line(l) = o { Some(l) } else { None })
                    .take_while(|l| !l.starts_with("model "))
                    .filter(|l| l.starts_with("cargo "))
                    .map(|l| l.split(' ').collect())
                    .collect();
                catch_unwind(AssertUnwindSafe(|| r.item_with_cargo(&tk, tick, &cargos)))
            }
            _ => catch_unwind(AssertUnwindSafe(|| r.item(&tk))),
        };
        let target = tk.get(1).copied().unwrap_or("screen");
        if drawn.is_err() && !self.r.targets.contains_key(target) {
            self.r.targets.insert(target.to_string(), Target::new(self.r.frame.0, self.r.frame.1));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Window;

    #[test]
    fn the_detail_is_the_windows_whole_scale() {
        let of = |w, h, whole_steps, frame| Window { size: (w, h), whole_steps }.detail(frame);
        assert_eq!(of(1920, 1080, false, (960, 540)), 2);
        assert_eq!(of(1920, 1080, false, (1920, 1080)), 1);
        assert_eq!(of(1920, 1079, false, (960, 540)), 1);
        assert_eq!(of(800, 600, false, (960, 540)), 1);
        assert_eq!(of(3840, 2160, false, (960, 540)), 4);
        assert_eq!(of(3840, 2880, false, (640, 480)), 4);
        // six steps of the frame are two of the one three times as fine
        assert_eq!(of(3840, 2880, true, (640, 480)), 3);
        assert_eq!(of(3200, 2400, true, (640, 480)), 1);
        assert_eq!(of(15360, 8640, false, (3840, 2160)), 2);
        assert_eq!(of(0, 0, false, (0, 0)), 1);
    }
}
