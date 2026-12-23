//! Where the view's six tables that grow with the match's unit limit are, and how many rows each holds (`specs/engine-play.md`, 4.14).
//!
//! With a limit of `STOCK_LIMIT` or below they are the `PlayerView`'s own arrays, at the kit's offsets. Above it they are in the tail of the
//! second region (`LOAD_MORE_BASE`), sized from the limit; the rest of the `PlayerView` stays where it is.
//! Above `DEFAULT_LIMIT` the radar arena and the sim event queue have areas there too, before the tables: the stock ones are sized for the
//! 2,500 units of the default limit. A frame's input arrays have one at any limit, for when they pass the scratch area.
//! Every offset is from `VIEW_BASE`. A record after the `PlayerView`, zero in a stock match, tells the presentation module where they are.
use super::layout::{self as lay, PlayerView as PV};
use crate::engine::QUEUE_RECORDS;
use crate::play::host::{LOAD_MORE_BASE, LOAD_MORE_SIZE, VIEW_BASE};

/// The header of the queue and of the arena.
const HEADER: u32 = 16;

/// The limit of a match that names none.
pub const DEFAULT_LIMIT: u32 = 250;
pub const MIN_LIMIT: u32 = 20;
/// The highest limit the kit's `PlayerView` holds: ten players' units and the unused slot 0.
pub const STOCK_LIMIT: u32 = 500;
/// The highest limit of a match: ten players' unit numbers stay below 32,768, since a weapon slot's target is a signed 16-bit number and a
/// view cell's unit number has 15 bits.
pub const MAX_LIMIT: u32 = 3200;
const _: () = assert!(MAX_LIMIT * 10 + 1 < 0x7fff);

/// The record after the `PlayerView`: the mark, the row counts of units, pieces and orders, then the six offsets in the order of `Tables`.
pub const RECORD: usize = PV::SIZE;
pub const MARK: u32 = 0x4c42_5456; // "VTBL"
pub const RECORD_WORDS: usize = 10;

/// The room for a frame's input arrays when they pass the scratch area: up to 5 ticks, each with a radar snapshot of 48 bytes a unit, 16 bytes
/// for the pose of each and the radar's cells.
pub const FRAME_BYTES: u32 = 32 << 20;
/// The radar arena with its header: the captures between two drains of the events.
pub const ARENA_BYTES: u32 = 16 << 20;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tables {
    pub units_n: usize,
    pub pieces_n: usize,
    pub orders_n: usize,
    pub units: usize,
    pub pieces: usize,
    pub orders: usize,
    pub blips: usize,
    pub units_more: usize,
    pub order_flags: usize,
}

pub const STOCK: Tables = Tables {
    units_n: PV::units_N,
    pieces_n: PV::pieces_N,
    orders_n: PV::orders_N,
    units: PV::units,
    pieces: PV::pieces,
    orders: PV::orders,
    blips: PV::blips,
    units_more: PV::unitsMore,
    order_flags: PV::orderFlags,
};

fn counts(limit: u32) -> (usize, usize, usize) {
    let units = limit as usize * 10 + 1;
    // the kit's proportions
    let of = |n: usize| (n * units).div_ceil(PV::units_N);
    (units, of(PV::pieces_N), of(PV::orders_N))
}

/// The bytes of the six tables, in the order they lie.
fn sizes(limit: u32) -> [usize; 6] {
    let (u, p, o) = counts(limit);
    [u * lay::ViewUnit::SIZE, p * lay::ViewPiece::SIZE, o * lay::ViewOrder::SIZE, u * lay::ViewBlip::SIZE, u * lay::ViewUnitMore::SIZE, o * 4].map(|n| (n + 7) & !7)
}

/// The records of the sim event queue: the stock 4,096, or above the default limit at least 65,536 and four for each unit, since one phase can
/// say something of every unit (the match's removal kills them all).
fn event_queue(limit: u32) -> u32 {
    if limit <= DEFAULT_LIMIT {
        QUEUE_RECORDS
    } else {
        (limit * 10 * 4).next_power_of_two().max(65536)
    }
}

/// The bytes of the event queue's area: its header and its records.
fn queue_bytes(limit: u32) -> u32 {
    HEADER + 32 * event_queue(limit)
}

/// Where the areas of a match of this limit start in the second region: the frame area, the radar arena, the event queue, then the tables.
/// The region's end for a limit that needs none.
pub fn far_base(limit: u32) -> u32 {
    let end = LOAD_MORE_BASE + LOAD_MORE_SIZE;
    if limit <= DEFAULT_LIMIT {
        return end;
    }
    let tables = if limit <= STOCK_LIMIT { 0 } else { sizes(limit.min(MAX_LIMIT)).iter().sum::<usize>() as u32 };
    (end - FRAME_BYTES - ARENA_BYTES - queue_bytes(limit.min(MAX_LIMIT)) - tables) & !0xffff
}

/// Where a frame's input arrays go when they pass the scratch area, in a match whose areas start at `far_base`: the first of those areas, or
/// the end of the region in a match that has none.
pub fn frame_area(far_base: u32) -> u32 {
    far_base.min(LOAD_MORE_BASE + LOAD_MORE_SIZE - FRAME_BYTES)
}

/// The radar arena of a match of this limit: its header's address and the bytes after the header; None for the stock one in the sim block.
pub fn arena(limit: u32) -> Option<(u32, u32)> {
    (limit > DEFAULT_LIMIT).then(|| (far_base(limit) + FRAME_BYTES, ARENA_BYTES - HEADER))
}

/// The sim event queue of a match of this limit: its header's address and its records; None for the stock one in the sim block.
pub fn queue(limit: u32) -> Option<(u32, u32)> {
    (limit > DEFAULT_LIMIT).then(|| (far_base(limit) + FRAME_BYTES + ARENA_BYTES, event_queue(limit)))
}

fn tables_at(limit: u32) -> usize {
    (far_base(limit) + FRAME_BYTES + ARENA_BYTES + queue_bytes(limit) - VIEW_BASE) as usize
}

impl Tables {
    pub fn of_limit(limit: u32) -> Tables {
        if limit <= STOCK_LIMIT {
            return STOCK;
        }
        let limit = limit.min(MAX_LIMIT);
        let (units_n, pieces_n, orders_n) = counts(limit);
        let mut at = tables_at(limit);
        let [units, pieces, orders, blips, units_more, order_flags] = sizes(limit).map(|n| {
            let a = at;
            at += n;
            a
        });
        Tables { units_n, pieces_n, orders_n, units, pieces, orders, blips, units_more, order_flags }
    }

    /// The record's words: all 0 for the stock tables.
    pub fn record(&self) -> [u32; RECORD_WORDS] {
        if *self == STOCK {
            return [0; RECORD_WORDS];
        }
        let w = |n: usize| n as u32;
        [MARK, w(self.units_n), w(self.pieces_n), w(self.orders_n), w(self.units), w(self.pieces), w(self.orders), w(self.blips), w(self.units_more), w(self.order_flags)]
    }

    /// The tables of the view at the start of `v`, by its record.
    pub fn of_view(v: &[u8]) -> Tables {
        v.get(RECORD..RECORD + 4 * RECORD_WORDS).map_or(STOCK, Tables::of_record)
    }

    /// The tables a record's bytes say, the stock ones without its mark.
    pub fn of_record(r: &[u8]) -> Tables {
        let w = |i: usize| u32::from_le_bytes(r[4 * i..4 * i + 4].try_into().unwrap());
        if w(0) != MARK {
            return STOCK;
        }
        let n = |i| w(i) as usize;
        Tables { units_n: n(1), pieces_n: n(2), orders_n: n(3), units: n(4), pieces: n(5), orders: n(6), blips: n(7), units_more: n(8), order_flags: n(9) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::play::host::VIEW_SIZE;

    #[test]
    fn the_stock_limits_keep_the_kits_places() {
        for l in [MIN_LIMIT, DEFAULT_LIMIT, STOCK_LIMIT] {
            assert_eq!(Tables::of_limit(l), STOCK);
        }
        for l in [MIN_LIMIT, DEFAULT_LIMIT] {
            assert_eq!((far_base(l), queue(l), arena(l)), (LOAD_MORE_BASE + LOAD_MORE_SIZE, None, None));
        }
        for l in [MIN_LIMIT, DEFAULT_LIMIT, DEFAULT_LIMIT + 1, STOCK_LIMIT + 1, MAX_LIMIT] {
            let at = frame_area(far_base(l));
            assert!(at >= LOAD_MORE_BASE && at % 8 == 0 && at + FRAME_BYTES <= arena(l).map_or(LOAD_MORE_BASE + LOAD_MORE_SIZE, |(a, _)| a));
        }
        assert_eq!(STOCK.record(), [0; RECORD_WORDS]);
        assert!(RECORD + 4 * RECORD_WORDS <= VIEW_SIZE as usize);
    }

    /// Every limit above the default has room for what 10 players at it can say: more than one event a unit, two unit captures of the radar and
    /// a very large map's cells, and five ticks of captures and poses in one frame.
    #[test]
    fn a_limit_above_the_default_has_larger_areas() {
        for l in [DEFAULT_LIMIT + 1, 410, STOCK_LIMIT, STOCK_LIMIT + 1, MAX_LIMIT] {
            let units = l * 10 + 1;
            let (q, records) = queue(l).unwrap();
            assert!(records >= 4 * units - 4 && records.is_power_of_two());
            let (at, n) = arena(l).unwrap();
            assert!(n >= 2 * 48 * units + (2 << 20) && FRAME_BYTES >= 5 * (64 * units + (1 << 20)));
            assert_eq!(at, far_base(l) + FRAME_BYTES);
            assert!(at + HEADER + n <= q && at % 8 == 0 && q % 8 == 0);
            assert!(q + HEADER + 32 * records <= if l > STOCK_LIMIT { VIEW_BASE + Tables::of_limit(l).units as u32 } else { LOAD_MORE_BASE + LOAD_MORE_SIZE });
        }
    }

    #[test]
    fn the_larger_tables_lie_apart_inside_the_region() {
        for l in [STOCK_LIMIT + 1, 1500, MAX_LIMIT] {
            let t = Tables::of_limit(l);
            assert_eq!(t.units_n, l as usize * 10 + 1);
            assert!(t.pieces_n > PV::pieces_N && t.orders_n > PV::orders_N);
            let mut at = tables_at(l);
            for (a, n) in [
                (t.units, t.units_n * lay::ViewUnit::SIZE),
                (t.pieces, t.pieces_n * lay::ViewPiece::SIZE),
                (t.orders, t.orders_n * lay::ViewOrder::SIZE),
                (t.blips, t.units_n * lay::ViewBlip::SIZE),
                (t.units_more, t.units_n * lay::ViewUnitMore::SIZE),
                (t.order_flags, t.orders_n * 4),
            ] {
                assert!(a >= at && a % 8 == 0, "limit {l}");
                at = a + n;
            }
            assert!(at <= (LOAD_MORE_BASE + LOAD_MORE_SIZE - VIEW_BASE) as usize);
            assert!(far_base(l) >= LOAD_MORE_BASE);
        }
    }

    #[test]
    fn the_record_reads_back() {
        let t = Tables::of_limit(MAX_LIMIT);
        let mut v = vec![0u8; RECORD + 4 * RECORD_WORDS];
        assert_eq!(Tables::of_view(&v), STOCK);
        for (i, w) in t.record().iter().enumerate() {
            v[RECORD + 4 * i..RECORD + 4 * i + 4].copy_from_slice(&w.to_le_bytes());
        }
        assert_eq!(Tables::of_view(&v), t);
        assert_eq!(Tables::of_view(&v[..100]), STOCK);
    }
}
