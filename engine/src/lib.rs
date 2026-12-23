#![no_std]

use core::ptr::{read_unaligned, read_volatile, write_bytes, write_unaligned};

#[link(wasm_import_module = "engine_host")]
extern "C" {
    #[link_name = "Fail"]
    fn host_fail(msg: u32, len: u32);
    #[link_name = "Log"]
    fn host_log(msg: u32, len: u32);
    #[link_name = "TestMode"]
    fn host_test_mode() -> i32;
}

#[no_mangle]
pub static mut g_game: u32 = 0;
#[no_mangle]
pub static mut g_simGlobals: u32 = 0;
#[no_mangle]
pub static mut g_blockBase: u32 = 0;

// The block's head (docs/module-abi.md, section 19)
const H_TOP: u32 = 0x00; // the allocator's: the bump offset (0 until the first call)
const H_LARGE: u32 = 0x04; // the allocator's: the free list of the large chunks, a block offset
const H_MERGED: u32 = 0x08; // the allocator's: 1 after a `defrag` until the next free, 0 otherwise
const H_MAIN: u32 = 0x10;
const H_LOAD: u32 = 0x14;
const H_SIZE: u32 = 0x18;
const H_DEPTH: u32 = 0x20;
const H_FILL: u32 = 0x24;
const H_MARK: u32 = 0x28;
const H_QUEUE: u32 = 0x2c;
const H_ARENA: u32 = 0x30;
// btm's own (specs/engine.md, section 3): 0 for the kit's sizes
const H_QUEUE_RECORDS: u32 = 0x34;
const H_ARENA_BYTES: u32 = 0x38;

// The data records (kit:layout.json)
const GAME_TICKS: u32 = 232007;
const SIM_RANDOM_SEED: u32 = 48172;

const LOAD_BASE: u32 = 0x1010_0000;
const LOAD_SIZE: u64 = 67_108_864;
const QUEUE_RECORDS: u32 = 4096;
const ARENA_BYTES: u32 = 2_097_152;
const BLOCK_CEILING: u32 = 268_435_456;

// The allocator. Every allocation is a chunk: a header of 16 bytes (the chunk's size, the size last asked for, a tag that holds
// the chunk's address while it is live, the next free chunk) and the payload. The head's words 0x00 and 0x04 are the bump offset
// and the large free list; the free chunks of up to MAX_SMALL bytes are in 128 lists, one for each size, whose heads follow the head.
const BINS: u32 = 64;
const NBINS: u32 = 128;
const FIRST_TOP: u32 = BINS + 4 * NBINS;
const HEADER: u32 = 16;
const MIN_CHUNK: u32 = 24;
const MAX_SMALL: u32 = MIN_CHUNK + 8 * (NBINS - 1);
const LIVE: u32 = 0x4556_494c;
const FREE: u32 = 0x4552_4546;

static MSG_QUEUE_FULL: &[u8] = b"The sim event queue is full.";
static MSG_QUEUE_NONE: &[u8] = b"The sim event queue does not exist.";
static MSG_ARENA_FULL: &[u8] = b"The sim radar arena is full.";
static MSG_ARENA_NONE: &[u8] = b"The sim radar arena does not exist.";
static MSG_LOAD_OUTSIDE: &[u8] = b"load_data: LoadAlloc outside a load";
static MSG_LOAD_FULL: &[u8] = b"load_data: the region is full";

#[inline(always)]
fn rd(a: u32) -> u32 {
    unsafe { read_unaligned(a as *const u32) }
}

#[inline(always)]
fn wr(a: u32, v: u32) {
    unsafe { write_unaligned(a as *mut u32, v) }
}

#[inline(always)]
fn wr16(a: u32, v: u16) {
    unsafe { write_unaligned(a as *mut u16, v) }
}

fn zero(a: u32, n: u32) {
    if n != 0 {
        unsafe { write_bytes(a as *mut u8, 0, n as usize) }
    }
}

/// A size the host may give in the head, or the kit's when the word is 0.
fn size_word(at: u32, stock: u32) -> u32 {
    match rd(at) {
        0 => stock,
        n => n,
    }
}

fn base() -> u32 {
    unsafe { read_volatile(&raw const g_blockBase) }
}

/// Ends the run with the message: the host does not return from `Fail`.
fn fail(msg: &[u8]) {
    unsafe {
        host_log(msg.as_ptr() as u32, msg.len() as u32);
        host_fail(msg.as_ptr() as u32, msg.len() as u32);
    }
}

/// A message built from parts: texts and decimal numbers.
struct Msg {
    buf: [u8; 192],
    len: usize,
}

impl Msg {
    fn new() -> Msg {
        Msg { buf: [0; 192], len: 0 }
    }
    fn text(&mut self, s: &[u8]) -> &mut Msg {
        for &c in s {
            if self.len < self.buf.len() {
                self.buf[self.len] = c;
                self.len += 1;
            }
        }
        self
    }
    fn num(&mut self, mut v: u32) -> &mut Msg {
        let mut d = [0u8; 10];
        let mut n = 0;
        loop {
            d[n] = b'0' + (v % 10) as u8;
            n += 1;
            v /= 10;
            if v == 0 {
                break;
            }
        }
        while n > 0 {
            n -= 1;
            let c = [d[n]];
            self.text(&c);
        }
        self
    }
    fn fail(&self) {
        fail(&self.buf[..self.len]);
    }
}

fn fail_out_of_memory(b: u32) {
    Msg::new()
        .text(b"sim block: out of memory, the match setup's block size is too small (size ")
        .num(rd(b + H_SIZE))
        .text(b", ceiling ")
        .num(BLOCK_CEILING)
        .text(b")")
        .fail();
}

fn fail_outside(name: &[u8]) {
    Msg::new().text(b"import ").text(name).text(b": the pointer is outside the sim block").fail();
}

fn round8(v: u32) -> u64 {
    (v as u64 + 7) & !7
}

fn bin_slot(b: u32, chunk: u32) -> u32 {
    b + BINS + 4 * ((chunk - MIN_CHUNK) / 8)
}

/// Puts a free chunk on its list.
fn push_free(b: u32, c: u32, size: u32) {
    wr(c, size);
    wr(c + 4, 0);
    wr(c + 8, FREE ^ c);
    let slot = if size <= MAX_SMALL { bin_slot(b, size) } else { b + H_LARGE };
    wr(c + 12, rd(slot));
    wr(slot, c - b);
}

/// A free chunk of at least `chunk` bytes taken off its list, or 0.
fn take_free(b: u32, chunk: u32) -> u32 {
    if chunk <= MAX_SMALL {
        let slot = bin_slot(b, chunk);
        let head = rd(slot);
        if head != 0 {
            let c = b + head;
            wr(slot, rd(c + 12));
            return c;
        }
    }
    let mut prev = b + H_LARGE;
    let mut at = rd(prev);
    while at != 0 {
        let c = b + at;
        if rd(c) >= chunk {
            wr(prev, rd(c + 12));
            return c;
        }
        prev = c + 12;
        at = rd(prev);
    }
    0
}

/// A free chunk of a size above `chunk` taken off the lists of one size each, the smallest there is, or 0. Asked only when the block
/// has no other room, and after `defrag`: a chunk taken from between free neighbours would keep them from being merged.
fn take_larger(b: u32, chunk: u32) -> u32 {
    let mut size = chunk + 8;
    while size <= MAX_SMALL {
        let slot = bin_slot(b, size);
        let head = rd(slot);
        if head != 0 {
            let c = b + head;
            wr(slot, rd(c + 12));
            return c;
        }
        size += 8;
    }
    0
}

/// Merges every run of neighbouring free chunks and gives the free space back to the lists (the last one to the bump offset): the
/// chunks lie one after the other from FIRST_TOP to the bump offset, each with its size in its first word. Run only when a request
/// found no space, so that a block with room left in pieces holds what it has room for.
fn defrag(b: u32) {
    let top = b + rd(b + H_TOP);
    // the walk is checked first: a header that is not a chunk leaves the lists as they are
    let mut at = b + FIRST_TOP;
    while at < top {
        let held = rd(at);
        if held < MIN_CHUNK || held & 7 != 0 || at as u64 + held as u64 > top as u64 {
            return;
        }
        at += held;
    }
    let mut i = 0;
    while i < NBINS {
        wr(b + BINS + 4 * i, 0);
        i += 1;
    }
    wr(b + H_LARGE, 0);
    let mut at = b + FIRST_TOP;
    let mut run = 0;
    let mut run_len = 0u32;
    while at < top {
        let held = rd(at);
        if rd(at + 8) == FREE ^ at {
            if run == 0 {
                run = at;
            }
            run_len += held;
        } else if run != 0 {
            push_free(b, run, run_len);
            run = 0;
            run_len = 0;
        }
        at += held;
    }
    if run != 0 {
        wr(b + H_TOP, run - b);
    }
    wr(b + H_MERGED, 1);
}

fn alloc(size: u32) -> u32 {
    let b = base();
    if rd(b + H_TOP) == 0 {
        wr(b + H_TOP, FIRST_TOP);
    }
    let payload = round8(size).max(8);
    let want = payload + HEADER as u64;
    let limit = rd(b + H_SIZE) as u64;
    if want > limit {
        fail_out_of_memory(b);
        return 0;
    }
    let want = want as u32;
    let mut c = take_free(b, want);
    if c == 0 && rd(b + H_TOP) as u64 + want as u64 > limit {
        // with nothing freed since the last pass there is nothing to merge
        if rd(b + H_MERGED) == 0 {
            defrag(b);
            c = take_free(b, want);
        }
        if c == 0 && rd(b + H_TOP) as u64 + want as u64 > limit {
            c = take_larger(b, want);
        }
    }
    let mut held = want;
    if c != 0 {
        held = rd(c);
        if held - want >= MIN_CHUNK {
            push_free(b, c + want, held - want);
            held = want;
        }
    } else {
        let top = rd(b + H_TOP);
        if top as u64 + want as u64 > limit {
            fail_out_of_memory(b);
            return 0;
        }
        c = b + top;
        wr(b + H_TOP, top + want);
    }
    wr(c, held);
    wr(c + 4, size);
    wr(c + 8, LIVE ^ c);
    wr(c + 12, 0);
    zero(c + HEADER, held - HEADER);
    c + HEADER
}

/// The chunk of a live allocation, or 0 for an address that is none.
fn live_chunk(b: u32, p: u32) -> u32 {
    let top = rd(b + H_TOP);
    if top == 0 || p & 7 != 0 || p < b + FIRST_TOP + HEADER || p as u64 >= b as u64 + top as u64 {
        return 0;
    }
    let c = p - HEADER;
    if rd(c + 8) != LIVE ^ c {
        return 0;
    }
    let held = rd(c);
    if held < MIN_CHUNK || held & 7 != 0 || c as u64 + held as u64 > b as u64 + top as u64 {
        return 0;
    }
    c
}

fn outside(b: u32, p: u32) -> bool {
    p < b || p as u64 >= b as u64 + rd(b + H_SIZE) as u64
}

fn release(b: u32, c: u32) {
    let held = rd(c);
    wr(b + H_MERGED, 0);
    if c + held == b + rd(b + H_TOP) {
        wr(c + 8, FREE ^ c);
        wr(b + H_TOP, c - b);
    } else {
        push_free(b, c, held);
    }
}

#[no_mangle]
pub extern "C" fn GameRand(stream: i32) -> i32 {
    let b = base();
    let at = match stream {
        0 => b + H_MAIN,
        1 => b + H_LOAD,
        _ => return 0,
    };
    let w = rd(at).wrapping_mul(214013).wrapping_add(2531011);
    wr(at, w);
    ((w >> 16) & 0x7fff) as i32
}

#[no_mangle]
pub extern "C" fn RandomInt(range: i32) -> i32 {
    if range < 2 {
        return 0;
    }
    let at = unsafe { read_volatile(&raw const g_simGlobals) } + SIM_RANDOM_SEED;
    let g = rd(at);
    let q = g / 127773;
    let mut t = g.wrapping_mul(16807).wrapping_sub(q.wrapping_mul(2147483647));
    if (t as i32) <= 0 {
        t = t.wrapping_add(2147483647);
    }
    wr(at, t);
    (t % range as u32) as i32
}

#[no_mangle]
pub extern "C" fn SimAlloc(size: u32) -> u32 {
    alloc(size)
}

#[no_mangle]
pub extern "C" fn SimFree(p: u32) {
    if p == 0 {
        return;
    }
    let b = base();
    if outside(b, p) {
        fail_outside(b"SimFree");
        return;
    }
    let c = live_chunk(b, p);
    if c != 0 {
        release(b, c);
    }
}

#[no_mangle]
pub extern "C" fn SimRealloc(p: u32, size: u32) -> u32 {
    if p == 0 {
        return alloc(size);
    }
    let b = base();
    if outside(b, p) {
        fail_outside(b"SimRealloc");
        return 0;
    }
    let c = live_chunk(b, p);
    if c == 0 {
        return 0;
    }
    if size == 0 {
        release(b, c);
        return 0;
    }
    let asked = rd(c + 4);
    let held = rd(c);
    let want = round8(size).max(8) + HEADER as u64;
    if want <= held as u64 {
        // it fits where it is: what the allocation did not hold before reads 0
        if size > asked {
            zero(p + asked, size - asked);
        }
        wr(c + 4, size);
        return p;
    }
    let top = rd(b + H_TOP);
    if c + held == b + top {
        // the last chunk grows into the bump space
        if want <= rd(b + H_SIZE) as u64 && top as u64 - held as u64 + want <= rd(b + H_SIZE) as u64 {
            let new = want as u32;
            wr(b + H_TOP, top - held + new);
            wr(c, new);
            wr(c + 4, size);
            zero(p + asked, new - HEADER - asked);
            return p;
        }
    }
    let q = alloc(size);
    if q == 0 {
        return 0;
    }
    let keep = if asked < size { asked } else { size };
    unsafe { core::ptr::copy_nonoverlapping(p as *const u8, q as *mut u8, keep as usize) };
    release(b, c);
    q
}

#[no_mangle]
pub extern "C" fn LoadAlloc(size: u32) -> u32 {
    let b = base();
    if rd(b + H_DEPTH) == 0 {
        fail(MSG_LOAD_OUTSIDE);
        return 0;
    }
    let n = round8(size).max(8);
    let fill = rd(b + H_FILL);
    if fill as u64 + n > LOAD_SIZE {
        fail(MSG_LOAD_FULL);
        return 0;
    }
    zero(LOAD_BASE + fill, n as u32);
    wr(b + H_FILL, fill + n as u32);
    LOAD_BASE + fill
}

#[no_mangle]
pub extern "C" fn LoadBegin(kind: i32) {
    unsafe { read_volatile(&raw const KEEP) };
    let b = base();
    let depth = rd(b + H_DEPTH);
    if depth == 0 && kind == 1 && rd(b + H_MARK) > 0 {
        wr(b + H_FILL, rd(b + H_MARK));
    }
    wr(b + H_DEPTH, depth + 1);
}

#[no_mangle]
pub extern "C" fn LoadEnd(kind: i32) {
    let b = base();
    let depth = rd(b + H_DEPTH);
    if depth == 0 {
        return;
    }
    wr(b + H_DEPTH, depth - 1);
    if depth == 1 && kind == 0 {
        wr(b + H_MARK, rd(b + H_FILL));
    }
}

fn game_tick() -> u32 {
    let g = unsafe { read_volatile(&raw const g_game) };
    if g == 0 {
        0
    } else {
        rd(g + GAME_TICKS)
    }
}

#[no_mangle]
pub extern "C" fn RecordSimEvent(kind: u32, flags: u32, args: u32, count: u32) {
    if kind == 0 || kind == 24 || kind > 35 || (count > 0 && args == 0) {
        return;
    }
    let b = base();
    let qo = rd(b + H_QUEUE);
    if qo == 0 {
        if unsafe { host_test_mode() } != 0 {
            fail(MSG_QUEUE_NONE);
        }
        return;
    }
    let q = b + qo;
    let (head, tail) = (rd(q), rd(q + 4));
    let need = (count as u64).div_ceil(6).max(1);
    let records = size_word(b + H_QUEUE_RECORDS, QUEUE_RECORDS);
    if tail.wrapping_sub(head) as u64 + need > records as u64 {
        if unsafe { host_test_mode() } != 0 {
            fail(MSG_QUEUE_FULL);
        } else {
            wr(q + 8, rd(q + 8).wrapping_add(1));
        }
        return;
    }
    let tick = game_tick();
    let mut t = tail;
    for r in 0..need as u32 {
        let rec = q + 16 + (t % records) * 32;
        wr16(rec, kind as u16);
        wr16(rec + 2, if r == 0 { flags as u16 } else { flags as u16 | 0x8000 });
        wr(rec + 4, tick);
        for j in 0..6u32 {
            let i = 6 * r + j;
            wr(rec + 8 + 4 * j, if i < count { rd(args + 4 * i) } else { 0 });
        }
        t = t.wrapping_add(1);
    }
    wr(q + 4, t);
}

#[no_mangle]
pub extern "C" fn SimCaptureAlloc(bytes: u32, offset: u32) -> u32 {
    if offset == 0 {
        return 0;
    }
    let b = base();
    let ao = rd(b + H_ARENA);
    if ao == 0 {
        if unsafe { host_test_mode() } != 0 {
            fail(MSG_ARENA_NONE);
        }
        return 0;
    }
    let a = b + ao;
    let used = rd(a);
    let n = round8(bytes);
    if used as u64 + n > size_word(b + H_ARENA_BYTES, ARENA_BYTES) as u64 {
        if unsafe { host_test_mode() } != 0 {
            fail(MSG_ARENA_FULL);
        } else {
            wr(a + 4, rd(a + 4).wrapping_add(1));
        }
        return 0;
    }
    let at = a + 16 + used;
    zero(at, n as u32);
    wr(offset, used);
    wr(a, used + n as u32);
    at
}

// The network group, as outside a net game: nothing is sent and nothing is written.
#[no_mangle]
pub extern "C" fn BroadcastPlayerInfo() {}
#[no_mangle]
pub extern "C" fn SendNewUnit(_unit: u32) {}
#[no_mangle]
pub extern "C" fn SendBuilderLink(_builder: u32, _constructed: u32) {}
#[no_mangle]
pub extern "C" fn SendUnitKilled(_unit: u32, _severity: i32, _wreckage: i32, _kill: i32) {}
#[no_mangle]
pub extern "C" fn SendUnitDamage(_source: u32, _target: u32, _amount: i32, _kind: i32, _extra: i32) {}
#[no_mangle]
pub extern "C" fn SendAttach(_unit: u32, _carrier: u32, _piece: i32, _mode: i32) {}
#[no_mangle]
pub extern "C" fn SendOwnershipTransfer(_unit: u32, _owner: u32) {}
#[no_mangle]
pub extern "C" fn SendActivateFlags(_unit: u32) {}
#[no_mangle]
pub extern "C" fn SendWeaponFire(_shooter: u32, _slot: u32, _target: u32, _origin: u32, _aim: u32) {}
#[no_mangle]
pub extern "C" fn SendWeaponFireAt(_weapon: i32, _origin: u32, _aim: u32) {}
#[no_mangle]
pub extern "C" fn SendProjectileDetonated(_attacker: u32, _projectile: u32) {}
#[no_mangle]
pub extern "C" fn SendFeatureHit(_weapon: u32, _x: i32, _z: i32) {}
#[no_mangle]
pub extern "C" fn SendFeatureKilled(_x: i32, _z: i32) {}
#[no_mangle]
pub extern "C" fn SendFeatureBurning(_x: i32, _z: i32) {}
#[no_mangle]
pub extern "C" fn SendFeatureReclaimed(_reclaimer: u32, _x: i32, _z: i32) {}
#[no_mangle]
pub extern "C" fn SendScriptCall(_unit: u32, _index: i32, _argc: i32, _a0: i32, _a1: i32, _a2: i32, _a3: i32) -> i32 {
    0
}
#[no_mangle]
pub extern "C" fn SendScriptCallByName(_unit: u32, _name: u32, _argc: i32, _a0: i32, _a1: i32, _a2: i32, _a3: i32) -> i32 {
    0
}
#[no_mangle]
pub extern "C" fn SendShareMetal(_from: i32, _to: i32, _amount: f32) {}
#[no_mangle]
pub extern "C" fn SendShareEnergy(_from: i32, _to: i32, _amount: f32) {}
#[no_mangle]
pub extern "C" fn SendShareMapInfo(_from: i32, _to: i32) {}
#[no_mangle]
pub extern "C" fn BroadcastPlayerEconomy(_player: u32) {}
#[no_mangle]
pub extern "C" fn SendUnitStates(_owner: u32) {}

// Not observable: keeps the table import and element segment ABI 9.1 requires; the one entry is the first slot's.
static KEEP: [extern "C" fn(i32) -> i32; 1] = [GameRand];

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}
