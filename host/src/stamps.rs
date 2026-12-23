//! At a finer detail (`fine`), most of a battle's frame is pictures put on the screen's planes: models, their shadows and sprites.
//! Between `Renderer::gather` and `Renderer::paint` they are written down and then put on, in their order, each plane by one thread.
//! Whatever else draws on the screen or reads it paints first what is gathered, so the frame is the same as without.

use crate::formats::Picture;
use crate::items::{SK, sprite_on};
use crate::model::Pic;
use crate::raster::{Clip, Renderer, Target};
use crate::surface::Surface;
use crate::tables::Tables;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::rc::Rc;
use std::sync::{Arc, Mutex};

pub(crate) enum Stamp {
    Sprite { clip: Clip, p: Rc<Picture>, at: (i32, i32), sk: SK },
    /// The cells that are not below `from` darken the screen.
    Shade { clip: Clip, pic: Arc<Pic>, at: (i32, i32), from: i32 },
    /// The picture, mixed with the screen when `mix`; `up` is the height of its origin for the surface.
    Put { clip: Clip, pic: Arc<Pic>, at: (i32, i32), mix: bool, up: i32, mark: u8 },
    /// Pixels of the full detail, all on it.
    Cells { of: Vec<Cell>, mark: u8 },
}

pub(crate) struct Cell {
    pub at: (i32, i32),
    pub c: u8,
    /// Its entry of the surface.
    pub normal: [i8; 4],
    pub height: i32,
}

/// A stamp as the threads see it.
enum Seen<'a> {
    Sprite(&'a Clip, &'a Picture, (i32, i32), SK),
    Shade(&'a Clip, &'a Pic, (i32, i32), i32),
    Put(&'a Clip, &'a Pic, (i32, i32), bool),
    Cells(&'a [Cell]),
}

/// What a stamp puts on the surface.
enum Shape<'a> {
    Of(&'a Clip, &'a Pic, (i32, i32), i32),
    Cells(&'a [Cell]),
}

/// Fewer than this are put on by the calling thread alone.
const FEW: usize = 24;

enum Work<'a> {
    /// A plane and the place of its pixels in a frame's pixel.
    Plane(&'a mut Target, (i32, i32)),
    Surface(&'a mut Surface),
}

impl Renderer {
    /// From here on, what can be gathered is; only at a finer detail.
    pub fn gather(&mut self) {
        self.gathers = self.detail() > 1;
    }

    /// Draws what is gathered, and gathers no more.
    pub fn paint(&mut self) {
        self.gathers = false;
        self.settle();
    }

    /// Draws what is gathered.
    pub(crate) fn settle(&mut self) {
        if self.stamps.is_empty() {
            return;
        }
        let stamps = std::mem::take(&mut self.stamps);
        let tab = self.tab.clone();
        let mut planes = self.fine_planes();
        let k = planes.k;
        put_on(&stamps, k, planes.p.iter_mut(), self.surface.as_mut(), &tab);
        self.put_planes(planes);
        self.stamps = stamps;
        self.stamps.clear();
    }

    /// Gathers a stamp, or draws it now.
    pub(crate) fn stamp(&mut self, s: Stamp) {
        self.stamps.push(s);
        if !self.gathers {
            self.settle();
        }
    }
}

fn put_on<'a>(stamps: &[Stamp], k: i32, planes: impl Iterator<Item = &'a mut Target>, surface: Option<&'a mut Surface>, tab: &Tables) {
    let seen: Vec<Seen> = stamps
        .iter()
        .map(|s| match s {
            Stamp::Sprite { clip, p, at, sk } => Seen::Sprite(clip, p, *at, *sk),
            Stamp::Shade { clip, pic, at, from } => Seen::Shade(clip, pic, *at, *from),
            Stamp::Put { clip, pic, at, mix, .. } => Seen::Put(clip, pic, *at, *mix),
            Stamp::Cells { of, .. } => Seen::Cells(of),
        })
        .collect();
    let shapes: Vec<_> = stamps
        .iter()
        .filter_map(|s| match s {
            Stamp::Put { clip, pic, at, up, mark, .. } => Some((*mark, Shape::Of(clip, pic, *at, *up))),
            Stamp::Cells { of, mark } => Some((*mark, Shape::Cells(of))),
            _ => None,
        })
        .collect();
    let surface = surface.filter(|_| !shapes.is_empty()).map(Work::Surface);
    let work: Vec<Work> = surface.into_iter().chain(planes.zip(0..).map(|(t, i)| Work::Plane(t, (i % k, i / k)))).collect();
    let most = std::thread::available_parallelism().map_or(1, |n| n.get().saturating_sub(2).max(1)).min(work.len());
    let work = Mutex::new(work);
    // as an item that fails: the rest of the frame is drawn
    let run = || drop(catch_unwind(AssertUnwindSafe(|| loop {
        let next = work.lock().unwrap_or_else(|e| e.into_inner()).pop();
        match next {
            None => break,
            Some(Work::Surface(s)) => {
                let mark = s.mark;
                for (m, shape) in &shapes {
                    s.mark = *m;
                    match shape {
                        Shape::Of(clip, pic, at, up) => pic.shape_on(s, clip, k, *at, *up),
                        Shape::Cells(of) => of.iter().for_each(|c| s.set(c.at.0, c.at.1, c.normal, c.height)),
                    }
                }
                s.mark = mark;
            }
            Some(Work::Plane(t, sub)) => {
                for s in &seen {
                    match s {
                        Seen::Sprite(clip, p, (x, y), sk) => sprite_on(t, tab, clip, p, *x, *y, *sk),
                        Seen::Shade(clip, pic, at, from) => pic.shade_on(t, k, sub, clip, &tab.blend, *at, *from),
                        Seen::Put(clip, pic, at, mix) => pic.put_on(t, k, sub, clip, *at, mix.then_some(&tab.blend[..])),
                        Seen::Cells(of) => {
                            for c in of.iter().filter(|c| (c.at.0 % k, c.at.1 % k) == sub) {
                                t.set(c.at.0 / k, c.at.1 / k, c.c);
                            }
                        }
                    }
                }
            }
        }
    })));
    if stamps.len() < FEW {
        return run();
    }
    std::thread::scope(|s| {
        for _ in 1..most {
            // without a thread the others do its part
            let _ = std::thread::Builder::new().spawn_scoped(s, run);
        }
        run();
    });
}
