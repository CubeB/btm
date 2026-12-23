//! Models, sprites, palettes, a font and a picture: plain shapes.

use crate::screens::letter;
use crate::script::PIECES;
use files::three_do::{ThreeDo, ThreeDoObject, ThreeDoPrimitive, ThreeDoVertex};
use files::write::{encode_gaf, encode_three_do, GafWriteEntry, GafWriteFrame, GAF_COLOR_KEY};

/// One unit of the world in a model's numbers.
const ONE: i32 = 65536;

/// A box from the ground up, `half` units to each side: its corners and its six faces, the one on the ground first. A face shows on the
/// side its corners run clockwise.
fn cube(half: i32, height: i32) -> (Vec<ThreeDoVertex>, Vec<ThreeDoPrimitive>) {
    let (h, top) = (half * ONE, height * ONE);
    let corners = [(-h, -h), (h, -h), (h, h), (-h, h)];
    let vertices = [0, top].iter().flat_map(|y| corners.map(|(x, z)| ThreeDoVertex { x, y: *y, z })).collect();
    let faces = [[0, 1, 2, 3], [7, 6, 5, 4], [4, 5, 1, 0], [5, 6, 2, 1], [6, 7, 3, 2], [7, 4, 0, 3]];
    let primitives = (60..).step_by(12).zip(faces).map(|(color, f)| face(color, f.to_vec())).collect();
    (vertices, primitives)
}

fn face(color_index: u32, vertex_indices: Vec<u16>) -> ThreeDoPrimitive {
    ThreeDoPrimitive { color_index, vertex_indices, is_colored: 1, ..Default::default() }
}

/// A model with the pieces of `script::PIECES`: a box, a turret on it with a barrel and the flare at its end, and the pad, outside the
/// box, where a factory puts what it builds.
pub fn model(half: i32, height: i32) -> Vec<u8> {
    let turret = (half / 3).max(1);
    let point = || (vec![ThreeDoVertex::default()], vec![face(1, vec![0])]);
    let shapes = [cube(half, height), cube(turret, turret), cube(1, 1), point(), point()];
    // forward is -z: a muzzle behind its turret would shoot into the ground
    let places = [(0, 0), (height, 0), (turret, -turret), (0, -3), (0, half + 48)];
    // the parent, the first child and the next sibling of each piece
    let links = [(-1, 1, -1), (0, 2, 4), (1, 3, -1), (2, -1, -1), (0, -1, -1)];
    let mut objects = Vec::new();
    for (i, (vertices, primitives)) in shapes.into_iter().enumerate() {
        let ((y, z), (parent, first_child, next_sibling)) = (places[i], links[i]);
        objects.push(ThreeDoObject {
            // the face on the ground, which gives the unit its height there
            selection: if i == 0 { 0 } else { -1 },
            translation: [0, y * ONE, z * ONE],
            name: PIECES[i].as_bytes().to_vec(),
            vertices,
            primitives,
            parent,
            first_child,
            next_sibling,
            ..Default::default()
        });
    }
    encode_three_do(&ThreeDo { objects, ..Default::default() }).expect("the model")
}

/// A disc of the diameter `2 * r + 1` about its middle, transparent around it.
fn disc(r: i32, color: impl Fn(i32, i32) -> u8) -> GafWriteFrame {
    let side = 2 * r + 1;
    let cells = || (0..side * side).map(|i| (i % side - r, i / side - r));
    let outside = |(x, y): (i32, i32)| x * x + y * y > r * r + r;
    GafWriteFrame {
        width: side as u16,
        height: side as u16,
        x_offset: r as i16,
        y_offset: r as i16,
        duration: 2,
        pixels: cells().map(|(x, y)| if outside((x, y)) { 0 } else { color(x, y) }).collect(),
        transparent: Some(cells().map(outside).collect()),
        ..Default::default()
    }
}

pub fn gaf(entries: Vec<(&str, Vec<GafWriteFrame>)>) -> Vec<u8> {
    let entries: Vec<GafWriteEntry> = entries.into_iter().map(|(name, frames)| GafWriteEntry { name: name.into(), loop_: false, frames }).collect();
    encode_gaf(&entries).expect("the sprites")
}

pub fn add(out: &mut Vec<(String, Vec<u8>)>) {
    out.push(("objects3d/madewreck.3do".into(), model(8, 4)));
    let shaded = |x: i32, y: i32| (120 + (x + 2 * y).rem_euclid(40)) as u8;
    let boom = |r: i32| (1..=4).map(|k| disc(r * k / 4, shaded)).collect::<Vec<_>>();
    out.push(("anims/madefx.gaf".into(), gaf(vec![("madeboom", boom(16))])));
    out.push(("anims/madeland.gaf".into(), gaf(vec![("tree", vec![disc(10, shaded)]), ("rock", vec![disc(14, shaded)])])));
    // the sequences the core looks up by name (core/src/play/gaf_tables.rs)
    let names = ["H2oBoom2", "lavasplash", "flamestream", "Explosion", "Explode2", "Explode3", "Explode4", "Explode5", "Nuke1"];
    out.push(("anims/fx.gaf".into(), gaf(names.iter().map(|n| (*n, boom(20))).collect())));
    // the sight masks (specs/engine-play.md, "The sight masks"): ten discs of the radii 5 to 14,
    // clear outside. The module reads the pixels as they are stored, so they can't be packed
    let mask = |r: i32| {
        let mut m = disc(r, |_, _| 1);
        for (p, clear) in m.pixels.iter_mut().zip(m.transparent.take().unwrap_or_default()) {
            if clear {
                *p = GAF_COLOR_KEY;
            }
        }
        GafWriteFrame { keyed: true, duration: 1, ..m }
    };
    out.push(("anims/vismasks.gaf".into(), gaf(vec![("vismask", (5..15).map(mask).collect())])));
    let palette: Vec<u8> = (0..=255u8).flat_map(|i| [i, i.wrapping_mul(3), 255 - i, 0]).collect();
    for name in ["palette", "guipal"] {
        out.push((format!("palettes/{name}.pal"), palette.clone()));
    }
    for name in ["console", "comix"] {
        out.push((format!("fonts/{name}.fnt"), font()));
    }
}

/// A font of the letters of `screens`, 4 by 10 pixels.
fn font() -> Vec<u8> {
    const FIRST: u8 = 32;
    let mut out = vec![10, 0, 4, FIRST];
    let mut glyphs = Vec::new();
    let table = 4 + 2 * (256 - usize::from(FIRST));
    for c in FIRST..=255 {
        out.extend(((table + glyphs.len()) as u16).to_le_bytes());
        glyphs.push(4);
        glyphs.extend(letter(c, 1).chunks(8).map(|bits| bits.iter().fold(0, |all, set| all << 1 | u8::from(*set))));
    }
    out.extend(glyphs);
    out
}

/// A PCX picture of level stripes, each row in runs of one color.
pub fn picture(width: u16, height: u16) -> Vec<u8> {
    let mut out = vec![0; 128];
    out[..4].copy_from_slice(&[10, 5, 1, 8]);
    out[8..10].copy_from_slice(&(width - 1).to_le_bytes());
    out[10..12].copy_from_slice(&(height - 1).to_le_bytes());
    out[65] = 1;
    out[66..68].copy_from_slice(&width.to_le_bytes());
    for y in 0..height {
        let mut left = width;
        while left > 0 {
            let run = left.min(63);
            out.extend([0xc0 | run as u8, 16 + (y / 16 % 2) as u8]);
            left -= run;
        }
    }
    out.push(12);
    out.extend((0..=255u8).flat_map(|i| [i, i.wrapping_mul(3), 255 - i]));
    out
}
