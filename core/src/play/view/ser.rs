//! The serialisation S of a filled `PlayerView` and its hash (docs/view.md, "The recorded view"; docs/trace-format.md, sections 3 and 6).
use super::layout::{self as lay, PlayerView as PV};
use super::tables::Tables;

const OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
const PRIME: u64 = 0x0000_0100_0000_01b3;

/// The trace hash of one run of bytes fed in pieces: 8-byte little-endian words while at least 8 bytes remain, then the byte step.
pub struct RunHash {
    h: u64,
    carry: [u8; 8],
    n: usize,
}

impl RunHash {
    pub fn new() -> RunHash {
        RunHash { h: OFFSET, carry: [0; 8], n: 0 }
    }
    #[inline]
    fn word(&mut self, w: u64) {
        self.h = (self.h ^ w).wrapping_mul(PRIME);
    }
    pub fn feed(&mut self, mut d: &[u8]) {
        if self.n > 0 {
            let take = (8 - self.n).min(d.len());
            self.carry[self.n..self.n + take].copy_from_slice(&d[..take]);
            self.n += take;
            d = &d[take..];
            if self.n < 8 {
                return;
            }
            let w = u64::from_le_bytes(self.carry);
            self.word(w);
            self.n = 0;
        }
        let mut it = d.chunks_exact(8);
        let mut h = self.h;
        for c in &mut it {
            h = (h ^ u64::from_le_bytes(c.try_into().unwrap())).wrapping_mul(PRIME);
        }
        self.h = h;
        let rest = it.remainder();
        self.carry[..rest.len()].copy_from_slice(rest);
        self.n = rest.len();
    }
    pub fn finish(mut self) -> u64 {
        for i in 0..self.n {
            self.h = (self.h ^ self.carry[i] as u64).wrapping_mul(PRIME);
        }
        self.h
    }
}

fn rd32(v: &[u8], o: usize) -> usize {
    match v.get(o..o + 4) {
        Some(s) => u32::from_le_bytes(s.try_into().unwrap()) as usize,
        None => 0,
    }
}

/// Calls `f` with each part of S, in order, taken from the view region `v` (offset 0 is `PlayerView` offset 0). A part beyond the region
/// is left out (a short region is a test's). The tables that grow with the unit limit are taken from where the view's record says they are.
pub fn parts(v: &[u8], mut f: impl FnMut(&[u8])) {
    let t = Tables::of_view(v);
    let mut put = |a: usize, n: usize| {
        if let Some(s) = v.get(a..a + n) {
            f(s)
        }
    };
    put(0, PV::players);
    put(PV::players, PV::players_N * lay::ViewPlayer::SIZE);
    let cnt = |field: usize, cap: usize| rd32(v, field).min(cap);
    put(t.units, cnt(PV::unitCount, t.units_n) * lay::ViewUnit::SIZE);
    put(t.pieces, cnt(PV::pieceCount, t.pieces_n) * lay::ViewPiece::SIZE);
    put(t.orders, cnt(PV::orderCount, t.orders_n) * lay::ViewOrder::SIZE);
    put(t.blips, cnt(PV::blipCount, t.units_n) * lay::ViewBlip::SIZE);
    put(PV::features, cnt(PV::featureCount, PV::features_N) * lay::ViewFeature::SIZE);
    put(PV::projectiles, cnt(PV::projectileCount, PV::projectiles_N) * lay::ViewProjectile::SIZE);
    put(PV::debris, cnt(PV::debrisCount, PV::debris_N) * lay::ViewDebris::SIZE);
    put(PV::explodedPieces, cnt(PV::explodedPieceCount, PV::explodedPieces_N) * lay::ViewExplodedPiece::SIZE);
    put(PV::debrisVertices, cnt(PV::debrisVertexCount, PV::debrisVertices_N) * lay::ViewDebrisVertex::SIZE);
    put(PV::debrisFaces, cnt(PV::debrisFaceCount, PV::debrisFaces_N) * lay::ViewDebrisFace::SIZE);
    put(PV::debrisIndices, cnt(PV::debrisIndexCount, PV::debrisIndices_N) * 2);
    put(PV::textures, cnt(PV::textureCount, PV::textures_N) * lay::ViewTexture::SIZE);
    put(PV::messages, cnt(PV::messageCount, PV::messages_N) * lay::ViewMessage::SIZE);
    let grid = rd32(v, PV::gridWidth).wrapping_mul(rd32(v, PV::gridHeight)).min(PV::sight_N);
    put(PV::sight, grid);
    put(PV::baseWidth, PV::unitsMore - PV::baseWidth);
    let units = cnt(PV::unitCount, t.units_n);
    put(t.units_more, units * lay::ViewUnitMore::SIZE);
    put(t.order_flags, cnt(PV::orderCount, t.orders_n) * 4);
    put(PV::cells, rd32(v, PV::cellCount).min(PV::cells_N) * 2);
    put(PV::chatNames, PV::SIZE - PV::chatNames);
}

/// S as bytes (a test's and a file dump's; `view_row_hash` does not build it).
pub fn serialise(v: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    parts(v, |p| out.extend_from_slice(p));
    out
}

/// The hash of the serialisation of the `PlayerView` held in the view region `v`.
pub fn hash_region(v: &[u8]) -> u64 {
    let mut h = RunHash::new();
    parts(v, |p| h.feed(p));
    h.finish()
}
