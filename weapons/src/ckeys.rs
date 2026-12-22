//! The custom keys (#196): the custom-key area of the mod region and the lists the loaders make in it
//! (specs/mods.md, sections 3.2 and 3.4; specs/units.md and specs/weapons.md, "The custom keys").
//! The same file is in units/src and weapons/src.
use core::ptr::{read_unaligned, read_volatile, write_unaligned};

const AREA_ID: u32 = 5;

#[inline(always)]
unsafe fn rd(a: u32) -> u32 {
    read_unaligned(a as *const u32)
}
#[inline(always)]
unsafe fn wr(a: u32, v: u32) {
    write_unaligned(a as *mut u32, v)
}
unsafe fn bytes(a: u32, n: u32) -> &'static [u8] {
    if n == 0 {
        return &[];
    }
    core::slice::from_raw_parts(a as *const u8, n as usize)
}

#[cold]
fn full() -> ! {
    panic!("mods: the custom-key area is full")
}

#[derive(Clone, Copy)]
pub struct Area {
    region: u32,
    at: u32,
    len: u32,
}

/// The custom-key area of the mod region, none with the base set or a set without one.
pub unsafe fn area() -> Option<Area> {
    let region = read_volatile(&raw const crate::g_modRegion);
    if region == 0 {
        return None;
    }
    let (count, dir) = (rd(region + 56), region + rd(region + 60));
    let mut i = 0;
    while i < count {
        let e = dir + 16 * i;
        if rd(e) == AREA_ID && rd(e + 8) != 0 {
            return Some(Area { region, at: region + rd(e + 4), len: rd(e + 8) });
        }
        i += 1;
    }
    None
}

impl Area {
    /// `n` bytes at the area's first free byte rounded up to a multiple of 8.
    pub unsafe fn alloc(self, n: u32) -> u32 {
        let start = rd(self.at).checked_add(7).map(|s| s & !7);
        match start.and_then(|s| Some((s, s.checked_add(n)?))) {
            Some((s, end)) if end <= self.len => {
                wr(self.at, end);
                self.at + s
            }
            _ => full(),
        }
    }

    /// A table of `count` list words, all 0, whose address goes in the region's header word at `word`.
    pub unsafe fn table(self, word: u32, count: u32) -> u32 {
        let t = self.alloc(4 + 4 * count);
        wr(t, count);
        wr(self.region + word, t);
        t
    }

    pub unsafe fn set(self, table: u32, i: u32, list: u32) {
        wr(table + 4 + 4 * i, list);
    }

    unsafe fn text(self, s: &[u8], lower: bool) -> u32 {
        let p = self.alloc(s.len() as u32 + 1);
        let mut i = 0;
        while i < s.len() {
            let c = s[i];
            *((p + i as u32) as *mut u8) = if lower && c.is_ascii_uppercase() { c + 32 } else { c };
            i += 1;
        }
        *((p + i as u32) as *mut u8) = 0;
        p
    }

    /// A list with room for `n` keys, empty until `add` fills it.
    pub unsafe fn list(self, n: u32) -> u32 {
        let l = self.alloc(4 + 16 * n);
        wr(l, 0);
        l
    }

    /// Adds a key to `list` in ascending byte order of its name, the name mapped to lower case. The names a list is
    /// given are distinct once mapped.
    pub unsafe fn add(self, list: u32, name: &[u8], value: &[u8]) {
        let (np, vp) = (self.text(name, true), self.text(value, false));
        let key = bytes(np, name.len() as u32);
        let n = rd(list);
        let (mut lo, mut hi) = (0, n);
        while lo < hi {
            let mid = (lo + hi) / 2;
            let e = list + 4 + 16 * mid;
            if bytes(rd(e), rd(e + 4)) < key {
                lo = mid + 1;
            } else {
                hi = mid;
            }
        }
        let at = list + 4 + 16 * lo;
        core::ptr::copy(at as *const u8, (at + 16) as *mut u8, (16 * (n - lo)) as usize);
        wr(at, np);
        wr(at + 4, name.len() as u32);
        wr(at + 8, vp);
        wr(at + 12, value.len() as u32);
        wr(list, n + 1);
    }
}
