//! The readings of the four formats the gate compares, as JSON.

use crate::cob;
use crate::gaf::{Gaf, GafFrame};
use crate::tdf::{fixed_from_authored, parse_tdf_float, parse_tdf_integer, Document, Section};
use crate::three_do::{ThreeDo, ThreeDoObject, ThreeDoPrimitive, ThreeDoVertex};

use super::json::Json;

fn int(value: i64) -> Json {
    Json::Int(value)
}

fn int32(value: i32) -> Json {
    Json::Int(i64::from(value))
}

/// A name, or `null` when there is none.
fn optional_name(name: &[u8]) -> Json {
    if name.is_empty() {
        Json::Null
    } else {
        Json::bytes(name)
    }
}

/// The TDF reading: the root section, named `root`, with its fields and records.
/// `None` when the file cannot be parsed.
pub(super) fn tdf(data: &[u8]) -> Option<Json> {
    let document = Document::parse(data).ok()?;
    Some(tdf_section(document.root(), b"root"))
}

fn tdf_section(section: &Section, name: &[u8]) -> Json {
    let fields = section
        .resolved_assignments()
        .map(|field| tdf_field(section, &field.original_key, &field.key, &field.value))
        .collect();
    let records = section
        .sections()
        .map(|child| tdf_section(child, child.original_name()))
        .collect();
    Json::Object(vec![
        ("name", Json::bytes(name)),
        ("fields", Json::List(fields)),
        ("records", Json::List(records)),
    ])
}

/// One field: its name, the value stored with it, the value a lookup of the name
/// returns, and that value as an integer, as 16.16 fixed point and as a double.
fn tdf_field(section: &Section, name: &[u8], key: &[u8], stored: &[u8]) -> Json {
    let looked_up = section.first_value(key).unwrap_or(stored);
    let double = parse_tdf_float(looked_up);
    Json::List(vec![
        Json::bytes(name),
        Json::bytes(stored),
        Json::bytes(looked_up),
        int32(parse_tdf_integer(looked_up)),
        int32(fixed_from_authored(double)),
        Json::str(&format!("{:016x}", double.to_bits())),
    ])
}

/// The COB reading, `None` when a table lies outside the file.
pub(super) fn cob(data: &[u8]) -> Option<Json> {
    let file = cob::read_file(data).ok()?;
    let scripts = file
        .scripts
        .iter()
        .map(|(name, start)| Json::List(vec![Json::bytes(name), int32(*start)]))
        .collect();
    let pieces = file.pieces.iter().map(|piece| Json::bytes(piece)).collect();
    let pairs = file
        .pairs
        .iter()
        .map(|(first, second)| Json::List(vec![int32(*first), int32(*second)]))
        .collect();
    let code = file.code.iter().map(|word| int32(*word)).collect();
    Some(Json::Object(vec![
        ("version", int32(file.version)),
        ("scripts", Json::List(scripts)),
        ("pieces", Json::List(pieces)),
        ("statics", int32(file.statics)),
        ("pairs", Json::List(pairs)),
        ("code", Json::List(code)),
    ]))
}

/// The GAF reading, `None` when the file cannot be decoded.
pub(super) fn gaf(data: &[u8]) -> Option<Json> {
    let gaf = Gaf::parse(data).ok()?;
    let entries = gaf
        .entries
        .iter()
        .map(|entry| {
            let frames = entry
                .frames
                .iter()
                .map(|slot| gaf_frame(&slot.frame, Some(slot.value)))
                .collect();
            Json::Object(vec![
                ("name", Json::bytes(&entry.name)),
                ("loop", int(i64::from(entry.unknown1 & 0xff))),
                ("frames", Json::List(frames)),
            ])
        })
        .collect();
    Some(Json::List(entries))
}

/// A frame: a top-level one has the low 16 bits of its duration word, and one with
/// subframes holds them where another holds its pixels.
fn gaf_frame(frame: &GafFrame, duration: Option<u32>) -> Json {
    let mut fields = vec![
        ("width", int(i64::from(frame.width))),
        ("height", int(i64::from(frame.height))),
        ("x", int(i64::from(frame.x_offset))),
        ("y", int(i64::from(frame.y_offset))),
        ("transparent", int(i64::from(frame.color_key))),
        ("compressed", int(i64::from(frame.compressed))),
        ("blend", int(i64::from(frame.alternate_blitter))),
    ];
    if let Some(duration) = duration {
        fields.push(("duration", int(i64::from(duration & 0xffff))));
    }
    if frame.subframe_count == 0 {
        fields.push(("pixels", Json::List(gaf_rows(frame))));
    } else {
        let subframes = frame
            .subframes
            .iter()
            .map(|sub| gaf_frame(sub, None))
            .collect();
        fields.push(("frames", Json::List(subframes)));
    }
    Json::Object(fields)
}

/// The rows of a frame, top first: a pixel a compressed row leaves transparent is
/// `null`, and every byte of a raw frame is a pixel.
fn gaf_rows(frame: &GafFrame) -> Vec<Json> {
    let width = usize::from(frame.width).max(1);
    let rows = frame.pixels.chunks(width);
    let gaps = frame.transparent.chunks(width);
    rows.zip(gaps)
        .map(|(row, gap)| {
            let pixels = row.iter().zip(gap).map(|(&pixel, &clear)| {
                if clear && frame.compressed != 0 {
                    Json::Null
                } else {
                    int(i64::from(pixel))
                }
            });
            Json::List(pixels.collect())
        })
        .collect()
}

/// The 3DO reading, `None` when the model cannot be decoded.
pub(super) fn three_do(data: &[u8]) -> Option<Json> {
    let model = ThreeDo::parse_game(data).ok()?;
    Some(piece_chain(&model, model.root))
}

/// The piece at index `first` and its siblings, in order.
fn piece_chain(model: &ThreeDo, first: i32) -> Json {
    let mut pieces = Vec::new();
    let mut at = first;
    while let Some(object) = usize::try_from(at).ok().and_then(|i| model.objects.get(i)) {
        pieces.push(piece(model, object));
        at = object.next_sibling;
    }
    Json::List(pieces)
}

fn piece(model: &ThreeDo, object: &ThreeDoObject) -> Json {
    let (selection, primitives) = object.game_order();
    let offset = object.translation.iter().map(|&v| int32(v)).collect();
    let vertices = object.vertices.iter().map(vertex).collect();
    let primitives = primitives.iter().map(primitive).collect();
    Json::Object(vec![
        ("name", optional_name(&object.name)),
        ("offset", Json::List(offset)),
        ("vertices", Json::List(vertices)),
        ("selection", int32(selection)),
        ("primitives", Json::List(primitives)),
        ("children", piece_chain(model, object.first_child)),
    ])
}

fn vertex(vertex: &ThreeDoVertex) -> Json {
    Json::List(vec![int32(vertex.x), int32(vertex.y), int32(vertex.z)])
}

fn primitive(primitive: &ThreeDoPrimitive) -> Json {
    let indices = primitive
        .vertex_indices
        .iter()
        .map(|&index| int(i64::from(index)))
        .collect();
    Json::Object(vec![
        ("colour", int(i64::from(primitive.color_index))),
        ("vertices", Json::List(indices)),
        ("texture", optional_name(&primitive.texture_name)),
    ])
}
