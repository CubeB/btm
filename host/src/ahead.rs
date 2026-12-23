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
        for tex in m.iter().flat_map(|m| &m.pieces).flat_map(|p| &p.prims).filter_map(|p| p.tex.as_deref()) {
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

    /// Takes over what has been read, before a frame; what a frame has read by itself stays.
    pub fn take_ahead(&mut self) {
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tables::Tables;

    /// A file of textures: for each its name and its frames, of 2 by 2 pixels of a colour.
    fn gaf(textures: &[(&str, &[u8])]) -> Vec<u8> {
        let mut d = vec![0u8; 12 + 4 * textures.len()];
        d[4] = textures.len() as u8;
        let put = |d: &mut Vec<u8>, at: usize, v: usize| d[at..at + 4].copy_from_slice(&(v as u32).to_le_bytes());
        for (i, (name, colours)) in textures.iter().enumerate() {
            let entry = d.len();
            put(&mut d, 12 + 4 * i, entry);
            d.resize(entry + 40 + 8 * colours.len(), 0);
            d[entry] = colours.len() as u8;
            d[entry + 8..entry + 8 + name.len()].copy_from_slice(name.as_bytes());
            for (j, colour) in colours.iter().enumerate() {
                let frame = d.len();
                put(&mut d, entry + 40 + 8 * j, frame);
                d.resize(frame + 20, 0);
                (d[frame], d[frame + 2]) = (2, 2);
                put(&mut d, frame + 16, frame + 20);
                d.extend_from_slice(&[*colour; 4]);
            }
        }
        d
    }

    /// A model of one piece and a face with this texture.
    fn model(texture: &str) -> Vec<u8> {
        let (verts, face, corners, name) = (52, 88, 120, 126);
        let mut d = vec![0u8; name];
        let words = [(4, 3), (8, 1), (12, -1), (28, name as i32), (36, verts), (40, face), (verts, 9), (verts + 16, 9), (face + 4, 3), (face + 12, corners), (face + 16, name as i32)];
        for (at, v) in words {
            d[at as usize..at as usize + 4].copy_from_slice(&v.to_le_bytes());
        }
        (d[corners as usize + 2], d[corners as usize + 4]) = (1, 2);
        d.extend_from_slice(texture.as_bytes());
        d.push(0);
        d
    }

    #[test]
    fn what_is_read_ahead_is_what_a_frame_would_read() {
        let dir = std::env::temp_dir().join(format!("btm-raster-ahead-{}", std::process::id()));
        for d in ["textures", "objects3d"] {
            std::fs::create_dir_all(dir.join(d)).unwrap();
        }
        let ten: Vec<u8> = (20..30).collect();
        let files = [
            ("textures/a.gaf", gaf(&[("Steel", &[1, 2]), ("Unused", &[3])])),
            // a name that an earlier file has, and one of the teams' colours
            ("textures/b.gaf", gaf(&[("steel", &[4]), ("Rust", &[5])])),
            ("textures/logos.gaf", gaf(&[("Logo", &ten)])),
            ("textures/broken.gaf", vec![9]),
            ("objects3d/one.3do", model("STEEL")),
            ("objects3d/two.3do", model("Logo")),
            ("objects3d/three.3do", model("nowhere")),
            ("objects3d/broken.3do", vec![1, 2, 3]),
        ];
        for (path, data) in &files {
            std::fs::write(dir.join(path), data).unwrap();
        }
        let new = || Renderer::new(Vfs::mount(&dir), Tables::new(vec![0; 1024]));
        let (mut ahead, mut plain) = (new(), new());
        ahead.read_ahead();
        for _ in 0..1000 {
            ahead.take_ahead();
            if ahead.ahead.is_none() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        assert!(ahead.ahead.is_none(), "it ends");
        let of = index(plain.vfs.list_files("textures"), |p| {
            let g = plain.vfs.read(p).and_then(Gaf::parse).map(Arc::new);
            plain.gafs.insert(p.to_string(), g.clone());
            g
        });
        assert_eq!(ahead.tex_index.as_ref(), Some(&of));
        assert_eq!(of["steel"], ("textures/a.gaf".to_string(), 0));
        // from here on nothing can be read from the files
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(ahead.gafs.len(), 4);
        for name in ["one", "two", "three"] {
            let m = ahead.model(name).unwrap();
            assert_eq!((m.pieces.len(), m.pieces[0].prims.len()), (1, 1), "{name}");
        }
        assert!(ahead.model("broken").is_none() && ahead.gafs["textures/broken.gaf"].is_none());
        let mut keys: Vec<&String> = ahead.gaf_pics.keys().collect();
        keys.sort();
        assert_eq!(keys.len(), 11, "the first frame of one texture and the ten of a logo: {keys:?}");
        // each is the picture that drawing asks for by the same key
        let kept = ahead.gaf_pics.clone();
        ahead.gaf_pics.clear();
        for (file, entry, frames) in [("textures/a.gaf", "Steel", 1), ("textures/logos.gaf", "Logo", 10)] {
            for i in 0..frames {
                let own = ahead.gaf_frame(file, entry, i, None).unwrap();
                let read = kept[&frame_key(file, entry, i, None)].as_ref().unwrap();
                assert_eq!((own.w, own.h, &own.pix), (read.w, read.h, &read.pix));
            }
        }
    }

    #[test]
    fn what_a_frame_has_read_stays() {
        let mut r = Renderer::new(Vfs::mount(std::path::Path::new("nowhere")), Tables::new(vec![0; 1024]));
        r.models.insert("one".into(), None);
        let (to, from) = channel();
        r.ahead = Some(from);
        to.send(Loaded::Model("one".into(), Model::parse(&model("x")).map(Box::new))).unwrap();
        to.send(Loaded::Model("two".into(), Model::parse(&model("x")).map(Box::new))).unwrap();
        r.take_ahead();
        assert!(r.model("one").is_none() && r.model("two").is_some() && r.ahead.is_some());
        drop(to);
        r.take_ahead();
        assert!(r.ahead.is_none());
    }
}
