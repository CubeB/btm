//! The module's own memory: the `presentation_memory` region of the manifest (64 MiB at 0x151a0000, zero at the start, the
//! module's alone) and the helpers that read and write it. The window (32 KiB with the stack) holds only the sound part's
//! tables and the string literals, so everything else lives here, at the fixed addresses below.

pub const PM: usize = 0x151a_0000;
pub const PM_LEN: usize = 0x400_0000;

// Regions: each is owned by one part of the battle view and holds that part's state struct at its start.
pub const R_G: usize = PM; // 0x0000: the globals (G, below), 64 KiB
pub const R_STR: usize = PM + 0x1_0000; // 0x1_0000: the ring of string buffers, 64 KiB
pub const R_A: usize = PM + 0x2_0000; // chapter 4.A: frame, overlays, message log, debug text; 512 KiB
pub const R_B: usize = PM + 0xA_0000; // chapter 4.B: feature table, fog; 512 KiB
pub const R_DEFS: usize = PM + 0x12_0000; // the definitions (defs.rs); 512 KiB
pub const R_C: usize = PM + 0x1A_0000; // chapter 4.C: unit memories; 1 MiB
/// The feature rows' places noted with the anchors (b.rs, `rows_keep`): the last 256 KiB of chapter 4.C's region.
pub const R_ROWS: usize = R_C + 0xC_0000;
pub const R_E: usize = PM + 0x2A_0000; // chapter 4.E: camera, input, minimap state; 1 MiB
pub const R_D: usize = PM + 0x3A_0000; // chapter 4.D: particle systems, shake; to 0x100_0000
/// The selection (ui.rs): the ids, then a bit for each unit number; inside the tail of chapter 4.D's region
pub const R_SEL: usize = PM + 0xF0_0000;
/// The interface part (ui.rs and its files): 768 KiB, `R_UI + 0x1_0000 * k` for the state of each file (see `ui.rs`).
pub const R_UI: usize = PM + 0xF4_0000;
pub const R_ARENA: usize = PM + 0x100_0000; // the permanent arena (grows up), 28 MiB
/// The frontend's own state (fe.rs and its files), which outlives the match load's reset of the arena: 4 MiB.
pub const R_FE: usize = PM + 0x2C0_0000;
pub const R_TMP: usize = PM + 0x300_0000; // the temporary arena (grows up from here to the end of the memory), 16 MiB
/// The music part's state (music.rs): the page after the globals, below the sine table at `R_G + 0x2000`.
pub const R_MUSIC: usize = PM + 0x1000;

/// Room for a record of each unit number: ten players of 3,200 units, the highest unit limit of a match (engine-play spec 4.14).
pub const UNIT_IDS: usize = 32016;
/// Room for a list of one player's units.
pub const PLAYER_UNITS: usize = 3208;

pub const NAME_RING: usize = 64;
pub const NAME_SLOT: usize = 1024;

/// The globals every part shares.
#[repr(C)]
pub struct G {
    pub arena_top: usize,
    pub tmp_top: usize,
    pub ring: usize,
    // The frame being made (set by `Frame` before anything else).
    pub frame: i32,
    pub tick: i32,
    pub steps: i32,
    pub view: usize,
    /// The view of the latest frame that had one (the region keeps it): what an event of a view-less frame reads (4.D.1).
    pub last_view: usize,
    pub match_event: i32,
    pub input: usize,
    pub at_menus: i32,
    /// 1 in the menus' state after a leave (frontend spec 4.F.1): the frames' view, match event and events are ignored.
    pub left: i32,
    pub from_save: i32,
    pub camera_x: i32,
    pub camera_z: i32,
    pub view_seed: u32,
    pub crt_seed: u32,
    pub interface_type: i32,
    pub debug_keys: i32,
    pub difficulty: i32,
    pub side: i32,
    pub width: i32,
    pub height: i32,
    /// The size the module last gave the host's `screen` surface (640 by 480 at `Load`).
    pub scr_w: i32,
    pub scr_h: i32,
    /// The map's name (`PresentationLoad.map`, or the one the menus start), NUL ended.
    pub map: [u8; 256],
    /// The stem of the files `maps/<stem>.tnt` and `maps/<stem>.ota` the match reads: the map's name, but for a campaign match the
    /// menus started the mission's file (battle spec 4.B.2).
    pub map_file: [u8; 256],
    /// Where `map_file` comes from: 0 the run began in a match (the mission is found by its name), 1 kept from the menus' campaign start,
    /// 2 the map of a match the module started otherwise.
    pub file_kept: i32,
    /// 1 when a match is loaded (set by the first frame that has a view, until the match ends).
    pub in_match: i32,
    /// The tick the match started from: `tick - steps` of the first frame with a view.
    pub t0: i32,
    /// The draws made from the view stream since the start of the run, and the count of the last `View` call.
    pub draws: u32,
    pub draws_reported: u32,
    /// The value of the last draw (for the callers that need it: the text of an announcement).
    pub last_draw: u32,
    /// `tick - steps` of the frame.
    pub base: i32,
    /// 1 when the first view of the match has been handled (the tables are built).
    pub tables: i32,
    /// The match's game type, difficulty (the view's, or the load's) once the tables are built.
    pub game_type: i32,
    /// 1 from the frame that ends a match until the frame after it (the match's removal events, 4.D.1) has been handled.
    pub ending: i32,
    /// The unit rows (id, unitDefIndex, flags: 8 bytes each) of the latest frame that had a view, for what a frame's step 0 looks up
    pub prev_rows: usize,
    pub prev_n: u32,
}

const _: () = assert!(core::mem::size_of::<G>() <= 0x1000);

#[inline(always)]
pub fn g() -> &'static mut G {
    unsafe { &mut *(R_G as *mut G) }
}

// ---------------------------------------------------------------------------------------------------------------------
// Reading and writing at an address.

#[inline(always)]
pub unsafe fn r8(a: usize) -> u32 {
    *(a as *const u8) as u32
}
#[inline(always)]
pub unsafe fn r16(a: usize) -> u32 {
    core::ptr::read_unaligned(a as *const u16) as u32
}
#[inline(always)]
pub unsafe fn ri16(a: usize) -> i32 {
    core::ptr::read_unaligned(a as *const i16) as i32
}
#[inline(always)]
pub unsafe fn r32(a: usize) -> u32 {
    core::ptr::read_unaligned(a as *const u32)
}
#[inline(always)]
pub unsafe fn ri32(a: usize) -> i32 {
    core::ptr::read_unaligned(a as *const i32)
}
#[inline(always)]
pub unsafe fn rf32(a: usize) -> f32 {
    core::ptr::read_unaligned(a as *const f32)
}
#[inline(always)]
pub unsafe fn w8(a: usize, v: u32) {
    *(a as *mut u8) = v as u8
}
#[inline(always)]
pub unsafe fn w16(a: usize, v: u32) {
    core::ptr::write_unaligned(a as *mut u16, v as u16)
}
#[inline(always)]
pub unsafe fn w32(a: usize, v: u32) {
    core::ptr::write_unaligned(a as *mut u32, v)
}
#[inline(always)]
pub unsafe fn wi32(a: usize, v: i32) {
    core::ptr::write_unaligned(a as *mut i32, v)
}

/// A slice of memory.
#[inline(always)]
pub unsafe fn bytes(a: usize, n: usize) -> &'static [u8] {
    core::slice::from_raw_parts(a as *const u8, n)
}
/// The NUL-ended string at `a`.
pub unsafe fn cstr_at(a: usize) -> &'static [u8] {
    let mut n = 0;
    while *((a + n) as *const u8) != 0 {
        n += 1;
    }
    bytes(a, n)
}

pub unsafe fn zero(a: usize, n: usize) {
    core::ptr::write_bytes(a as *mut u8, 0, n);
}

pub unsafe fn copy(dst: usize, src: usize, n: usize) {
    core::ptr::copy(src as *const u8, dst as *mut u8, n);
}

/// Copies `n` bytes between ranges that do not overlap. A string of up to 16 bytes is copied by two loads and stores that may
/// overlap each other, not by `memory.copy`, which a compiling runtime makes a call to the host.
#[inline(always)]
pub unsafe fn copy_apart(dst: usize, src: usize, n: usize) {
    use core::ptr::{read_unaligned as rd, write_unaligned as wr};
    if n > 16 {
        core::ptr::copy_nonoverlapping(src as *const u8, dst as *mut u8, n);
    } else if n >= 8 {
        let (a, b) = (rd(src as *const u64), rd((src + n - 8) as *const u64));
        wr(dst as *mut u64, a);
        wr((dst + n - 8) as *mut u64, b);
    } else if n >= 4 {
        let (a, b) = (rd(src as *const u32), rd((src + n - 4) as *const u32));
        wr(dst as *mut u32, a);
        wr((dst + n - 4) as *mut u32, b);
    } else if n > 0 {
        let (a, b) = (*(src as *const u8), *((src + n - 1) as *const u8));
        let m = *((src + n / 2) as *const u8);
        *(dst as *mut u8) = a;
        *((dst + n / 2) as *mut u8) = m;
        *((dst + n - 1) as *mut u8) = b;
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// The arenas: a permanent one for tables that live as long as the match, and a temporary one that is released in a stack
// order (a file read for a parse, scratch arrays).

/// Memory from the permanent arena, zeroed, 8-aligned.
pub unsafe fn alloc(n: usize) -> usize {
    let gg = g();
    if gg.arena_top == 0 {
        gg.arena_top = R_ARENA;
    }
    let a = (gg.arena_top + 7) & !7;
    gg.arena_top = a + n;
    if gg.arena_top > R_FE {
        core::arch::wasm32::unreachable();
    }
    zero(a, n);
    a
}

pub unsafe fn perm_reset(m: usize) {
    g().arena_top = m;
}

/// Memory from the temporary arena, not zeroed, 8-aligned.
pub unsafe fn tmp_alloc(n: usize) -> usize {
    let gg = g();
    if gg.tmp_top == 0 {
        gg.tmp_top = R_TMP;
    }
    let a = (gg.tmp_top + 7) & !7;
    gg.tmp_top = a + n;
    if gg.tmp_top > PM + PM_LEN {
        core::arch::wasm32::unreachable();
    }
    a
}
/// The bytes left in the permanent arena.
pub unsafe fn perm_left() -> usize {
    let gg = g();
    let top = if gg.arena_top == 0 { R_ARENA } else { gg.arena_top };
    R_FE.saturating_sub(top)
}
/// The bytes left in the temporary arena.
pub unsafe fn tmp_left() -> usize {
    let gg = g();
    let top = if gg.tmp_top == 0 { R_TMP } else { gg.tmp_top };
    (PM + PM_LEN).saturating_sub(top)
}
pub unsafe fn tmp_mark() -> usize {
    let gg = g();
    if gg.tmp_top == 0 {
        gg.tmp_top = R_TMP;
    }
    gg.tmp_top
}
pub unsafe fn tmp_release(m: usize) {
    g().tmp_top = m;
}

/// A stable sort of `n` rows of `size` bytes at `base` (n below 65536): a merge sort of an index array, then the rows are put in place
/// cycle by cycle through one spare row. `after(a, b)` is true when the row at `a` must come after the row at `b`.
pub unsafe fn sort_rows(base: usize, size: usize, n: usize, after: unsafe fn(usize, usize) -> bool) {
    if n < 2 {
        return;
    }
    let m = tmp_mark();
    let (mut a, mut b) = (tmp_alloc(n * 2), tmp_alloc(n * 2));
    for i in 0..n {
        w16(a + i * 2, i as u32);
    }
    let mut w = 1;
    while w < n {
        let mut s = 0;
        while s < n {
            let (mid, end) = ((s + w).min(n), (s + 2 * w).min(n));
            let (mut i, mut j, mut o) = (s, mid, s);
            while i < mid || j < end {
                let take_right = if i >= mid {
                    true
                } else if j >= end {
                    false
                } else {
                    after(base + r16(a + i * 2) as usize * size, base + r16(a + j * 2) as usize * size)
                };
                if take_right {
                    w16(b + o * 2, r16(a + j * 2));
                    j += 1;
                } else {
                    w16(b + o * 2, r16(a + i * 2));
                    i += 1;
                }
                o += 1;
            }
            s += 2 * w;
        }
        core::mem::swap(&mut a, &mut b);
        w *= 2;
    }
    // position i takes the row a[i]; a[i] is set to n once the position is done
    let spare = tmp_alloc(size);
    for i in 0..n {
        let mut src = r16(a + i * 2) as usize;
        if src == i || src == n {
            continue;
        }
        copy(spare, base + i * size, size);
        let mut pos = i;
        loop {
            w16(a + pos * 2, n as u32);
            if src == i {
                copy(base + pos * size, spare, size);
                break;
            }
            copy(base + pos * size, base + src * size, size);
            pos = src;
            src = r16(a + pos * 2) as usize;
        }
    }
    tmp_release(m);
}

// ---------------------------------------------------------------------------------------------------------------------
// Strings.

#[inline]
pub fn lc(c: u8) -> u8 {
    if c.wrapping_sub(b'A') < 26 {
        c + 32
    } else {
        c
    }
}

pub fn eq_ci(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len() && a.iter().zip(b).all(|(x, y)| lc(*x) == lc(*y))
}

/// Case-insensitive comparison, byte by byte after folding `A`-`Z`.
pub fn cmp_ci(a: &[u8], b: &[u8]) -> core::cmp::Ordering {
    let n = a.len().min(b.len());
    for i in 0..n {
        let (x, y) = (lc(a[i]), lc(b[i]));
        if x != y {
            return x.cmp(&y);
        }
    }
    a.len().cmp(&b.len())
}

pub fn starts_ci(s: &[u8], p: &[u8]) -> bool {
    s.len() >= p.len() && eq_ci(&s[..p.len()], p)
}

pub fn trim(s: &[u8]) -> &[u8] {
    let mut a = 0;
    let mut b = s.len();
    while a < b && s[a] <= b' ' {
        a += 1;
    }
    while b > a && s[b - 1] <= b' ' {
        b -= 1;
    }
    &s[a..b]
}

/// C `atoi` of the text: leading white space, an optional sign, then digits (32-bit wrapping).
pub fn atoi(s: &[u8]) -> i32 {
    let mut i = 0;
    while i < s.len() && (s[i] == b' ' || (9..=13).contains(&s[i])) {
        i += 1;
    }
    let mut neg = false;
    if i < s.len() && (s[i] == b'-' || s[i] == b'+') {
        neg = s[i] == b'-';
        i += 1;
    }
    let mut v = 0i32;
    while i < s.len() && s[i].wrapping_sub(b'0') <= 9 {
        v = v.wrapping_mul(10).wrapping_add((s[i] - b'0') as i32);
        i += 1;
    }
    if neg {
        v.wrapping_neg()
    } else {
        v
    }
}

/// C `atof` for plain decimals (sign, digits, a fraction); an exponent is read too.
pub fn atof(s: &[u8]) -> f64 {
    let mut i = 0;
    while i < s.len() && (s[i] == b' ' || (9..=13).contains(&s[i])) {
        i += 1;
    }
    let mut neg = false;
    if i < s.len() && (s[i] == b'-' || s[i] == b'+') {
        neg = s[i] == b'-';
        i += 1;
    }
    let mut v = 0f64;
    while i < s.len() && s[i].wrapping_sub(b'0') <= 9 {
        v = v * 10.0 + (s[i] - b'0') as f64;
        i += 1;
    }
    if i < s.len() && s[i] == b'.' {
        i += 1;
        let mut f = 0.1f64;
        while i < s.len() && s[i].wrapping_sub(b'0') <= 9 {
            v += (s[i] - b'0') as f64 * f;
            f *= 0.1;
            i += 1;
        }
    }
    if neg {
        -v
    } else {
        v
    }
}

/// A string builder over one slot of the ring of buffers, so that a few of them can be alive at once (a call's several
/// names). A slot is reused after `NAME_RING` builders.
pub struct Sb {
    p: usize,
    pub n: usize,
}

impl Sb {
    pub unsafe fn new() -> Sb {
        let gg = g();
        let slot = gg.ring % NAME_RING;
        gg.ring += 1;
        let p = R_STR + slot * NAME_SLOT;
        *(p as *mut u8) = 0;
        Sb { p, n: 0 }
    }
    pub unsafe fn c(&mut self, c: u8) -> &mut Sb {
        if self.n < NAME_SLOT - 1 {
            *((self.p + self.n) as *mut u8) = c;
            self.n += 1;
            *((self.p + self.n) as *mut u8) = 0;
        }
        self
    }
    pub unsafe fn s(&mut self, s: &[u8]) -> &mut Sb {
        // what `c` byte by byte leaves, copied at once; byte by byte when `s` lies over the slot (as `c` would read it)
        let k = s.len().min(NAME_SLOT - 1 - self.n);
        let (src, dst) = (s.as_ptr() as usize, self.p + self.n);
        if src < dst + k + 1 && dst < src + s.len() {
            for &c in s {
                self.c(c);
            }
            return self;
        }
        if k > 0 {
            copy_apart(dst, src, k);
            self.n += k;
            *((self.p + self.n) as *mut u8) = 0;
        }
        self
    }
    /// The bytes of `s` lower-cased.
    pub unsafe fn lower(&mut self, s: &[u8]) -> &mut Sb {
        // as `s`, without the copy (a byte written when it is read)
        let k = s.len().min(NAME_SLOT - 1 - self.n);
        let (src, dst) = (s.as_ptr() as usize, self.p + self.n);
        if src < dst + k + 1 && dst < src + s.len() {
            for &c in s {
                self.c(lc(c));
            }
            return self;
        }
        if k > 0 {
            for j in 0..k {
                *((dst + j) as *mut u8) = lc(*((src + j) as *const u8));
            }
            self.n += k;
            *((self.p + self.n) as *mut u8) = 0;
        }
        self
    }
    pub unsafe fn i(&mut self, v: i32) -> &mut Sb {
        // the digits from the last, then the sign, written at once
        let mut tmp = [0u8; 12];
        let mut k = tmp.len();
        let mut u = v.unsigned_abs();
        loop {
            k -= 1;
            tmp[k] = b'0' + (u % 10) as u8;
            u /= 10;
            if u == 0 {
                break;
            }
        }
        if v < 0 {
            k -= 1;
            tmp[k] = b'-';
        }
        self.s(&tmp[k..])
    }
    /// `v` as `digits` lower-case hexadecimal digits.
    pub unsafe fn hex(&mut self, v: u64, digits: usize) -> &mut Sb {
        let mut k = digits;
        while k > 0 {
            k -= 1;
            let d = ((v >> (4 * k)) & 15) as u8;
            self.c(if d < 10 { b'0' + d } else { b'a' + d - 10 });
        }
        self
    }
    /// The NUL-ended string's address, for a call.
    pub fn ptr(&self) -> i32 {
        self.p as i32
    }
    pub unsafe fn bytes(&self) -> &'static [u8] {
        bytes(self.p, self.n)
    }
}

/// The address of a NUL-ended copy of `s`.
pub unsafe fn cs(s: &[u8]) -> i32 {
    let mut b = Sb::new();
    b.s(s);
    b.ptr()
}

// ---------------------------------------------------------------------------------------------------------------------
// The hash of docs/trace-format.md, section 3 (`HB`): FNV-1a over 8-byte little-endian words, then single bytes.

pub fn hb(data: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    let mut i = 0;
    while i + 8 <= data.len() {
        let w = u64::from_le_bytes([data[i], data[i + 1], data[i + 2], data[i + 3], data[i + 4], data[i + 5], data[i + 6], data[i + 7]]);
        h = (h ^ w).wrapping_mul(0x100000001b3);
        i += 8;
    }
    while i < data.len() {
        h = (h ^ data[i] as u64).wrapping_mul(0x100000001b3);
        i += 1;
    }
    h
}

/// Whether a byte of the NUL-ended string at `q` is below 0x21 or above 0x7e, or is `%`. Eight bytes a step where the string is
/// plain: an aligned word holding the NUL lies in the memory as the NUL does, so reading past it is safe.
#[inline(never)]
unsafe fn needs_spelling(mut q: usize) -> bool {
    const ONES: u64 = 0x0101_0101_0101_0101;
    const HIGH: u64 = 0x8080_8080_8080_8080;
    loop {
        if q & 7 == 0 {
            let w = *(q as *const u64);
            // a byte below 0x21 (the NUL too), above 0x7e, or `%` (exact as to whether the word has one)
            let low = w.wrapping_sub(ONES * 0x21) & !w & HIGH;
            let high = (w.wrapping_add(ONES * (0x7f - 0x7e)) | w) & HIGH;
            let pc = w ^ (ONES * b'%' as u64);
            let pct = pc.wrapping_sub(ONES) & !pc & HIGH;
            if low | high | pct == 0 {
                q += 8;
                continue;
            }
            // the word's bytes one by one
            for _ in 0..8 {
                let c = *(q as *const u8);
                if c == 0 {
                    return false;
                }
                if c < 0x21 || c > 0x7e || c == b'%' {
                    return true;
                }
                q += 1;
            }
            continue;
        }
        let c = *(q as *const u8);
        if c == 0 {
            return false;
        }
        if c < 0x21 || c > 0x7e || c == b'%' {
            return true;
        }
        q += 1;
    }
}

/// The spelled copy of the NUL-ended string at `p` (spec section 2): a byte below 0x21 or above 0x7e, and `%`, become `%` and
/// two upper-case hexadecimal digits. The string itself when no byte needs it; else a copy in a slot of the ring.
pub unsafe fn spell(p: i32) -> i32 {
    if !needs_spelling(p as usize) {
        return p;
    }
    let mut b = Sb::new();
    let mut q = p as usize;
    loop {
        let c = *(q as *const u8);
        if c == 0 {
            break;
        }
        if c < 0x21 || c > 0x7e || c == b'%' {
            b.c(b'%');
            let h = b"0123456789ABCDEF";
            b.c(h[(c >> 4) as usize]);
            b.c(h[(c & 15) as usize]);
        } else {
            b.c(c);
        }
        q += 1;
    }
    b.ptr()
}

// ---------------------------------------------------------------------------------------------------------------------
// Texts in code: the window holds the module's data, and it is small. A text written with `text!` is not data: its bytes are the
// immediates of the stores that write it into a string buffer (a slot of the ring), 8 at a time.

/// The `i`th group of 8 bytes of `s` (little endian, zero padded after its end).
pub const fn chunk8(s: &[u8], i: usize) -> u64 {
    let mut v = 0u64;
    let mut k = 0;
    while k < 8 {
        let at = i * 8 + k;
        if at < s.len() {
            v |= (s[at] as u64) << (8 * k);
        }
        k += 1;
    }
    v
}

/// Writes the groups of 8 bytes of the text `$s` (and its NUL) at `$dst`, as stores of constants, for the group numbers `$k`.
#[macro_export]
macro_rules! emit_chunks {
    ($dst:expr, $s:literal; $($k:literal)*) => {
        $(
            if $k * 8 <= $s.len() {
                const V: u64 = $crate::mem::chunk8($s.as_bytes(), $k);
                core::ptr::write_volatile(($dst + $k * 8) as *mut u64, V);
            }
        )*
    };
}

/// A text of the module's code as a byte string in a buffer of the ring (valid for the next 64 buffers made). At most 319 bytes.
#[macro_export]
macro_rules! text {
    ($s:literal) => {{
        const _: () = assert!($s.len() < 320);
        let mut sb = $crate::mem::Sb::new();
        let dst = sb.ptr() as usize;
        $crate::emit_chunks!(dst, $s; 0 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15 16 17 18 19 20 21 22 23 24 25 26 27 28 29 30 31 32 33 34 35 36 37 38 39);
        sb.n = $s.len();
        sb.bytes()
    }};
}
