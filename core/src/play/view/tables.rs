//! Where the view's six tables that grow with the match's unit limit are, and how many rows each holds (`specs/engine-play.md`, 4.14).
//!
//! With a limit of `STOCK_LIMIT` or below they are the `PlayerView`'s own arrays, at the kit's offsets. Above it they are in the tail of the
//! load data's second region, which the load data then may not use, sized from the limit; the rest of the `PlayerView` stays where it is.
//! Every offset is from `VIEW_BASE`. A record after the `PlayerView`, zero in a stock match, tells the presentation module where they are.
use super::layout::{self as lay, PlayerView as PV};
use crate::play::host::{LOAD_MORE_BASE, LOAD_MORE_SIZE, VIEW_BASE};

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

/// The room for a frame's input arrays (the radar snapshots hold 48 bytes for each unit) when they pass the scratch area.
pub const FRAME_BYTES: u32 = 16 << 20;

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

/// The records of the sim event queue: the stock 4,096, or 65,536 above the stock limit, where a tick's phase can say something of each of
/// some ten thousand units.
pub fn event_queue(limit: u32) -> usize {
    if limit <= STOCK_LIMIT {
        4096
    } else {
        65536
    }
}

/// The end of the load data's second region in a match of this limit: the frame area and then the tables follow it.
pub fn load_end(limit: u32) -> u32 {
    let end = LOAD_MORE_BASE + LOAD_MORE_SIZE;
    if limit <= STOCK_LIMIT {
        return end;
    }
    let limit = limit.min(MAX_LIMIT);
    (end - FRAME_BYTES - sizes(limit).iter().sum::<usize>() as u32) & !0xffff
}

impl Tables {
    pub fn of_limit(limit: u32) -> Tables {
        if limit <= STOCK_LIMIT {
            return STOCK;
        }
        let limit = limit.min(MAX_LIMIT);
        let (units_n, pieces_n, orders_n) = counts(limit);
        let mut at = (load_end(limit) + FRAME_BYTES - VIEW_BASE) as usize;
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
        let Some(r) = v.get(RECORD..RECORD + 4 * RECORD_WORDS) else { return STOCK };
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
            assert_eq!(load_end(l), LOAD_MORE_BASE + LOAD_MORE_SIZE);
        }
        assert_eq!(event_queue(STOCK_LIMIT), 4096);
        assert_eq!(STOCK.record(), [0; RECORD_WORDS]);
        assert!(RECORD + 4 * RECORD_WORDS <= VIEW_SIZE as usize);
    }

    #[test]
    fn the_larger_tables_lie_apart_inside_the_region() {
        for l in [STOCK_LIMIT + 1, 1500, MAX_LIMIT] {
            let t = Tables::of_limit(l);
            assert_eq!(t.units_n, l as usize * 10 + 1);
            assert!(t.pieces_n > PV::pieces_N && t.orders_n > PV::orders_N);
            let mut at = (load_end(l) + FRAME_BYTES - VIEW_BASE) as usize;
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
            // most of the region is still the load data's
            assert!(load_end(l) - LOAD_MORE_BASE > 192 << 20);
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
