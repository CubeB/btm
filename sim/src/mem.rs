//! Little-endian accessors on absolute wasm addresses. Out-of-bounds access panics naming the address.

pub struct Mem<'a> {
    pub bytes: &'a mut [u8],
}

impl<'a> Mem<'a> {
    pub fn new(bytes: &'a mut [u8]) -> Self {
        Mem { bytes }
    }

    #[inline]
    fn chk(&self, addr: u32, len: usize) -> usize {
        let a = addr as usize;
        match a.checked_add(len) {
            Some(e) if e <= self.bytes.len() => a,
            _ => panic!(
                "wasm memory access out of bounds: addr {:#x} len {} (memory is {:#x} bytes)",
                addr,
                len,
                self.bytes.len()
            ),
        }
    }

    pub fn r8(&self, a: u32) -> u8 {
        let i = self.chk(a, 1);
        self.bytes[i]
    }
    pub fn r16(&self, a: u32) -> u16 {
        let i = self.chk(a, 2);
        u16::from_le_bytes(self.bytes[i..i + 2].try_into().unwrap())
    }
    pub fn r32(&self, a: u32) -> u32 {
        let i = self.chk(a, 4);
        u32::from_le_bytes(self.bytes[i..i + 4].try_into().unwrap())
    }
    pub fn ri16(&self, a: u32) -> i16 {
        self.r16(a) as i16
    }
    pub fn ri32(&self, a: u32) -> i32 {
        self.r32(a) as i32
    }
    pub fn w8(&mut self, a: u32, v: u8) {
        let i = self.chk(a, 1);
        self.bytes[i] = v;
    }
    pub fn w16(&mut self, a: u32, v: u16) {
        let i = self.chk(a, 2);
        self.bytes[i..i + 2].copy_from_slice(&v.to_le_bytes());
    }
    pub fn w32(&mut self, a: u32, v: u32) {
        let i = self.chk(a, 4);
        self.bytes[i..i + 4].copy_from_slice(&v.to_le_bytes());
    }
    pub fn wi32(&mut self, a: u32, v: i32) {
        self.w32(a, v as u32)
    }
    pub fn slice(&self, a: u32, len: u32) -> &[u8] {
        let i = self.chk(a, len as usize);
        &self.bytes[i..i + len as usize]
    }
    pub fn slice_mut(&mut self, a: u32, len: u32) -> &mut [u8] {
        let i = self.chk(a, len as usize);
        &mut self.bytes[i..i + len as usize]
    }
    pub fn fill(&mut self, a: u32, len: u32, byte: u8) {
        self.slice_mut(a, len).fill(byte);
    }
    /// Reads a NUL-terminated string (Latin-1). Panics if no NUL before the end of memory.
    pub fn cstr(&self, a: u32) -> String {
        let i = self.chk(a, 1);
        let rest = &self.bytes[i..];
        let n = rest
            .iter()
            .position(|&b| b == 0)
            .unwrap_or_else(|| panic!("cstr at {:#x}: no NUL terminator before end of memory", a));
        rest[..n].iter().map(|&b| b as char).collect()
    }
    /// Writes `s` (Latin-1, chars above U+00FF become '?') plus a NUL, truncated to fit `cap` bytes
    /// including the NUL. Does nothing if cap is 0. Returns bytes written excluding the NUL.
    pub fn write_cstr(&mut self, a: u32, s: &str, cap: u32) -> u32 {
        if cap == 0 {
            return 0;
        }
        let n = s.chars().count().min(cap as usize - 1);
        let dst = self.slice_mut(a, n as u32 + 1);
        for (d, c) in dst.iter_mut().zip(s.chars().take(n)) {
            *d = if (c as u32) < 256 { c as u32 as u8 } else { b'?' };
        }
        dst[n] = 0;
        n as u32
    }
}
