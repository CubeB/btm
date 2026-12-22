//! Raw access to the shared linear memory of the modules.
//!
//! The memory never grows and never moves (docs/module-abi.md, 2.1), so the core keeps its base address once and reads and writes through
//! it from anywhere, inside a host function or outside any call. An address outside the memory reads as 0 and writes nothing.

#[derive(Clone, Copy)]
pub struct Mem {
    base: *mut u8,
    len: usize,
}

unsafe impl Send for Mem {}

#[cfg(feature = "mods")]
impl crate::mods::region::Memory for Mem {
    fn w32(&self, a: u32, v: u32) {
        Mem::w32(self, a, v)
    }
    fn write(&self, a: u32, b: &[u8]) {
        Mem::write(self, a, b)
    }
    fn read(&self, a: u32, n: usize) -> Vec<u8> {
        Mem::read(self, a, n)
    }
    fn fill(&self, a: u32, n: usize, v: u8) {
        Mem::fill(self, a, n, v)
    }
}

impl Mem {
    pub fn new(base: *mut u8, len: usize) -> Mem {
        Mem { base, len }
    }
    pub fn len(&self) -> usize {
        self.len
    }
    /// The whole memory as a slice (valid for the run; the caller must not hold it across a call into a module).
    pub fn all(&self) -> &[u8] {
        unsafe { std::slice::from_raw_parts(self.base, self.len) }
    }
    #[allow(clippy::mut_from_ref)]
    pub fn all_mut(&self) -> &mut [u8] {
        unsafe { std::slice::from_raw_parts_mut(self.base, self.len) }
    }
    pub fn ok(&self, a: u32, n: usize) -> bool {
        (a as usize).checked_add(n).is_some_and(|e| e <= self.len)
    }
    pub fn r8(&self, a: u32) -> u8 {
        if self.ok(a, 1) {
            unsafe { *self.base.add(a as usize) }
        } else {
            0
        }
    }
    pub fn r16(&self, a: u32) -> u16 {
        if self.ok(a, 2) {
            unsafe { std::ptr::read_unaligned(self.base.add(a as usize) as *const u16) }
        } else {
            0
        }
    }
    pub fn r32(&self, a: u32) -> u32 {
        if self.ok(a, 4) {
            unsafe { std::ptr::read_unaligned(self.base.add(a as usize) as *const u32) }
        } else {
            0
        }
    }
    pub fn r64(&self, a: u32) -> u64 {
        if self.ok(a, 8) {
            unsafe { std::ptr::read_unaligned(self.base.add(a as usize) as *const u64) }
        } else {
            0
        }
    }
    pub fn rf32(&self, a: u32) -> f32 {
        f32::from_bits(self.r32(a))
    }
    pub fn w8(&self, a: u32, v: u8) {
        if self.ok(a, 1) {
            unsafe { *self.base.add(a as usize) = v }
        }
    }
    pub fn w16(&self, a: u32, v: u16) {
        if self.ok(a, 2) {
            unsafe { std::ptr::write_unaligned(self.base.add(a as usize) as *mut u16, v) }
        }
    }
    pub fn w32(&self, a: u32, v: u32) {
        if self.ok(a, 4) {
            unsafe { std::ptr::write_unaligned(self.base.add(a as usize) as *mut u32, v) }
        }
    }
    pub fn w64(&self, a: u32, v: u64) {
        if self.ok(a, 8) {
            unsafe { std::ptr::write_unaligned(self.base.add(a as usize) as *mut u64, v) }
        }
    }
    pub fn wf32(&self, a: u32, v: f32) {
        self.w32(a, v.to_bits())
    }
    pub fn read(&self, a: u32, n: usize) -> Vec<u8> {
        if self.ok(a, n) {
            unsafe { std::slice::from_raw_parts(self.base.add(a as usize), n).to_vec() }
        } else {
            vec![0; n]
        }
    }
    pub fn write(&self, a: u32, b: &[u8]) {
        if self.ok(a, b.len()) {
            unsafe { std::ptr::copy_nonoverlapping(b.as_ptr(), self.base.add(a as usize), b.len()) }
        }
    }
    pub fn fill(&self, a: u32, n: usize, v: u8) {
        if self.ok(a, n) {
            unsafe { std::ptr::write_bytes(self.base.add(a as usize), v, n) }
        }
    }
    pub fn copy(&self, dst: u32, src: u32, n: usize) {
        if self.ok(dst, n) && self.ok(src, n) {
            unsafe { std::ptr::copy(self.base.add(src as usize), self.base.add(dst as usize), n) }
        }
    }
    /// The NUL-terminated string at `a` (without the NUL), at most `max` bytes; None when it runs past the memory.
    pub fn cstr(&self, a: u32, max: usize) -> Option<Vec<u8>> {
        self.cstr_ref(a, max).map(|s| s.to_vec())
    }
    /// `cstr` without the copy: the bytes before the NUL, at most `max` of them, in the memory itself.
    pub fn cstr_ref(&self, a: u32, max: usize) -> Option<&[u8]> {
        let a = a as usize;
        let s = self.all().get(a..a.saturating_add(max).saturating_add(1).min(self.len))?;
        s.iter().position(|b| *b == 0).map(|i| &s[..i])
    }
    /// A string field of `n` bytes: up to the first NUL.
    pub fn field_str(&self, a: u32, n: usize) -> Vec<u8> {
        let v = self.read(a, n);
        let e = v.iter().position(|b| *b == 0).unwrap_or(n);
        v[..e].to_vec()
    }
}
