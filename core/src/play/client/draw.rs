//! What a client script draws, and its images (`specs/client-lua.md`, section 4.6): each call becomes the display operations the
//! presentation's own drawing is made of.
use super::api::{bad, coord, file, flag, footprint, int, ints, opt_int, sight_grid, text as text_arg, to_screen, unit_type, Out};
use super::lua::{Arg, Enc};
use super::{is_covered, map_size, read_bank, read_file, running, spend, test_sites, Cost};
use crate::play::host::{Host, VIEW_BASE};
use crate::play::machine::host;
use crate::play::present::display::{hb, inter, name_field, Display, LiveOp, Pic};
use crate::play::view::layout::{PlayerView as PV, ViewPlayer};
use crate::wasm::Caller;
use std::collections::HashMap;
use std::sync::Arc;

type C<'a, 'b> = &'a mut Caller<'b, Host>;

const MAX_IMAGES: usize = 256;
const MAX_PIXELS: usize = 16_777_216;

pub struct Image {
    w: i32,
    h: i32,
    pix: Vec<u8>,
    /// The pixels that aren't drawn; empty for none.
    hidden: Vec<bool>,
    transparent: Option<u8>,
    /// Every palette index is used, so none can stand for a hidden pixel.
    opaque: bool,
    /// The colours of a map image with fog, before the fog.
    map: Option<Arc<Vec<u8>>>,
}

/// What the images and colours of a match are made from.
#[derive(Default)]
pub struct Ground {
    land: Option<Arc<Land>>,
    palette: Option<Arc<Palette>>,
    colors: HashMap<i32, i32>,
    /// By the interface's colours, the palette index they are drawn in.
    pub interface: Option<Arc<Vec<u8>>>,
    /// The heights of sites, by type and cell: of the terrain and the sea alone, so they stay for the match.
    pub sites: HashMap<(i32, i32, i32), i32>,
}

impl Ground {
    /// The palette's index nearest a colour; without a palette, black or white.
    pub fn nearest(&self, rgb: [i32; 3]) -> i32 {
        self.palette.as_ref().map_or(if rgb.iter().sum::<i32>() > 382 { 255 } else { 0 }, |p| p.nearest(rgb) as i32)
    }
}

struct Palette {
    rgb: Vec<[i32; 3]>,
    gray: Vec<u8>,
}

impl Palette {
    fn new(b: &[u8]) -> Palette {
        let mut p = Palette { rgb: b.chunks_exact(4).take(256).map(|c| [c[0] as i32, c[1] as i32, c[2] as i32]).collect(), gray: Vec::new() };
        p.gray = p.rgb.iter().map(|c| (c[0] + c[1] + c[2]) / 3).map(|g| p.nearest([g, g, g])).collect();
        p
    }
    /// For each colour of the interface's palette file the index of the nearest here, as the presentation finds it
    /// (`specs/presentation-battle.md`, chapter 4.A): by the sum of the differences, the lowest index of equals.
    fn interface(&self, gui: &[u8]) -> Vec<u8> {
        let far = |c: &[u8], p: &[i32; 3]| (0..3).map(|i| (c[i] as i32 - p[i]).abs()).sum::<i32>();
        gui.chunks_exact(4).take(256).map(|c| (0..self.rgb.len()).min_by_key(|i| far(c, &self.rgb[*i])).unwrap_or(0) as u8).collect()
    }
    fn nearest(&self, c: [i32; 3]) -> u8 {
        let far = |p: &[i32; 3]| (0..3).map(|i| (p[i] - c[i]) * (p[i] - c[i])).sum::<i32>();
        (0..self.rgb.len()).min_by_key(|i| far(&self.rgb[*i])).unwrap_or(0) as u8
    }
}

// ---- drawing

/// The display, with the target and the clip of the draw point that runs.
fn canvas<'a>(c: C<'a, '_>) -> Out<&'a mut Display> {
    if running(host(c)).0.layer.is_none() {
        return bad("only a draw callback can draw");
    }
    spend(c, Cost::Items, 1)?;
    let h: &'a mut Host = host(c);
    match h.present.as_deref_mut() {
        Some(p) => Ok(&mut p.disp),
        None => bad("nothing is drawn here"),
    }
}

fn color_arg(a: &[Arg], i: usize) -> Out<i32> {
    match int(a, i)? {
        v @ 0..=255 => Ok(v),
        _ => bad("a colour is a palette index from 0 to 255"),
    }
}

fn four(a: &[Arg]) -> Out<[i32; 4]> {
    Ok([coord(a, 0)?, coord(a, 1)?, coord(a, 2)?, coord(a, 3)?])
}

pub fn fill(c: C, a: &[Arg], _: &mut Enc) -> Out {
    let (r, color) = (four(a)?, color_arg(a, 4)?);
    let d = canvas(c)?;
    d.add("fill", inter(r, d.clip), &color.to_string(), None);
    Ok(())
}

/// `r`'s last two are the first pixel outside.
fn outline(d: &mut Display, r: [i32; 4], color: i32) {
    if r[0] < r[2] && r[1] < r[3] {
        d.add("outline", inter(r, d.clip), &format!("{} {} {} {} {color}", r[0], r[1], r[2] - 1, r[3] - 1), None);
    }
}

pub fn rect(c: C, a: &[Arg], _: &mut Enc) -> Out {
    let (r, color) = (four(a)?, color_arg(a, 4)?);
    outline(canvas(c)?, r, color);
    Ok(())
}

pub fn line(c: C, a: &[Arg], _: &mut Enc) -> Out {
    let ([x0, y0, x1, y1], color) = (four(a)?, color_arg(a, 4)?);
    let d = canvas(c)?;
    let area = inter([x0.min(x1), y0.min(y1), x0.max(x1) + 1, y0.max(y1) + 1], d.clip);
    d.add("line", area, &format!("{x0} {y0} {x1} {y1} {color}"), None);
    Ok(())
}

pub fn circle(c: C, a: &[Arg], _: &mut Enc) -> Out {
    let (x, y, r, color, dashes) = (coord(a, 0)?, coord(a, 1)?, coord(a, 2)?, color_arg(a, 3)?, opt_int(a, 4)?);
    if !(0..=32767).contains(&r) || dashes.is_some_and(|d| !(1..=1000).contains(&d)) {
        return bad("the radius or the number of dashes is out of range");
    }
    let d = canvas(c)?;
    let area = inter([x - r, y - r, x + r + 1, y + r + 1], d.clip);
    match dashes {
        Some(n) => d.add("circle_dashed", area, &format!("{x} {y} {r} {color} {n} 0"), None),
        None => d.add("circle", area, &format!("{x} {y} {r} {color}"), None),
    }
    Ok(())
}

/// A text item's background for none.
pub const NO_BACKGROUND: i32 = 254;

/// A text as a `text` item has it.
pub fn spell(t: &[u8]) -> Vec<u8> {
    let mut spelled = Vec::with_capacity(t.len());
    for b in t {
        match b {
            0x21..=0x7e if *b != b'%' => spelled.push(*b),
            _ => spelled.extend(format!("%{b:02X}").bytes()),
        }
    }
    spelled
}

pub fn text(c: C, a: &[Arg], _: &mut Enc) -> Out {
    let (x, y, t, color) = (coord(a, 0)?, coord(a, 1)?, text_arg(a, 2)?, color_arg(a, 3)?);
    let font: &[u8] = match a.get(4) {
        None | Some(Arg::Nil) => b"smlfont",
        Some(Arg::Str(s)) if s == b"small" => b"smlfont",
        Some(Arg::Str(s)) if s == b"normal" => b"comix",
        _ => return bad("a font is \"small\" or \"normal\""),
    };
    if t.len() > 1024 {
        return bad("the text is longer than 1024 bytes");
    }
    let spelled = spell(t);
    canvas(c)?;
    let h = host(c);
    if let Some(p) = h.present.as_deref_mut() {
        p.disp.text(h.files.as_ref(), font, [color, NO_BACKGROUND, NO_BACKGROUND], x, y, &spelled);
    }
    Ok(())
}

pub fn clip(c: C, a: &[Arg], _: &mut Enc) -> Out {
    let r = if matches!(a.first(), None | Some(Arg::Nil)) { None } else { Some(four(a)?) };
    canvas(c)?;
    let layer = running(host(c)).0.layer.unwrap_or_default();
    canvas(c)?.clip = r.map_or(layer, |r| inter(r, layer));
    Ok(())
}

pub fn dots(c: C, a: &[Arg], _: &mut Enc) -> Out {
    let (xs, ys, colors, size) = (ints(a, 0)?, ints(a, 1)?, ints(a, 2)?, int(a, 3)?);
    if xs.len() != ys.len() || xs.len() != colors.len() {
        return bad("the lists are not of one length");
    }
    if !(1..=1024).contains(&size) || colors.iter().any(|v| !(0..=255).contains(v)) {
        return bad("the size or a colour is out of range");
    }
    spend(c, Cost::Items, xs.len())?;
    let d = canvas(c)?;
    for ((x, y), color) in xs.iter().zip(ys).zip(colors) {
        let (x0, y0) = (x.saturating_sub(size / 2), y.saturating_sub(size / 2));
        let area = inter([x0, y0, x0.saturating_add(size), y0.saturating_add(size)], d.clip);
        d.add("fill", area, &color.to_string(), None);
    }
    Ok(())
}

/// A site's outline: in the battle view at the ground's height, or in the covering mod's map rectangle.
pub fn site(c: C, a: &[Arg], _: &mut Enc) -> Out {
    let (ty, cx, cz, color) = (unit_type(c, a, 0)?, int(a, 1)?, int(a, 2)?, color_arg(a, 3)?);
    canvas(c)?;
    let h = host(c);
    let (w, d) = map_size(&h.mem);
    if !(0..w).contains(&cx) || !(0..d).contains(&cz) {
        return Ok(());
    }
    let (fx, fz) = footprint(h, ty);
    let (x0, z0, x1, z1) = (16 * cx, 16 * cz, 16 * (cx + fx), 16 * (cz + fz));
    let known = running(h).0.ground.sites.get(&(ty, cx, cz)).copied();
    let y = match known {
        Some(y) => y,
        None => test_sites(c, ty, &[(cx, cz)])?.first().map_or(0, |s| s.1),
    };
    let cl = running(host(c)).0;
    let r = if is_covered(cl) {
        let Some([mx, my, mw, mh]) = cl.covering_rect() else { return Ok(()) };
        let on = |v: i32, from: i32, size: i32, cells: i32| from + (v as i64 * size as i64).div_euclid(16 * cells as i64) as i32;
        [on(x0, mx, mw, w), on(z0 - (y >> 1), my, mh, d), on(x1, mx, mw, w), on(z1 - (y >> 1), my, mh, d)]
    } else {
        let at = |x: i32, z: i32| to_screen(&cl.state, x as i64, y as i64, z as i64);
        let ((ax, ay), (bx, by)) = (at(x0, z0), at(x1, z1));
        // the game's box has its last lines on the pixels past the footprint
        [ax as i32, ay as i32, bx as i32 + 1, by as i32 + 1]
    };
    outline(canvas(c)?, r, color);
    Ok(())
}

/// A player's colour: the middle of its logo on the minimap, whose frames are by colour.
pub fn color(c: C, a: &[Arg], o: &mut Enc) -> Out {
    let player = int(a, 0)?;
    if !(0..PV::players_N as i32).contains(&player) {
        return bad("no such player");
    }
    let h = host(c);
    let frame = h.mem.r8(VIEW_BASE + (PV::players + ViewPlayer::SIZE * player as usize + ViewPlayer::color) as u32) as i32;
    if let Some(v) = running(h).0.ground.colors.get(&frame) {
        o.int(*v);
        return Ok(());
    }
    let logo = gaf_frame(c, b"anims\\fx.gaf", b"radlogo", frame)?;
    let v = logo.map_or(0, |f| f.at(f.width as i32 / 2, f.height as i32 / 2).0 as i32);
    running(host(c)).0.ground.colors.insert(frame, v);
    o.int(v);
    Ok(())
}

/// A palette index's red, green and blue, each from 0 to 1.
pub fn rgb(c: C, a: &[Arg], o: &mut Enc) -> Out {
    let k = color_arg(a, 0)? as usize;
    let rgb = running(host(c)).0.ground.palette.as_ref().map_or([0; 3], |p| p.rgb[k]);
    for v in rgb {
        o.float(v as f64 / 255.0);
    }
    Ok(())
}

/// The colours of the nano particles from now on, in turn; their own again without any.
pub fn nano(c: C, a: &[Arg], _: &mut Enc) -> Out {
    let colors = if matches!(a.first(), None | Some(Arg::Nil)) { &[][..] } else { ints(a, 0)? };
    if colors.len() > 7 || colors.iter().any(|v| !(0..=255).contains(v)) {
        return bad("at most 7 colours, palette indices from 0 to 255, are expected");
    }
    let cl = running(host(c)).0;
    cl.nano_turn += 1;
    cl.mods[cl.cur].nano = (!colors.is_empty()).then(|| (cl.nano_turn, colors.to_vec()));
    Ok(())
}

// ---- images

/// A frame of a GAF file, whose pixels are counted before they are decoded.
fn gaf_frame(c: C, path: &[u8], entry: &[u8], frame: i32) -> Out<Option<Arc<files::gaf::GafFrame>>> {
    let Some(bank) = read_bank(c, path)? else { return Ok(None) };
    let Some((n, runs)) = gaf_cost(&bank, entry, frame) else { return Ok(None) };
    spend(c, Cost::Pixels, n.max(runs))?;
    Ok(bank.frame(entry, frame as usize, n as u64).ok())
}

fn image_name(of: usize, slot: usize) -> Vec<u8> {
    format!("@client{of}.{slot}").into_bytes()
}

/// Gives the picture to the display under the slot's name, which a later image of the slot replaces.
fn upload(disp: &mut Display, name: &[u8], w: i32, h: i32, key: u8, pix: Vec<u8>) {
    disp.pictures.insert(name.to_vec(), Pic { w, h, xo: 0, yo: 0, hash: hb(&pix) });
    if let Some(l) = disp.live.as_mut() {
        l.push(LiveOp::Picture { keys: vec![name_field(name)], w, h, xo: 0, yo: 0, transparent: key as i32, pix });
    }
}

fn show(h: &mut Host, slot: usize) {
    let cl = running(h).0;
    let of = cl.cur;
    let Some(Some(i)) = cl.mods[of].images.get_mut(slot) else { return };
    let hidden = |p: usize| i.hidden.get(p).copied().unwrap_or(false);
    let mut used = [false; 256];
    for (_, v) in i.pix.iter().enumerate().filter(|(p, _)| !hidden(*p)) {
        used[*v as usize] = true;
    }
    let free = used.iter().position(|u| !u);
    let key = free.unwrap_or(0) as u8;
    let pix: Vec<u8> = i.pix.iter().enumerate().map(|(p, v)| if hidden(p) { key } else { *v }).collect();
    i.opaque = free.is_none();
    let (w, ht) = (i.w, i.h);
    if let Some(p) = h.present.as_deref_mut() {
        upload(&mut p.disp, &image_name(of, slot), w, ht, key, pix);
    }
}

/// Takes a new image into the running mod's lowest free slot: its handle, or nil past the limits.
fn keep(c: C, i: Option<Image>, o: &mut Enc) -> Out {
    let h = host(c);
    let cl = running(h).0;
    let images = &mut cl.mods[cl.cur].images;
    let (n, pixels) = images.iter().flatten().fold((0, 0), |(n, p), i| (n + 1, p + i.pix.len()));
    let Some(i) = i.filter(|i| n < MAX_IMAGES && pixels + i.pix.len() <= MAX_PIXELS) else {
        o.nil();
        return Ok(());
    };
    let slot = images.iter().position(|s| s.is_none()).unwrap_or(images.len());
    if slot == images.len() {
        images.push(None);
    }
    images[slot] = Some(i);
    show(h, slot);
    o.int(slot as i64 + 1);
    Ok(())
}

fn picture(w: i32, h: i32, pix: Vec<u8>, transparent: Option<u8>) -> Image {
    let hidden = transparent.map_or(Vec::new(), |t| pix.iter().map(|p| *p == t).collect());
    Image { w, h, pix, hidden, transparent, opaque: false, map: None }
}

fn transparent(a: &[Arg], i: usize) -> Out<Option<u8>> {
    match a.get(i) {
        None | Some(Arg::Nil) => Ok(None),
        _ => Ok(Some(color_arg(a, i)? as u8)),
    }
}

/// The running mod's image that argument 1 is the handle of, and its slot.
fn image_of<'a>(c: C<'a, '_>, a: &[Arg]) -> Out<(usize, &'a mut Image)> {
    let k = int(a, 0)? as i64 - 1;
    let h: &'a mut Host = host(c);
    let cl = running(h).0;
    match usize::try_from(k).ok().and_then(|k| Some((k, cl.mods[cl.cur].images.get_mut(k)?.as_mut()?))) {
        Some(found) => Ok(found),
        None => bad("argument 1 is not an image"),
    }
}

fn place(c: C, a: &[Arg], xs: &[i32], ys: &[i32]) -> Out {
    let (k, i) = image_of(c, a)?;
    let (w, h, kind) = (i.w, i.h, if i.opaque { "sprite_opaque" } else { "sprite" });
    let name = name_field(&image_name(running(host(c)).0.cur, k));
    spend(c, Cost::Items, xs.len())?;
    let d = canvas(c)?;
    for (x, y) in xs.iter().zip(ys) {
        let area = inter([*x, *y, x.saturating_add(w), y.saturating_add(h)], d.clip);
        d.add(kind, area, &format!("{name} {x} {y}"), None);
    }
    Ok(())
}

pub fn image(c: C, a: &[Arg], _: &mut Enc) -> Out {
    place(c, a, &[coord(a, 1)?], &[coord(a, 2)?])
}

pub fn images(c: C, a: &[Arg], _: &mut Enc) -> Out {
    let (xs, ys) = (ints(a, 1)?, ints(a, 2)?);
    if xs.len() != ys.len() {
        return bad("the lists are not of one length");
    }
    place(c, a, xs, ys)
}

pub fn image_pcx(c: C, a: &[Arg], o: &mut Enc) -> Out {
    let (path, t) = (text_arg(a, 0)?, transparent(a, 1)?);
    let b = read_file(c, path)?;
    spend(c, Cost::Pixels, b.as_deref().and_then(pcx_cost).unwrap_or(0))?;
    let i = b.and_then(|b| pcx(&b)).map(|(w, h, pix)| picture(w, h, pix, t));
    keep(c, i, o)
}

/// The pixels decoding a PCX file makes, by its header: 0 for one that is too large and so is not decoded.
fn pcx_cost(b: &[u8]) -> Option<usize> {
    let word = |at: usize| Some(u16::from_le_bytes([*b.get(at)?, *b.get(at + 1)?]) as usize);
    let (w, h) = (word(8)?.checked_sub(word(4)?)? + 1, word(10)?.checked_sub(word(6)?)? + 1);
    [w, word(66)?].into_iter().map(|w| w * h).filter(|n| *n <= MAX_PIXELS).max()
}

/// A PCX file's size and pixels. The game reads rows of the image's width, whatever the header's bytes per line; paint programs pad a
/// row to an even length, so a file that has the longer rows is read by them here.
fn pcx(b: &[u8]) -> Option<(i32, i32, Vec<u8>)> {
    use files::pcx::Pcx;
    let word = |at: usize| Some(u16::from_le_bytes([*b.get(at)?, *b.get(at + 1)?]));
    let (left, right, line) = (word(4)?, word(8)?, word(66)?);
    let width = (right.checked_sub(left)? as usize).checked_add(1)?;
    let padded = left.checked_add(line.saturating_sub(1)).filter(|_| line as usize > width).and_then(|last| {
        let mut wide = b.to_vec();
        wide[8..10].copy_from_slice(&last.to_le_bytes());
        Pcx::parse(&wide).ok()
    });
    let p = match padded {
        Some(p) => p,
        None => Pcx::parse(b).ok()?,
    };
    let pix = p.pixels.chunks_exact(p.width as usize).flat_map(|row| &row[..width]).copied().collect();
    Some((width as i32, p.height as i32, pix))
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_pcx_with_padded_rows_is_not_slanted() {
        let file = |width: u8, line: u8, data: &[u8]| {
            let mut b = vec![0u8; 128];
            (b[0], b[1], b[8], b[10], b[66]) = (10, 5, width - 1, 1, line);
            b.extend_from_slice(data);
            b.extend_from_slice(&[0; 768]);
            super::pcx(&b)
        };
        let two_rows = Some((3, 2, vec![1, 2, 3, 4, 5, 6]));
        assert_eq!(file(3, 4, &[1, 2, 3, 0, 4, 5, 6, 0]), two_rows);
        assert_eq!(file(3, 3, &[1, 2, 3, 4, 5, 6]), two_rows);
        // the header names a longer line than the file has
        assert_eq!(file(3, 4, &[1, 2, 3, 4, 5, 6]), two_rows);
        assert_eq!(file(3, 4, &[0xc4, 7, 0xc3, 8, 0]), Some((3, 2, vec![7, 7, 7, 8, 8, 8])));
        assert_eq!(file(3, 4, &[1, 2]), None);
    }

    #[test]
    fn a_pcx_counts_its_pixels_before_it_is_decoded() {
        let header = |width: u16, height: u16, line: u16| {
            let mut b = vec![0u8; 128];
            b[8..10].copy_from_slice(&(width - 1).to_le_bytes());
            b[10..12].copy_from_slice(&(height - 1).to_le_bytes());
            b[66..68].copy_from_slice(&line.to_le_bytes());
            super::pcx_cost(&b)
        };
        assert_eq!((header(3, 2, 4), header(3, 2, 3), header(4096, 4096, 4096)), (Some(8), Some(6), Some(super::MAX_PIXELS)));
        assert_eq!((header(4097, 4096, 4097), super::pcx_cost(&[0; 9])), (None, None));
    }

    #[test]
    fn a_gaf_frame_counts_its_own_pixels() {
        let words = |v: &[u32]| v.iter().flat_map(|w| w.to_le_bytes()).collect::<Vec<u8>>();
        // one entry of two frames
        let mut b = words(&[0x0001_0100, 1, 0, 16, 2, 0]);
        b.extend(b"icons");
        b.resize(56, 0);
        b.extend(words(&[72, 0, 96, 0]));
        let frame = |w: u16, h: u16, data: u32| {
            let mut f = [w.to_le_bytes(), h.to_le_bytes(), [0; 2], [0; 2]].concat();
            f.extend([9, 0, 0, 0]);
            f.extend(words(&[0, data, 0]));
            f
        };
        b.extend(frame(2, 2, 120));
        b.extend(frame(8, 4, 120));
        b.extend((1..=32).collect::<Vec<u8>>());
        let whole = files::gaf::Gaf::parse(&b).unwrap();
        let bank = files::gaf::GafSource::new(b, Default::default()).unwrap();
        for (i, n) in [(0, 4), (1, 32)] {
            assert_eq!(super::gaf_cost(&bank, b"ICONS", i), Some((n, 0)));
            let f = bank.frame("icons", i as usize, n as u64).unwrap();
            assert_eq!(f.plain_pixels(), whole.find("icons").unwrap().frames[i as usize].frame.plain_pixels());
        }
        for (entry, i) in [("icons", 2), ("icons", -1), ("none", 0)] {
            assert_eq!(super::gaf_cost(&bank, entry.as_bytes(), i), None);
        }
    }

    #[test]
    fn a_gaf_frame_counts_its_runs() {
        let mut b: Vec<u8> = [0x0001_0100u32, 1, 0, 16, 1, 0].iter().flat_map(|w| w.to_le_bytes()).collect();
        b.resize(56, 0);
        // a frame of one pixel after 1000 empty skips
        b.extend([64u32, 0, 0x0001_0001, 0, 0x0109, 0, 88, 0].iter().flat_map(|w| w.to_le_bytes()));
        b.extend(1002u16.to_le_bytes());
        b.extend([1; 1000]);
        b.extend([0, 7]);
        let bank = files::gaf::GafSource::new(b, Default::default()).unwrap();
        assert_eq!(super::gaf_cost(&bank, b"", 0), Some((1, 1001)));
    }

    #[test]
    fn a_gaf_that_takes_more_than_it_counts_is_not_read() {
        // frames of 1 by 65535 empty rows, all of one stream
        let file = |frames: u32| {
            let words = |v: &[u32]| v.iter().flat_map(|w| w.to_le_bytes()).collect::<Vec<u8>>();
            let mut b = words(&[0x0001_0100, 1, 0, 16, frames, 0]);
            b.resize(56, 0);
            let heads = 56 + 8 * frames;
            b.extend((0..frames).flat_map(|i| words(&[heads + 24 * i, 0])));
            for _ in 0..frames {
                b.extend(words(&[0xffff_0001, 0, 0x0109, 0, heads + 24 * frames, 0]));
            }
            b.resize(b.len() + 2 * 65535, 0);
            let limits = super::super::bank_limits(b.len() as u64);
            files::gaf::GafSource::new(b, limits).is_ok()
        };
        assert_eq!((file(4), file(100)), (true, false));
    }

    /// A map of 2 by 2 tiles, of which three are of one colour each and the last is a checkerboard.
    fn land(p: &super::Palette) -> super::Land {
        let mut b = vec![0u8; 64];
        let words = |v: &[u32]| v.iter().flat_map(|w| w.to_le_bytes()).collect::<Vec<u8>>();
        let (map, cells, tiles) = (64, 64 + 8, 64 + 8 + 16 * 4);
        let mini = tiles + 4 * 1024;
        b[..40].copy_from_slice(&words(&[0x2000, 4, 4, map, cells, tiles, 4, 0, mini, 0]));
        b[40..44].copy_from_slice(&words(&[mini]));
        b.extend([0u16, 1, 2, 3].iter().flat_map(|t| t.to_le_bytes()));
        // no height and no feature
        b.extend([0, 0xff, 0xff, 0].repeat(16));
        for t in 0..3u8 {
            b.extend([t; 1024]);
        }
        b.extend((0..1024).map(|i| ((i / 32 + i % 32) % 2) as u8 * 3));
        b.extend(words(&[1, 1]));
        b.push(0);
        super::Land::new(files::tnt::Tnt::parse(&b).unwrap(), p)
    }

    #[test]
    fn a_reduced_ground_has_the_means_of_the_whole_one() {
        let colors: Vec<u8> = (0..256u32).flat_map(|i| [(i * 40) as u8, (i * 40) as u8, (i * 40) as u8, 0]).collect();
        let p = super::Palette::new(&colors);
        let land = land(&p);
        // the checkerboard of 0 and 120 is 60, between colour 1 and 2
        let near = p.nearest([60; 3]);
        for (w, each) in [(16, 8), (8, 4), (4, 2), (2, 1)] {
            let got = super::scaled(&land, &p, w, w);
            let want: Vec<u8> = (0..w * w).map(|i| match (i / w / each, i % w / each) {
                (0, x) => x as u8,
                (_, 0) => 2,
                _ => near,
            }).collect();
            assert_eq!(got, want, "{w}");
        }
        // as large as the ground: the pixels themselves
        let whole = super::scaled(&land, &p, 64, 64);
        assert_eq!((whole[0], whole[32], whole[64 * 32], whole[64 * 32 + 32], whole[64 * 32 + 33]), (0, 1, 2, 0, 3));
    }
}

pub fn image_gaf(c: C, a: &[Arg], o: &mut Enc) -> Out {
    let (path, entry, frame) = (text_arg(a, 0)?, text_arg(a, 1)?, int(a, 2)?);
    let i = gaf_frame(c, path, entry, frame)?.and_then(|f| {
        let (w, h) = (f.width as i32, f.height as i32);
        let n = w as usize * h as usize;
        let whole = n > 0 && f.plain_pixels().len() == n && f.plain_transparent().len() == n;
        whole.then(|| Image { hidden: f.plain_transparent().to_vec(), transparent: Some(f.color_key), ..picture(w, h, f.plain_pixels().to_vec(), None) })
    });
    keep(c, i, o)
}

/// The pixels decoding a frame with its parts makes and the runs it walks, by the bank's index: None for a frame it hasn't, and for one that is too large.
fn gaf_cost(b: &files::gaf::GafSource, entry: &[u8], frame: i32) -> Option<(usize, usize)> {
    let f = &b.metadata().find(entry)?.frames.get(usize::try_from(frame).ok()?)?.frame;
    let n = usize::try_from(f.expanded_pixels()).ok().filter(|n| *n > 0 && *n <= MAX_PIXELS)?;
    Some((n, usize::try_from(f.expanded_commands()).unwrap_or(usize::MAX)))
}

fn size_args(a: &[Arg]) -> Out<(i32, i32)> {
    let (w, h) = (int(a, 0)?, int(a, 1)?);
    if w < 1 || h < 1 || w as i64 * h as i64 > MAX_PIXELS as i64 {
        return bad("the image's size is out of range");
    }
    Ok((w, h))
}

pub fn image_pixels(c: C, a: &[Arg], o: &mut Enc) -> Out {
    let ((w, h), pix, t) = (size_args(a)?, text_arg(a, 2)?, transparent(a, 3)?);
    if pix.len() != w as usize * h as usize {
        return bad("the string is not of width times height bytes");
    }
    spend(c, Cost::Pixels, pix.len())?;
    keep(c, Some(picture(w, h, pix.to_vec(), t)), o)
}

pub fn image_recolor(c: C, a: &[Arg], o: &mut Enc) -> Out {
    let (from, to) = (color_arg(a, 1)? as u8, color_arg(a, 2)? as u8);
    let n = image_of(c, a)?.1.pix.len();
    spend(c, Cost::Pixels, n)?;
    let i = image_of(c, a)?.1;
    let (mut pix, mut hidden) = (i.pix.clone(), i.hidden.clone());
    hidden.resize(pix.len(), false);
    for (p, gone) in pix.iter_mut().zip(hidden.iter_mut()) {
        if *p == from && !*gone {
            *p = to;
            *gone = i.transparent == Some(to);
        }
    }
    let new = Image { w: i.w, h: i.h, pix, hidden, transparent: i.transparent, opaque: false, map: None };
    keep(c, Some(new), o)
}

/// Reads what the map's images are made from. At the load, since a frame has no time for it.
pub fn prepare(h: &mut Host) {
    let Some(map) = h.client.as_deref().map(|cl| cl.map.clone()) else { return };
    let palette = file(h, b"palettes\\palette.pal", true).filter(|b| b.len() >= 1024).map(|b| Arc::new(Palette::new(&b)));
    let interface = file(h, b"palettes\\guipal.pal", true).filter(|b| b.len() >= 1024).zip(palette.as_ref()).map(|(b, p)| Arc::new(p.interface(&b)));
    let tnt = file(h, format!("maps\\{map}.tnt").as_bytes(), true).and_then(|b| files::tnt::Tnt::parse(&b).ok());
    let land = palette.as_ref().zip(tnt).map(|(p, t)| Arc::new(Land::new(t, p)));
    if let Some(cl) = h.client.as_deref_mut() {
        (cl.ground.palette, cl.ground.land, cl.ground.interface) = (palette, land, interface);
    }
}

/// The map's flat ground, whole and reduced.
struct Land {
    tnt: files::tnt::Tnt,
    /// Each tile's means over squares of 2, 4 and 8 pixels, row by row.
    reduced: [Vec<[u8; 3]>; 3],
}

impl Land {
    fn new(tnt: files::tnt::Tnt, p: &Palette) -> Land {
        let rgb: Vec<[u8; 3]> = p.rgb.iter().map(|c| c.map(|v| v as u8)).collect();
        let whole: Vec<[u8; 3]> = tnt.tile_graphics().iter().map(|i| rgb.get(*i as usize).copied().unwrap_or_default()).collect();
        let half = halved(&whole, 32);
        let quarter = halved(&half, 16);
        let eighth = halved(&quarter, 8);
        Land { tnt, reduced: [half, quarter, eighth] }
    }
}

/// Tiles of `side` by `side` colours at half that size.
fn halved(tiles: &[[u8; 3]], side: usize) -> Vec<[u8; 3]> {
    let mut out = Vec::with_capacity(tiles.len() / 4);
    for rows in tiles.chunks_exact(2 * side) {
        let (a, b) = rows.split_at(side);
        for (a, b) in a.chunks_exact(2).zip(b.chunks_exact(2)) {
            out.push(std::array::from_fn(|i| ((a[0][i] as u32 + a[1][i] as u32 + b[0][i] as u32 + b[1][i] as u32 + 2) / 4) as u8));
        }
    }
    out
}

/// The ground's picture scaled to w by h: the palette colour nearest the mean of what each pixel covers. The squares it reads are
/// the largest of which a pixel covers two along each axis.
fn scaled(land: &Land, p: &Palette, w: i32, h: i32) -> Vec<u8> {
    let (tw, th) = (land.tnt.tile_map_width as usize, land.tnt.tile_map_height as usize);
    let (w, h) = (w as usize, h as usize);
    let ratio = (32 * tw / w).min(32 * th / h);
    match ratio {
        0..=3 => {
            let gfx = land.tnt.tile_graphics();
            blend(land, p, w, h, 32, |i| gfx.get(i).map_or([0; 3], |c| p.rgb[*c as usize]))
        }
        _ => {
            let level = match ratio {
                4..=7 => 0,
                8..=15 => 1,
                _ => 2,
            };
            let of = &land.reduced[level];
            blend(land, p, w, h, 16 >> level, |i| of.get(i).map_or([0; 3], |c| c.map(i32::from)))
        }
    }
}

/// `scaled` over tiles of `side` by `side` colours, on several threads when there is much to do.
fn blend(land: &Land, p: &Palette, w: usize, h: usize, side: usize, color: impl Fn(usize) -> [i32; 3] + Sync) -> Vec<u8> {
    let (tw, th) = (land.tnt.tile_map_width as usize, land.tnt.tile_map_height as usize);
    let samples = |i: usize, n: usize, size: usize| {
        let (from, to) = (i * size / n, ((i + 1) * size / n).max(i * size / n + 1).min(size));
        (from..to).step_by(((to - from) / 8).max(1))
    };
    let columns: Vec<Vec<usize>> = (0..w).map(|x| samples(x, w, side * tw).collect()).collect();
    let part = |first: usize, out: &mut [u8]| {
        // by colour: 1 with the colour and its nearest index, or 0
        let mut near = vec![0u64; 1 << 14];
        for (y, line) in out.chunks_exact_mut(w).enumerate() {
            let rows: Vec<usize> = samples(first + y, h, side * th).collect();
            for (xs, pixel) in columns.iter().zip(line) {
                let mut sum = [0i32; 3];
                for z in &rows {
                    for x in xs {
                        let tile = land.tnt.tile_indices.get(z / side * tw + x / side).copied().unwrap_or(0) as usize;
                        let rgb = color(side * side * tile + side * (z % side) + x % side);
                        (0..3).for_each(|i| sum[i] += rgb[i]);
                    }
                }
                let mean = sum.map(|v| v / (rows.len() * xs.len()).max(1) as i32);
                let key = 1 << 24 | (mean[0] as u64) << 16 | (mean[1] as u64) << 8 | mean[2] as u64;
                let slot = &mut near[(key.wrapping_mul(0x9e37_79b9_7f4a_7c15) >> 50) as usize];
                if *slot >> 8 != key {
                    *slot = key << 8 | p.nearest(mean) as u64;
                }
                *pixel = *slot as u8;
            }
        }
    };
    let mut out = vec![0u8; w * h];
    let threads = if w * h < 65536 { 1 } else { std::thread::available_parallelism().map_or(1, |n| n.get().min(8)) };
    let lines = h.div_ceil(threads);
    std::thread::scope(|s| {
        for (i, chunk) in out.chunks_mut(w * lines).enumerate() {
            if threads == 1 {
                part(0, chunk);
            } else {
                s.spawn(move || part(i * lines, chunk));
            }
        }
    });
    out
}

fn fogged(h: &Host, p: &Palette, colors: &[u8], w: i32, ht: i32) -> Vec<u8> {
    let (g, gw, gh) = sight_grid(&h.mem);
    let (mw, md) = map_size(&h.mem);
    let cell = |i: i32, n: i32, cells: i32, max: usize| (((i as i64 * cells as i64 * 16 / n as i64) >> 5) as usize).min(max.saturating_sub(1));
    let columns: Vec<usize> = (0..w).map(|x| cell(x, w, mw, gw)).collect();
    let mut out = Vec::with_capacity(colors.len());
    for (y, row) in colors.chunks_exact(w as usize).enumerate() {
        let from = cell(y as i32, ht, md, gh) * gw;
        out.extend(row.iter().zip(&columns).map(|(v, x)| match g.get(from + x) {
            Some(2) => *v,
            Some(1) => p.gray[*v as usize],
            _ => 0,
        }));
    }
    out
}

pub fn image_map(c: C, a: &[Arg], o: &mut Enc) -> Out {
    let ((w, ht), fog) = (size_args(a)?, flag(a, 2));
    spend(c, Cost::Pixels, w as usize * ht as usize)?;
    let h = host(c);
    let g = &running(h).0.ground;
    let made = g.palette.clone().zip(g.land.clone()).map(|(p, land)| {
        let colors = scaled(&land, &p, w, ht);
        if fog {
            Image { map: Some(Arc::new(colors.clone())), ..picture(w, ht, fogged(h, &p, &colors, w, ht), None) }
        } else {
            picture(w, ht, colors, None)
        }
    });
    keep(c, made, o)
}

pub fn image_refresh(c: C, a: &[Arg], _: &mut Enc) -> Out {
    let (k, i) = image_of(c, a)?;
    let (w, ht, map) = (i.w, i.h, i.map.clone());
    spend(c, Cost::Pixels, w as usize * ht as usize)?;
    let h = host(c);
    let Some((colors, p)) = map.zip(running(h).0.ground.palette.clone()) else { return Ok(()) };
    let pix = fogged(h, &p, &colors, w, ht);
    let i = image_of(c, a)?.1;
    if i.pix != pix {
        i.pix = pix;
        show(host(c), k);
    }
    Ok(())
}

pub fn image_size(c: C, a: &[Arg], o: &mut Enc) -> Out {
    let i = image_of(c, a)?.1;
    o.int(i.w).int(i.h);
    Ok(())
}

pub fn image_free(c: C, a: &[Arg], _: &mut Enc) -> Out {
    let k = image_of(c, a)?.0;
    let h = host(c);
    let cl = running(h).0;
    let of = cl.cur;
    cl.mods[of].images[k] = None;
    drop_picture(h, of, k);
    Ok(())
}

fn drop_picture(h: &mut Host, of: usize, slot: usize) {
    if let Some(p) = h.present.as_deref_mut() {
        let name = image_name(of, slot);
        // the window keeps a picture by its name for good, so its pixels are replaced
        upload(&mut p.disp, &name, 1, 1, 0, vec![0]);
        p.disp.pictures.remove(&name);
    }
}

/// Frees every image of a mod.
pub fn free_all(h: &mut Host, of: usize) {
    let images = h.client.as_deref_mut().and_then(|cl| cl.mods.get_mut(of)).map(|m| std::mem::take(&mut m.images)).unwrap_or_default();
    for (slot, _) in images.iter().enumerate().filter(|(_, i)| i.is_some()) {
        drop_picture(h, of, slot);
    }
}
