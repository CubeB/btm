//! GAF, 3DO, font and TNT readers.

#[derive(Clone, Default)]
pub struct Picture {
    pub w: i32,
    pub h: i32,
    pub xo: i32,
    pub yo: i32,
    pub transparent: u8,
    pub compressed: u8,
    pub blend: u8,
    pub pix: Vec<u8>,
    /// Present cells of a compressed picture (1 present); empty for an uncompressed one.
    pub mask: Vec<u8>,
    pub layers: Vec<Picture>,
}

impl Picture {
    #[inline]
    pub fn present(&self, i: usize) -> bool {
        if self.compressed != 0 {
            self.mask[i] != 0
        } else {
            self.pix[i] != self.transparent
        }
    }
}

fn u16at(d: &[u8], at: usize) -> Option<u16> {
    d.get(at..at + 2).map(|s| u16::from_le_bytes([s[0], s[1]]))
}
fn i16at(d: &[u8], at: usize) -> Option<i16> {
    u16at(d, at).map(|v| v as i16)
}
fn i32at(d: &[u8], at: usize) -> Option<i32> {
    d.get(at..at + 4).map(|s| i32::from_le_bytes([s[0], s[1], s[2], s[3]]))
}
/// A file offset read as `i32`: a negative one lies outside every file, so it is moved far past the end.
fn offat(d: &[u8], at: usize) -> Option<usize> {
    i32at(d, at).map(|v| if v < 0 { usize::MAX >> 2 } else { v as usize })
}
fn u32at(d: &[u8], at: usize) -> Option<u32> {
    i32at(d, at).map(|v| v as u32)
}

pub struct GafEntry {
    pub name: String,
    pub looping: u8,
    pub frames: Vec<(usize, u16)>,
}

pub struct Gaf {
    data: Vec<u8>,
    pub entries: Vec<GafEntry>,
}

impl Gaf {
    pub fn parse(data: Vec<u8>) -> Option<Gaf> {
        let count = (u16at(&data, 4)? as i16).max(0) as usize;
        let mut entries = Vec::new();
        let mut total = 0usize;
        for i in 0..count {
            let eo = u32at(&data, 12 + 4 * i)? as usize;
            let nframes = u16at(&data, eo)? as usize;
            let looping = *data.get(eo + 2)?;
            let nm = data.get(eo + 8..eo + 40)?;
            let n = nm.iter().position(|&c| c == 0).unwrap_or(32);
            let name = crate::raster::name_str(&nm[..n]);
            total += nframes;
            if total > (1 << 22) {
                return None;
            }
            let mut frames = Vec::new();
            for j in 0..nframes {
                let fo = u32at(&data, eo + 40 + 8 * j)? as usize;
                let dur = u32at(&data, eo + 44 + 8 * j)? as u16;
                frames.push((fo, dur));
            }
            entries.push(GafEntry { name, looping, frames });
        }
        Some(Gaf { data, entries })
    }

    /// The first entry of this name, ignoring ASCII case.
    pub fn find(&self, name: &str) -> Option<usize> {
        self.entries.iter().position(|e| e.name.eq_ignore_ascii_case(name))
    }

    pub fn frame(&self, entry: usize, frame: usize) -> Option<Picture> {
        let (fo, _) = *self.entries.get(entry)?.frames.get(frame)?;
        self.record(fo, true)
    }

    fn record(&self, at: usize, top: bool) -> Option<Picture> {
        let d = &self.data;
        let w = u16at(d, at)? as i32;
        let h = u16at(d, at + 2)? as i32;
        let xo = i16at(d, at + 4)? as i32;
        let yo = i16at(d, at + 6)? as i32;
        let transparent = *d.get(at + 8)?;
        let compressed = *d.get(at + 9)?;
        let subs = *d.get(at + 10)? as usize;
        let blend = *d.get(at + 11)?;
        let ptr = u32at(d, at + 16)? as usize;
        let mut p = Picture { w, h, xo, yo, transparent, compressed, blend, ..Default::default() };
        if subs != 0 {
            if !top {
                return None;
            }
            let mut total = 0usize;
            for k in 0..subs {
                let so = u32at(d, ptr + 4 * k)? as usize;
                let l = self.record(so, false)?;
                // a layered frame holds at most as many cells as one plane
                total += l.pix.len();
                if total > (1 << 26) {
                    return None;
                }
                p.layers.push(l);
            }
            return Some(p);
        }
        let (wu, hu) = (w as usize, h as usize);
        if wu * hu > (1 << 26) {
            return None;
        }
        if compressed == 0 {
            let src = d.get(ptr..ptr + wu * hu).map(|s| s.to_vec()).unwrap_or_else(|| {
                let mut v = vec![0u8; wu * hu];
                if ptr <= d.len() {
                    let n = (d.len() - ptr).min(wu * hu);
                    v[..n].copy_from_slice(&d[ptr..ptr + n]);
                }
                v
            });
            p.pix = src;
        } else {
            p.pix = vec![0u8; wu * hu];
            p.mask = vec![0u8; wu * hu];
            let mut pos = ptr;
            // commands that advance nothing make a row scan to the end of the file: bound the work of the picture
            let mut work = 0usize;
            for row in 0..hu {
                if work > (1 << 28) {
                    break;
                }
                let cnt = match u16at(d, pos) {
                    Some(c) => c as usize,
                    None => break,
                };
                let start = pos + 2;
                let next = start + cnt;
                if cnt > 0 {
                    let mut px = 0usize;
                    let mut q = start;
                    while px < wu {
                        let b = match d.get(q) {
                            Some(&b) => b,
                            None => break,
                        };
                        q += 1;
                        work += 1;
                        if b & 1 != 0 {
                            px += (b >> 1) as usize;
                        } else if b & 2 != 0 {
                            let n = ((b >> 2) as usize + 1).min(wu - px);
                            let v = match d.get(q) {
                                Some(&v) => v,
                                None => break,
                            };
                            q += 1;
                            for k in 0..n {
                                p.pix[row * wu + px + k] = v;
                                p.mask[row * wu + px + k] = 1;
                            }
                            px += n;
                        } else {
                            let n = ((b >> 2) as usize + 1).min(wu - px);
                            for k in 0..n {
                                let v = match d.get(q + k) {
                                    Some(&v) => v,
                                    None => 0,
                                };
                                p.pix[row * wu + px + k] = v;
                                p.mask[row * wu + px + k] = 1;
                            }
                            q += n;
                            px += n;
                        }
                    }
                }
                pos = next;
            }
        }
        Some(p)
    }
}

pub struct Prim {
    pub colour: i32,
    pub idx: Vec<u16>,
    /// The words that follow the index list, to make three indices for the normal of a face of under 3 vertices.
    pub ext: Vec<u16>,
    io: usize,
    pub tex: Option<String>,
}

pub struct Piece {
    pub name: String,
    pub offset: [i32; 3],
    pub verts: Vec<[i32; 3]>,
    vo: usize,
    pub prims: Vec<Prim>,
    pub selection: i32,
    pub parent: Option<usize>,
}

pub struct Model {
    /// Pieces in tree order (a piece, its children and theirs, then its next sibling); 0 is the root.
    pub pieces: Vec<Piece>,
    /// The faces' normals (`crate::surface::corner_normals`), made when they are first asked for.
    pub normals: std::cell::OnceCell<crate::surface::Normals>,
    span: std::cell::OnceCell<(f32, f32)>,
    /// The faces as the fine pictures read them, made when they are first asked for.
    pub table: std::cell::OnceCell<crate::model::Table>,
    cells: usize,
    seen: std::collections::HashSet<usize>,
}

impl Model {
    /// A model of (name, offset, vertices, flat faces with their colours, parent).
    #[cfg(test)]
    #[allow(clippy::type_complexity)]
    pub fn made(pieces: Vec<(&str, [i32; 3], Vec<[i32; 3]>, Vec<(i32, Vec<u16>)>, Option<usize>)>) -> Model {
        let prim = |(colour, idx)| Prim { colour, idx, ext: Vec::new(), io: 0, tex: None };
        let piece = |(name, offset, verts, faces, parent): (&str, _, _, Vec<_>, _)| Piece {
            name: name.to_string(),
            offset,
            verts,
            vo: 0,
            prims: faces.into_iter().map(prim).collect(),
            selection: -1,
            parent,
        };
        Model { pieces: pieces.into_iter().map(piece).collect(), normals: Default::default(), span: Default::default(), table: Default::default(), cells: 0, seen: Default::default() }
    }

    /// The lowest and the highest corner of the model at rest, in pixels of height over its origin.
    pub fn span(&self) -> (f32, f32) {
        *self.span.get_or_init(|| {
            let mut up: Vec<i32> = Vec::with_capacity(self.pieces.len());
            let mut span = (i32::MAX, i32::MIN);
            for p in &self.pieces {
                // a piece comes after its parent
                let of = p.parent.and_then(|q| up.get(q)).copied().unwrap_or(0).wrapping_add(p.offset[1]);
                up.push(of);
                for v in &p.verts {
                    let y = v[1].wrapping_add(of);
                    span = (span.0.min(y), span.1.max(y));
                }
            }
            if span.0 > span.1 { (0.0, 0.0) } else { (span.0 as f32 / 65536.0, span.1 as f32 / 65536.0) }
        })
    }

    pub fn parse(d: &[u8]) -> Option<Model> {
        let mut m = Model { pieces: Vec::new(), normals: Default::default(), span: Default::default(), table: Default::default(), cells: 0, seen: Default::default() };
        m.chain(d, 0, None, 0)?;
        if m.pieces.is_empty() {
            return None;
        }
        if m.pieces.iter().all(|p| p.prims.iter().all(|pr| pr.idx.len() >= 3)) {
            return Some(m);
        }
        // a copy of the file with the mirror applied: the x and z words of a vertex are negated (last writer wins)
        let mut mir = d.to_vec();
        for p in &m.pieces {
            for (i, v) in p.verts.iter().enumerate() {
                let b = p.vo + 12 * i;
                mir[b..b + 4].copy_from_slice(&v[0].to_le_bytes());
                mir[b + 8..b + 12].copy_from_slice(&v[2].to_le_bytes());
            }
        }
        let byte = |o: usize| mir.get(o).copied();
        for p in m.pieces.iter_mut() {
            for pr in p.prims.iter_mut() {
                for k in pr.idx.len()..3 {
                    // a word past the end of the file (or a negative offset): the face is not defined and is
                    // drawn as (0,1,0); 0xFFFF stands for it (a piece of 65536 or more vertices is undefined too)
                    let w = pr.io.checked_add(2 * k).and_then(|o| Some(u16::from_le_bytes([byte(o)?, byte(o.checked_add(1)?)?])));
                    pr.ext.push(w.unwrap_or(0xFFFF));
                }
            }
        }
        Some(m)
    }

    fn chain(&mut self, d: &[u8], mut at: usize, parent: Option<usize>, depth: u32) -> Option<()> {
        if depth > 2048 {
            return None;
        }
        loop {
            if self.pieces.len() > (1 << 16) || self.cells > (1 << 24) {
                return None;
            }
            // a piece named as sibling or child twice is not called: refuse it
            if !self.seen.insert(at) {
                return None;
            }
            let nv = i32at(d, at + 4)?;
            let np = i32at(d, at + 8)?;
            let sel = i32at(d, at + 12)?;
            let off = [i32at(d, at + 16)?, i32at(d, at + 20)?, i32at(d, at + 24)?];
            let name_off = offat(d, at + 28)?;
            let vo = offat(d, at + 36)?;
            let po = offat(d, at + 40)?;
            let name = if name_off == 0 {
                String::new()
            } else {
                let s = d.get(name_off..)?;
                let n = s.iter().position(|&c| c == 0)?;
                crate::raster::name_str(&s[..n])
            };
            let mut verts = Vec::new();
            for i in 0..nv.max(0) as usize {
                self.cells += 1;
                let b = vo + 12 * i;
                verts.push([i32at(d, b)?, i32at(d, b + 4)?, i32at(d, b + 8)?]);
            }
            let mut prims = Vec::new();
            for i in 0..np.max(0) as usize {
                let b = po + 32 * i;
                self.cells += 1;
                if self.cells > (1 << 24) {
                    return None;
                }
                let colour = i32at(d, b)?;
                let n = i32at(d, b + 4)?.max(0) as usize;
                let io = offat(d, b + 12)?;
                let to = offat(d, b + 16)?;
                let mut idx = Vec::new();
                for k in 0..n {
                    self.cells += 1;
                    if self.cells > (1 << 24) {
                        return None;
                    }
                    idx.push(u16at(d, io + 2 * k)?);
                }
                let tex = if to == 0 {
                    None
                } else {
                    let s = d.get(to..)?;
                    let n = s.iter().position(|&c| c == 0)?;
                    Some(crate::raster::name_str(&s[..n]))
                };
                prims.push(Prim { colour, idx, ext: Vec::new(), io, tex });
            }
            // the game's reordering of a piece's primitives
            let mut selection = sel;
            if sel != -1 && !prims.is_empty() {
                if (sel as usize) < prims.len() {
                    prims.swap(0, sel as usize);
                }
                selection = 0;
            }
            if prims.len() > 2 {
                let height = |p: &Prim| -> i32 {
                    if p.idx.is_empty() {
                        return 0;
                    }
                    let mut s: i32 = 0;
                    for &i in &p.idx {
                        s = s.wrapping_add(verts.get(i as usize).map(|v| v[1]).unwrap_or(0));
                    }
                    s.wrapping_div(p.idx.len() as i32)
                };
                // the bubble pass of the game is a stable sort of every primitive after the first
                let mut rest: Vec<(i32, Prim)> = prims.drain(1..).map(|p| (height(&p), p)).collect();
                rest.sort_by_key(|(h, _)| *h);
                prims.extend(rest.into_iter().map(|(_, p)| p));
            }
            // mirror
            let off = [off[0].wrapping_neg(), off[1], off[2].wrapping_neg()];
            for v in verts.iter_mut() {
                v[0] = v[0].wrapping_neg();
                v[2] = v[2].wrapping_neg();
            }
            let me = self.pieces.len();
            self.pieces.push(Piece { name, offset: off, verts, vo, prims, selection, parent });
            let child_off = offat(d, at + 48)?;
            if child_off != 0 {
                self.chain(d, child_off, Some(me), depth + 1)?;
            }
            let sib = offat(d, at + 44)?;
            if sib == 0 {
                break;
            }
            at = sib;
        }
        Some(())
    }

    pub fn find(&self, name: &str) -> Option<usize> {
        self.pieces.iter().position(|p| p.name.eq_ignore_ascii_case(name))
    }
}

pub struct Font {
    pub height: i32,
    pub rise: i32,
    first: usize,
    data: Vec<u8>,
}

impl Font {
    pub fn parse(data: Vec<u8>) -> Option<Font> {
        if data.len() < 4 {
            return None;
        }
        Some(Font { height: data[0] as i32, rise: data[2] as i8 as i32, first: data[3] as usize, data })
    }

    /// The glyph's width and the offset of its bits.
    pub fn glyph(&self, c: u8) -> Option<(i32, usize)> {
        let c = c as usize;
        if c < self.first {
            return None;
        }
        let at = 4 + 2 * (c - self.first);
        let o = u16at(&self.data, at)? as usize;
        if o == 0 {
            return None;
        }
        let w = *self.data.get(o)? as i32;
        if w == 0 {
            return None;
        }
        Some((w, o + 1))
    }

    pub fn bit(&self, base: usize, n: usize) -> bool {
        match self.data.get(base + (n >> 3)) {
            Some(b) => (b >> (7 - (n & 7))) & 1 != 0,
            None => false,
        }
    }
}

pub struct Tnt {
    pub data: Vec<u8>,
    pub width: i32,
    pub height: i32,
    pub version: i32,
    tilemap: usize,
    attrs: usize,
    tileset: usize,
    pub sea: i32,
}

impl Tnt {
    pub fn parse(data: Vec<u8>) -> Option<Tnt> {
        let version = i32at(&data, 0)?;
        let width = i32at(&data, 4)?;
        let height = i32at(&data, 8)?;
        let tilemap = i32at(&data, 12)? as usize;
        let attrs = i32at(&data, 16)? as usize;
        let tileset = i32at(&data, 20)? as usize;
        let sea = data.get(36).copied().unwrap_or(0) as i32;
        Some(Tnt { data, width, height, version, tilemap, attrs, tileset, sea })
    }

    pub fn grid_w(&self) -> i32 {
        self.width / 2
    }
    pub fn grid_h(&self) -> i32 {
        self.height / 2
    }

    pub fn tile_at(&self, col: i32, row: i32) -> i32 {
        if col < 0 || row < 0 || col >= self.grid_w() || row >= self.grid_h() {
            return 0;
        }
        let at = self.tilemap + 2 * (row as usize * self.grid_w() as usize + col as usize);
        u16at(&self.data, at).unwrap_or(0) as i32
    }

    pub fn tile_pixel(&self, tile: i32, r: usize, c: usize) -> u8 {
        let at = self.tileset + 1024 * tile.max(0) as usize + r * 32 + c;
        self.data.get(at).copied().unwrap_or(0)
    }

    /// `out.len()` pixels of a tile's row `r` from column `c`, each as `tile_pixel` gives it.
    pub fn tile_row(&self, tile: i32, r: usize, c: usize, out: &mut [u8]) {
        let at = self.tileset.wrapping_add(1024usize.wrapping_mul(tile.max(0) as usize)).wrapping_add(r * 32).wrapping_add(c);
        match at.checked_add(out.len()).and_then(|end| self.data.get(at..end)) {
            Some(s) => out.copy_from_slice(s),
            None => {
                for (i, o) in out.iter_mut().enumerate() {
                    *o = self.data.get(at.wrapping_add(i)).copied().unwrap_or(0);
                }
            }
        }
    }

    /// Height byte of a cell of the attribute table.
    pub fn cell_height(&self, cx: i32, cz: i32) -> i32 {
        let rec = if self.version == 0x1020 { 8 } else { 4 };
        let at = self.attrs + rec * (cz as usize * self.width as usize + cx as usize);
        self.data.get(at).copied().unwrap_or(0) as i32
    }

    /// The ground height at a world position, -1 outside the map.
    pub fn ground(&self, wx: i32, wz: i32) -> i32 {
        let x = (wx >> 16) as i16 as i32;
        let z = (wz >> 16) as i16 as i32;
        let cx = x >> 4;
        let cz = z >> 4;
        let fx = x & 15;
        let fz = z & 15;
        if cx < 0 || cx + 1 >= self.width || cz < 0 || cz + 1 >= self.height {
            return -1;
        }
        let a = self.cell_height(cx, cz);
        let b = self.cell_height(cx + 1, cz);
        let e = self.cell_height(cx, cz + 1);
        let f = self.cell_height(cx + 1, cz + 1);
        let r = a + (b - a) * fx / 16;
        r + (((e + (f - e) * fx / 16) - r) * fz) / 16
    }
}

