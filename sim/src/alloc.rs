//! First-fit heap for SimAlloc / SimFree / SimRealloc, ported from the engine-core host:
//! sizes round up to 8 bytes (minimum 8), no in-memory header (a side table tracks live chunks),
//! returned memory is zeroed, freed chunks merge with neighbours and with the bump top,
//! free of an unknown pointer is ignored, realloc of an unknown non-null pointer returns 0.
use crate::mem::Mem;
use std::collections::BTreeMap;

pub struct SimHeap {
    top: u32,
    end: u32,
    live: BTreeMap<u32, u32>,
    free: Vec<(u32, u32)>,
}

impl SimHeap {
    pub fn new(base: u32, size: u32) -> Self {
        SimHeap { top: base, end: base.saturating_add(size), live: BTreeMap::new(), free: Vec::new() }
    }

    fn round(size: u32) -> u32 {
        ((size.max(1) as u64 + 7) & !7) as u32
    }

    /// Returns 0 when the region has no room.
    pub fn alloc(&mut self, mem: &mut Mem, size: u32) -> u32 {
        let want = Self::round(size);
        let addr = if let Some(i) = self.free.iter().position(|&(_, n)| n >= want) {
            let (a, n) = self.free[i];
            if n == want {
                self.free.remove(i);
            } else {
                self.free[i] = (a + want, n - want);
            }
            a
        } else if (self.top as u64) + (want as u64) <= self.end as u64 {
            let a = self.top;
            self.top += want;
            a
        } else {
            return 0;
        };
        self.live.insert(addr, want);
        mem.fill(addr, want, 0);
        addr
    }

    pub fn free(&mut self, _mem: &mut Mem, p: u32) {
        if let Some(n) = self.live.remove(&p) {
            self.release(p, n);
        }
    }

    pub fn realloc(&mut self, mem: &mut Mem, p: u32, size: u32) -> u32 {
        if p == 0 {
            return self.alloc(mem, size);
        }
        let Some(&old_n) = self.live.get(&p) else { return 0 };
        if size == 0 {
            self.live.remove(&p);
            self.release(p, old_n);
            return 0;
        }
        let new = self.alloc(mem, size);
        if new == 0 {
            return 0; // old block stays live
        }
        let keep = old_n.min(Self::round(size));
        mem.bytes.copy_within(p as usize..(p + keep) as usize, new as usize);
        self.live.remove(&p);
        self.release(p, old_n);
        new
    }

    /// Size of the live chunk at `p` (rounded), if any.
    pub fn size_of(&self, p: u32) -> Option<u32> {
        self.live.get(&p).copied()
    }

    fn release(&mut self, addr: u32, n: u32) {
        let i = self.free.partition_point(|&(a, _)| a < addr);
        self.free.insert(i, (addr, n));
        if i + 1 < self.free.len() && self.free[i].0 + self.free[i].1 == self.free[i + 1].0 {
            self.free[i].1 += self.free[i + 1].1;
            self.free.remove(i + 1);
        }
        if i > 0 && self.free[i - 1].0 + self.free[i - 1].1 == self.free[i].0 {
            self.free[i - 1].1 += self.free[i].1;
            self.free.remove(i);
        }
        if let Some(&(a, n)) = self.free.last() {
            if a + n == self.top {
                self.top = a;
                self.free.pop();
            }
        }
    }
}
