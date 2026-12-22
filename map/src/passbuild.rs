//! The full build of one class's pass map, as a sliding window: each cell's pass value is asked for once.
//!
//! It touches the cells, the scratch and the words only through what the caller passes in, so `map/buildtest` runs it
//! on a host and compares it with the definition of specs/map.md ("The full build of class k").

/// The largest `footprintZ` the sliding window takes: a run of rows is counted in four bits.
pub const MAX_FZ: i32 = 13;

/// Calls `put(x, y, value)` for each cell of a `w` by `h` map whose value in the full build is 1 or 3; the others are 0.
/// `fx` and `fz` are the footprint, `fx` at least 1 and `fz` from 1 to `MAX_FZ`. `pass(x, y)` is the pass value of a
/// cell on the map. `get` and `set` reach the `w` bytes of scratch, which this clears first.
///
/// Byte x of the scratch holds two runs of rows of column x that end at the row above the current one: in the high half
/// how many had a pass value other than 0 (up to `fz`), in the low half how many had 3 (up to `fz` + 2). Along a row,
/// `block` counts the columns whose rows are a block's, `grown` those whose rows are a grown block's. A cell that is
/// the lower right corner of a grown block settles the value of that block's cell.
#[inline(always)]
pub fn build(
    (w, h): (i32, i32),
    (fx, fz): (i32, i32),
    pass: impl Fn(i32, i32) -> u32,
    get: impl Fn(i32) -> u32,
    set: impl Fn(i32, u32),
    mut put: impl FnMut(i32, i32, u32),
) {
    let mut x = 0;
    while x < w {
        set(x, 0);
        x += 1;
    }
    let (rows_block, rows_grown) = (fz as u32, fz as u32 + 2);
    // Row h is off the map, and is the last a grown block can end at with its block still on the map.
    let mut y = 0;
    while y <= h {
        let mut block: i32 = 0;
        let mut grown: i32 = 0;
        let mut x = 0;
        while x < w {
            let run = get(x);
            let (some, all) = (run >> 4, run & 15);
            let pv = if y < h { pass(x, y) } else { 0 };
            let some_now = if pv == 0 { 0 } else { some + (some < rows_block) as u32 };
            let all_now = if pv == 3 { all + (all < rows_grown) as u32 } else { 0 };
            set(x, some_now << 4 | all_now);
            grown = if all_now == rows_grown { grown + 1 } else { 0 };
            if block >= fx {
                put(x - fx, y - fz, if grown >= fx + 2 { 3 } else { 1 });
            }
            block = if some == rows_block { block + 1 } else { 0 };
            x += 1;
        }
        // Column w is off the map.
        if block >= fx {
            put(w - fx, y - fz, 1);
        }
        y += 1;
    }
}
