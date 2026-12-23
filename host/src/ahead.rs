//! Reads the models and their textures on a thread of its own, so that the frame in which a unit first comes into view need not.
//! What it has not read yet when a frame wants it is read then, as without it: the frames are the same either way.

use crate::formats::{Gaf, Model, Picture};
use crate::raster::Renderer;
use crate::vfs::Vfs;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::sync::mpsc::{Receiver, channel};
use std::sync::Arc;

/// A texture's file and place in it, by its name.
pub type TexIndex = HashMap<String, (String, usize)>;

pub enum Loaded {
    Gaf(String, Option<Arc<Gaf>>),
    Index(TexIndex),
    Picture(String, Option<Picture>),
    Model(String, Option<Box<Model>>),
}

/// The key of a frame in `Renderer::gaf_pics`.
pub fn frame_key(file: &str, entry: &str, frame: usize, offs: Option<(i32, i32)>) -> String {
    format!("{file}\u{1}{entry}\u{1}{frame}\u{1}{offs:?}")
}

/// The textures of all files, the first of a name to win: `logos.gaf` comes last.
pub fn index(files: Vec<String>, mut gaf: impl FnMut(&str) -> Option<Arc<Gaf>>) -> TexIndex {
    let mut of = TexIndex::new();
    let mut order: Vec<String> = files.into_iter().filter(|f| f.ends_with(".gaf") && f != "logos.gaf").collect();
    order.push("logos.gaf".to_string());
    for f in order {
        let path = format!("textures/{f}");
        if let Some(g) = gaf(&path) {
            for (i, e) in g.entries.iter().enumerate() {
                of.entry(e.name.to_ascii_lowercase()).or_insert((path.clone(), i));
            }
        }
    }
    of
}

/// The reading itself; `send` is false when nobody wants more.
fn read(mut vfs: Vfs, send: impl Fn(Loaded) -> bool) -> Option<()> {
    let ok = |sent: bool| sent.then_some(());
    let mut gafs: HashMap<String, Option<Arc<Gaf>>> = HashMap::new();
    let files = vfs.list_files("textures");
    let of = index(files, |path| {
        let g = vfs.read(path).and_then(Gaf::parse).map(Arc::new);
        gafs.insert(path.to_string(), g.clone());
        g
    });
    for (path, g) in &gafs {
        ok(send(Loaded::Gaf(path.clone(), g.clone())))?;
    }
    ok(send(Loaded::Index(of.clone())))?;
    let mut sent = HashSet::new();
    for f in vfs.list_files("objects3d") {
        let Some(name) = f.strip_suffix(".3do") else { continue };
        let m = vfs.read(&format!("objects3d/{f}")).and_then(|d| Model::parse(&d)).map(Box::new);
        for tex in m.iter().flat_map(|m| crate::model::textures_of(m)) {
            let Some((path, at)) = of.get(&tex.to_ascii_lowercase()) else { continue };
            let Some(g) = gafs.get(path).and_then(|g| g.as_ref()) else { continue };
            let e = &g.entries[*at];
            // the ten colours of a logo; of a moving texture, the frame that a kept picture has
            let frames = if e.frames.len() == 10 && path.ends_with("/logos.gaf") { 10 } else { e.frames.len().min(1) };
            for i in 0..frames {
                let key = frame_key(path, &e.name, i, None);
                if sent.insert(key.clone()) {
                    ok(send(Loaded::Picture(key, g.find(&e.name).and_then(|at| g.frame(at, i)))))?;
                }
            }
        }
        ok(send(Loaded::Model(name.to_string(), m)))?;
    }
    Some(())
}

impl Renderer {
    /// Starts reading ahead.
    pub fn read_ahead(&mut self) {
        let vfs = self.vfs.again();
        let (to, from) = channel();
        let run = move || {
            read(vfs, |l| to.send(l).is_ok());
        };
        if std::thread::Builder::new().name("read ahead".to_string()).spawn(run).is_ok() {
            self.ahead = Some(from);
        }
    }

    /// Takes over what has been read; what a frame has read by itself stays.
    pub(crate) fn take_ahead(&mut self) {
        let Some(from) = self.ahead.take() else { return };
        if self.take(&from) {
            self.ahead = Some(from);
        }
    }

    /// False: there will be no more.
    fn take(&mut self, from: &Receiver<Loaded>) -> bool {
        loop {
            match from.try_recv() {
                Ok(Loaded::Gaf(path, g)) => drop(self.gafs.entry(path).or_insert(g)),
                Ok(Loaded::Index(of)) => drop(self.tex_index.get_or_insert(of)),
                Ok(Loaded::Picture(key, p)) => drop(self.gaf_pics.entry(key).or_insert_with(|| p.map(Rc::new))),
                Ok(Loaded::Model(name, m)) => drop(self.models.entry(name).or_insert_with(|| m.map(|m| Rc::new(*m)))),
                Err(e) => return e == std::sync::mpsc::TryRecvError::Empty,
            }
        }
    }
}
