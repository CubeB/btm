//! Bounds-checked little-endian reads of the simulation's memory (an address outside the slice reads 0, as `Mem` does) and writes into the
//! view region. `fill` splits the memory once at `VIEW_BASE`, so the reads of the state and the writes of the view never alias.

pub struct Rd<'a> {
    pub b: &'a [u8],
}

impl<'a> Rd<'a> {
    #[inline]
    pub fn r8(&self, a: u32) -> u8 {
        self.b.get(a as usize).copied().unwrap_or(0)
    }
    #[inline]
    pub fn r16(&self, a: u32) -> u16 {
        match self.b.get(a as usize..(a as usize).wrapping_add(2)) {
            Some(s) => u16::from_le_bytes([s[0], s[1]]),
            None => 0,
        }
    }
    #[inline]
    pub fn r32(&self, a: u32) -> u32 {
        match self.b.get(a as usize..(a as usize).wrapping_add(4)) {
            Some(s) => u32::from_le_bytes([s[0], s[1], s[2], s[3]]),
            None => 0,
        }
    }
    #[inline]
    pub fn r64(&self, a: u32) -> u64 {
        match self.b.get(a as usize..(a as usize).wrapping_add(8)) {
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
        let a = a as usize;
        match a.checked_add(n) {
            Some(e) if e <= self.b.len() => &self.b[a..e],
            _ => &[],
        }
    }
    #[inline]
    pub fn inside(&self, a: u32, n: usize) -> bool {
        (a as usize).checked_add(n).is_some_and(|e| e <= self.b.len())
    }
}

/// The view region: offsets are relative to `VIEW_BASE` (the `PlayerView` offsets of `layout.rs`).
pub struct Wr<'a> {
    pub b: &'a mut [u8],
}

impl Wr<'_> {
    #[inline]
    pub fn w8(&mut self, o: usize, v: u8) {
        if let Some(x) = self.b.get_mut(o) {
            *x = v;
        }
    }
    #[inline]
    pub fn w16(&mut self, o: usize, v: u16) {
        if let Some(s) = self.b.get_mut(o..o + 2) {
            s.copy_from_slice(&v.to_le_bytes());
        }
    }
    #[inline]
    pub fn w32(&mut self, o: usize, v: u32) {
        if let Some(s) = self.b.get_mut(o..o + 4) {
            s.copy_from_slice(&v.to_le_bytes());
        }
    }
    #[inline]
    pub fn w64(&mut self, o: usize, v: u64) {
        if let Some(s) = self.b.get_mut(o..o + 8) {
            s.copy_from_slice(&v.to_le_bytes());
        }
    }
    #[inline]
    pub fn put(&mut self, o: usize, v: &[u8]) {
        if let Some(s) = self.b.get_mut(o..o + v.len()) {
            s.copy_from_slice(v);
        }
    }
    #[inline]
    pub fn zero(&mut self, o: usize, n: usize) {
        if let Some(s) = self.b.get_mut(o..o + n) {
            s.fill(0);
        }
    }
    #[inline]
    pub fn r8(&self, o: usize) -> u8 {
        self.b.get(o).copied().unwrap_or(0)
    }
}
