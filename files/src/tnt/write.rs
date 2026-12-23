// Ported from Nanolathe (https://github.com/nanolathe-gg/nanolathe), formats/tnt_write.go, commit 9e8daaf1bc9429d55157a7f5abf2a1e35ecd5e46.
// Copyright (c) 2026 Daniel G. Taylor and Nanolathe contributors. MIT License; see files/LICENSE-nanolathe.

//! TNT encoder, for the tests' fixtures and the feature `write`.

#![allow(
    clippy::indexing_slicing,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic
)]

fn put32(b: &mut [u8], at: usize, v: u32) {
    b[at..at + 4].copy_from_slice(&v.to_le_bytes());
}

/// Port of `TNTWrite`: a canonical (0x2000) terrain file to encode.
#[derive(Default)]
pub struct TntWrite {
    pub width: usize,
    pub height: usize,
    pub sea_level: u8,
    pub tile_indices: Vec<u16>,
    pub heights: Vec<u8>,
    pub features: Vec<u16>,
    pub tile_graphics: Vec<u8>,
    pub feature_names: Vec<&'static str>,
    pub minimap_width: usize,
    pub minimap_height: usize,
    pub minimap: Vec<u8>,
}

/// Port of `EncodeTNT`, a writer.
pub fn encode_tnt(t: &TntWrite) -> Result<Vec<u8>, String> {
    let cells = t.width * t.height;
    if t.width == 0 || t.height == 0 || !t.width.is_multiple_of(2) || !t.height.is_multiple_of(2) {
        return Err(format!(
            "{}x{} cells, expected positive even dimensions",
            t.width, t.height
        ));
    }
    if t.tile_indices.len() != (t.width / 2) * (t.height / 2) {
        return Err("wrong tile index count".into());
    }
    if t.heights.len() != cells || t.features.len() != cells {
        return Err("wrong heights or feature words count".into());
    }
    if !t.tile_graphics.len().is_multiple_of(1024) || t.tile_graphics.is_empty() {
        return Err("expected whole 32x32 tiles".into());
    }
    if t.minimap.len() != t.minimap_width * t.minimap_height {
        return Err("minimap size mismatch".into());
    }
    let tiles = t.tile_graphics.len() / 1024;
    if t.tile_indices.iter().any(|&v| usize::from(v) >= tiles) {
        return Err("tile index past the tiles".into());
    }
    if t.features
        .iter()
        .any(|&f| f < 0xFFFB && usize::from(f) >= t.feature_names.len())
    {
        return Err("feature index past the records".into());
    }
    if t.feature_names
        .iter()
        .any(|n| n.is_empty() || n.len() >= 128)
    {
        return Err("feature name must be 1..127 bytes".into());
    }
    let map_data = 0x40;
    let map_attr = map_data + 2 * t.tile_indices.len();
    let tile_gfx = map_attr + 4 * t.heights.len();
    let tile_anims = tile_gfx + t.tile_graphics.len();
    let mini_map = tile_anims + 132 * t.feature_names.len();
    let mut size = mini_map;
    if !t.minimap.is_empty() {
        size += 8 + t.minimap.len();
    }
    let mut out = vec![0u8; size];
    put32(&mut out, 0x00, 0x2000);
    put32(&mut out, 0x04, t.width as u32);
    put32(&mut out, 0x08, t.height as u32);
    put32(&mut out, 0x0C, map_data as u32);
    put32(&mut out, 0x10, map_attr as u32);
    put32(&mut out, 0x14, tile_gfx as u32);
    put32(&mut out, 0x18, tiles as u32);
    put32(&mut out, 0x1C, t.feature_names.len() as u32);
    put32(&mut out, 0x20, tile_anims as u32);
    put32(&mut out, 0x24, u32::from(t.sea_level));
    if !t.minimap.is_empty() {
        put32(&mut out, 0x28, mini_map as u32);
        put32(&mut out, 0x2C, 1);
    }
    for (i, v) in t.tile_indices.iter().enumerate() {
        out[map_data + 2 * i..map_data + 2 * i + 2].copy_from_slice(&v.to_le_bytes());
    }
    for (i, h) in t.heights.iter().enumerate() {
        let at = map_attr + 4 * i;
        out[at] = *h;
        out[at + 1..at + 3].copy_from_slice(&t.features[i].to_le_bytes()); // unaligned
    }
    out[tile_gfx..tile_gfx + t.tile_graphics.len()].copy_from_slice(&t.tile_graphics);
    for (i, name) in t.feature_names.iter().enumerate() {
        let at = tile_anims + 132 * i;
        put32(&mut out, at, i as u32);
        out[at + 4..at + 4 + name.len()].copy_from_slice(name.as_bytes());
    }
    if !t.minimap.is_empty() {
        put32(&mut out, mini_map, t.minimap_width as u32);
        put32(&mut out, mini_map + 4, t.minimap_height as u32);
        out[mini_map + 8..].copy_from_slice(&t.minimap);
    }
    Ok(out)
}
