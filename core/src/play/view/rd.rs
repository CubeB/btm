//! Bounds-checked little-endian reads of the simulation's memory (an address outside the slice reads 0, as `Mem` does) and writes into the
//! view region. `fill` splits the memory once at `VIEW_BASE`, so the reads of the state and the writes of the view never alias; the load
//! data's second region (`LOAD_MORE_BASE`) lies above the view and is read from its own part of the split.
use crate::play::host::LOAD_MORE_BASE;

pub struct Rd<'a> {
    pub b: &'a [u8],
    /// The load data's second region (`LOAD_MORE_BASE`, above the view and the presentation memory), empty when there is none.
    pub more: &'a [u8],
}

impl<'a> Rd<'a> {
    /// The reader of the memory below `b`'s end and of the load data's second region.
    pub fn new(b: &'a [u8], all: &'a [u8]) -> Rd<'a> {
        Rd { b, more: all.get(LOAD_MORE_BASE as usize..).unwrap_or(&[]) }
    }
    /// `n` bytes at `a`, None when they are not all inside one of the two parts.
    #[inline]
    fn get(&self, a: u32, n: usize) -> Option<&'a [u8]> {
        let a = a as usize;
        match self.b.get(a..a.wrapping_add(n)) {
            Some(s) => Some(s),
            None => self.more.get(a.checked_sub(LOAD_MORE_BASE as usize)?..)?.get(..n),
        }
    }
    #[inline]
    pub fn r8(&self, a: u32) -> u8 {
        self.get(a, 1).map_or(0, |s| s[0])
    }
    #[inline]
    pub fn r16(&self, a: u32) -> u16 {
        match self.get(a, 2) {
            Some(s) => u16::from_le_bytes([s[0], s[1]]),
            None => 0,
        }
    }
    #[inline]
    pub fn r32(&self, a: u32) -> u32 {
        match self.get(a, 4) {
            Some(s) => u32::from_le_bytes([s[0], s[1], s[2], s[3]]),
            None => 0,
        }
    }
    #[inline]
    pub fn r64(&self, a: u32) -> u64 {
        match self.get(a, 8) {
            Some(s) => u64::from_le_bytes(s.try_into().unwrap()),
            None => 0,
        }
    }
    #[inline]
    pub fn i16(&self, a: u32) -> i16 {
        self.r16(a) as i16
    }
    #[inline]
    pub fn i32(&self, a: u32) -> i32 {
        self.r32(a) as i32
    }
    /// `n` bytes at `a`, empty when they are not all inside the memory.
    #[inline]
    pub fn slice(&self, a: u32, n: usize) -> &'a [u8] {
        self.get(a, n).unwrap_or(&[])
    }
    #[inline]
    pub fn inside(&self, a: u32, n: usize) -> bool {
        self.get(a, n).is_some()
    }
}

/// The view region: offsets are relative to `VIEW_BASE` (the `PlayerView` offsets of `layout.rs`).
pub struct Wr<'a> {
    pub b: &'a mut [u8],
    /// The larger tables of a match above the stock unit limit (`tables.rs`), whose offsets start at `far_at`; empty in a stock match.
    pub far: &'a mut [u8],
    pub far_at: usize,
}

impl Wr<'_> {
    /// `n` bytes at `o`, None when they are not all inside one of the two parts.
    #[inline]
    fn at(&mut self, o: usize, n: usize) -> Option<&mut [u8]> {
        if o < self.b.len() {
            self.b.get_mut(o..o + n)
        } else {
            self.far.get_mut(o.checked_sub(self.far_at)?..)?.get_mut(..n)
        }
    }
    #[inline]
    pub fn w8(&mut self, o: usize, v: u8) {
        if let Some(s) = self.at(o, 1) {
            s[0] = v;
        }
    }
    #[inline]
    pub fn w16(&mut self, o: usize, v: u16) {
        if let Some(s) = self.at(o, 2) {
            s.copy_from_slice(&v.to_le_bytes());
        }
    }
    #[inline]
    pub fn w32(&mut self, o: usize, v: u32) {
        if let Some(s) = self.at(o, 4) {
            s.copy_from_slice(&v.to_le_bytes());
        }
    }
    #[inline]
    pub fn w64(&mut self, o: usize, v: u64) {
        if let Some(s) = self.at(o, 8) {
            s.copy_from_slice(&v.to_le_bytes());
        }
    }
    #[inline]
    pub fn put(&mut self, o: usize, v: &[u8]) {
        if let Some(s) = self.at(o, v.len()) {
            s.copy_from_slice(v);
        }
    }
    #[inline]
    pub fn zero(&mut self, o: usize, n: usize) {
        if let Some(s) = self.at(o, n) {
            s.fill(0);
        }
    }
    #[inline]
    pub fn r8(&self, o: usize) -> u8 {
        self.b.get(o).copied().unwrap_or(0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_load_data_second_region() {
        let low = [1u8, 2, 3, 4];
        let more = [5u8, 6, 7, 8];
        let rd = Rd { b: &low, more: &more };
        assert_eq!(rd.r32(0), 0x0403_0201);
        assert_eq!(rd.r32(LOAD_MORE_BASE), 0x0807_0605);
        assert_eq!(rd.r16(LOAD_MORE_BASE + 2), 0x0807);
        assert_eq!(rd.r32(LOAD_MORE_BASE + 2), 0);
        assert_eq!(rd.r32(2), 0);
        assert_eq!(rd.slice(LOAD_MORE_BASE + 1, 3), &[6, 7, 8]);
        assert!(!rd.inside(LOAD_MORE_BASE - 1, 2));
    }
}
