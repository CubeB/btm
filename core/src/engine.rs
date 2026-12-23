//! Hosting the engine module (`specs/engine.md`, `docs/module-abi.md` section 19) in the gate groups that run on the interpreter of
//! `loader.rs` (`rand`, `events`, `host`): the `engine_host` imports it needs, the block it works in and the calls of its slots.
//! The play mode has its own machine (`play/machine.rs`) and the same words.
use crate::loader::Loader;
use std::collections::HashMap;
use wasmi::{AsContextMut, Caller, Func, Linker, Memory, Val};

/// The words of the block's head (`docs/module-abi.md`, section 19, "The block's head").
pub const HEAD_MAIN: u32 = 0x10;
pub const HEAD_LOAD: u32 = 0x14;
pub const HEAD_SIZE: u32 = 0x18;
pub const HEAD_DEPTH: u32 = 0x20;
pub const HEAD_FILL: u32 = 0x24;
pub const HEAD_MARK: u32 = 0x28;
pub const HEAD_QUEUE: u32 = 0x2c;
pub const HEAD_ARENA: u32 = 0x30;
/// btm's own (`specs/engine.md`, section 3): the queue's records and the arena's bytes, 0 for the kit's sizes.
pub const HEAD_QUEUE_RECORDS: u32 = 0x34;
pub const HEAD_ARENA_BYTES: u32 = 0x38;

pub const LOAD_PROCESS: i32 = 0;
pub const LOAD_MATCH: i32 = 1;
pub const LOAD_RELOAD: i32 = 2;
pub const QUEUE_RECORDS: u32 = 4096;
pub const QUEUE_BYTES: u32 = 131088;
pub const ARENA_BYTES: u32 = 2097168;
pub const NAME: &str = "engine";

/// What the host keeps of the engine module.
#[derive(Default)]
pub struct EngineState {
    pub mem: Option<Memory>,
    /// the message of the `Fail` call that ended the run, until the host takes it
    pub failure: Option<String>,
    /// `TestMode`'s answer
    pub test_mode: bool,
    pub funcs: HashMap<String, Func>,
    /// the addresses of the data words `g_game`, `g_simGlobals` and `g_blockBase`
    pub words: [u32; 3],
    pub block_base: u32,
    pub game: u32,
    pub sim: u32,
}

pub trait HasEngine {
    fn eng(&mut self) -> &mut EngineState;
}

fn text(c: &mut Caller<'_, impl HasEngine>, at: i32, len: i32) -> String {
    let mem = c.data_mut().eng().mem;
    let bytes = mem.map(|m| m.data(&*c)).unwrap_or(&[]);
    let (a, n) = (at as u32 as usize, len as u32 as usize);
    String::from_utf8_lossy(bytes.get(a..a.saturating_add(n)).unwrap_or(&[])).into_owned()
}

/// Defines the `engine_host` group (`docs/module-abi.md`, section 19, "What it imports").
pub fn define_host<T: HasEngine + 'static>(linker: &mut Linker<T>) -> Result<(), wasmi::Error> {
    linker.func_wrap("engine_host", "Fail", |mut c: Caller<'_, T>, at: i32, len: i32| -> Result<(), wasmi::Error> {
        let msg = text(&mut c, at, len);
        let st = c.data_mut().eng();
        if st.failure.is_none() {
            st.failure = Some(msg.clone());
        }
        Err(wasmi::Error::new(msg))
    })?;
    linker.func_wrap("engine_host", "Log", |mut c: Caller<'_, T>, at: i32, len: i32| {
        let msg = text(&mut c, at, len);
        eprintln!("engine: {msg}");
    })?;
    linker.func_wrap("engine_host", "TestMode", |mut c: Caller<'_, T>| -> i32 { c.data_mut().eng().test_mode as i32 })?;
    Ok(())
}

/// The class of a refusal the module made through `Fail` (section 19, "Its refusals"): an import's refusal when the text starts
/// `import `, any other a fatal error.
pub fn failure_class(msg: &str) -> &'static str {
    if msg.starts_with("import ") {
        "import"
    } else {
        "fatal"
    }
}

/// Takes the engine's slots and data words from the loaded module.
pub fn attach<T: HasEngine + 'static>(l: &mut Loader<T>) {
    let Some(m) = l.modules.get(NAME) else { return };
    let instance = m.instance;
    let words: Vec<(String, u32)> = m.data_words.clone();
    let mut funcs = HashMap::new();
    for e in l.manifest.as_ref().map(|m| m.modules.iter().filter(|e| e.name == NAME).flat_map(|e| e.exports.clone()).collect::<Vec<_>>()).unwrap_or_default() {
        if let Some(wasmi::Extern::Func(f)) = instance.get_export(&l.store, &e) {
            funcs.insert(e, f);
        }
    }
    let st = l.store.data_mut().eng();
    st.funcs = funcs;
    st.mem = l.memory;
    for (n, a) in words {
        match n.as_str() {
            "g_game" => st.words[0] = a,
            "g_simGlobals" => st.words[1] = a,
            "g_blockBase" => st.words[2] = a,
            _ => {}
        }
    }
}

/// Calls a slot of the engine module with the data words written first. The result is the slot's, 0 for a slot with none.
pub fn call<T: HasEngine + 'static>(c: &mut impl AsContextMut<Data = T>, slot: &str, args: &[i32]) -> Result<i32, wasmi::Error> {
    let (f, mem, words, vals) = {
        let mut cx = c.as_context_mut();
        let st = cx.data_mut().eng();
        let Some(f) = st.funcs.get(slot).copied() else { return Err(wasmi::Error::new(format!("engine: no slot {slot}"))) };
        (f, st.mem, st.words, [st.game, st.sim, st.block_base])
    };
    if let Some(mem) = mem {
        let bytes = mem.data_mut(&mut *c);
        for (a, v) in words.iter().zip(vals) {
            let a = *a as usize;
            if a + 4 <= bytes.len() {
                bytes[a..a + 4].copy_from_slice(&v.to_le_bytes());
            }
        }
    }
    let params: Vec<Val> = args.iter().map(|v| Val::I32(*v)).collect();
    let mut out = [Val::I32(0)];
    let n = f.ty(&*c).results().len();
    f.call(&mut *c, &params, &mut out[..n])?;
    Ok(match out[0] {
        Val::I32(v) if n > 0 => v,
        _ => 0,
    })
}

pub fn with_eng<T: HasEngine + 'static, R>(c: &mut impl AsContextMut<Data = T>, f: impl FnOnce(&mut EngineState) -> R) -> R {
    let mut cx = c.as_context_mut();
    f(cx.data_mut().eng())
}

/// The bytes of the memory.
pub fn bytes<'a, T: HasEngine + 'static>(c: &'a mut impl AsContextMut<Data = T>) -> &'a mut [u8] {
    let mem = with_eng(c, |e| e.mem).expect("the engine's memory");
    mem.data_mut(c)
}

pub fn rd32<T: HasEngine + 'static>(c: &mut impl AsContextMut<Data = T>, a: u32) -> u32 {
    let m = bytes(c);
    m.get(a as usize..a as usize + 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]])).unwrap_or(0)
}

pub fn wr32<T: HasEngine + 'static>(c: &mut impl AsContextMut<Data = T>, a: u32, v: u32) {
    let m = bytes(c);
    if let Some(b) = m.get_mut(a as usize..a as usize + 4) {
        b.copy_from_slice(&v.to_le_bytes());
    }
}

/// Starts a block as the core does (`specs/engine-core-transition.md`, section 2, "The engine module"): the head words the host owns,
/// then the game record, the simulation globals record, the queue and the arena through the module's `SimAlloc`, with their offsets in
/// the head. `loads` are the three load words of the last block, 0 for the first.
pub fn start_block<T: HasEngine + 'static>(
    c: &mut impl AsContextMut<Data = T>,
    block_base: u32,
    block_size: u32,
    game_size: u32,
    sim_size: u32,
    loads: [u32; 3],
    streams: u32,
) -> Result<(), String> {
    {
        let mut cx = c.as_context_mut();
        let st = cx.data_mut().eng();
        st.block_base = block_base;
        st.game = 0;
        st.sim = 0;
    }
    wr32(c, block_base + HEAD_MAIN, streams);
    wr32(c, block_base + HEAD_LOAD, streams);
    wr32(c, block_base + HEAD_SIZE, block_size);
    for (i, w) in [HEAD_DEPTH, HEAD_FILL, HEAD_MARK].iter().enumerate() {
        wr32(c, block_base + w, loads[i]);
    }
    let game = sim_alloc(c, game_size)?;
    with_eng(c, |e| e.game = game);
    let sim = sim_alloc(c, sim_size)?;
    with_eng(c, |e| e.sim = sim);
    let queue = sim_alloc(c, QUEUE_BYTES)?;
    let arena = sim_alloc(c, ARENA_BYTES)?;
    wr32(c, block_base + HEAD_QUEUE, queue - block_base);
    wr32(c, block_base + HEAD_ARENA, arena - block_base);
    Ok(())
}

/// `SimAlloc` for the host's own records, which the module's allocator places as it places every other.
pub fn sim_alloc<T: HasEngine + 'static>(c: &mut impl AsContextMut<Data = T>, n: u32) -> Result<u32, String> {
    call(c, "SimAlloc", &[n as i32]).map(|a| a as u32).map_err(|e| with_eng(c, |s| s.failure.clone()).unwrap_or_else(|| e.to_string()))
}

pub const MANIFEST: &str = include_str!("play/manifest.json");
pub const MODULE: &[u8] = include_bytes!("../modules/engine.wasm");

/// The block of the gate's groups: the manifest's, from its base.
pub struct Group {
    pub eng: EngineState,
}

impl HasEngine for Group {
    fn eng(&mut self) -> &mut EngineState {
        &mut self.eng
    }
}

/// A run of the `rand` or `events` group: the module loaded as the first entry of the game manifest, over a memory of the manifest's
/// size, with a block started as a match starts one.
pub fn group_rig(test_mode: bool, streams: u32) -> Result<Loader<Group>, String> {
    let mut l = Loader::new(Group { eng: EngineState { test_mode, ..Default::default() } });
    l.set_manifest(MANIFEST.as_bytes()).map_err(|e| e.json())?;
    l.create_memory().map_err(|e| e.json())?;
    let (base, size) = {
        let m = l.manifest.as_ref().ok_or("no manifest")?;
        (m.block_base.ok_or("no block")? as u32, m.block_size as u32)
    };
    l.store.data_mut().eng.mem = l.memory;
    l.load(NAME, MODULE, false, define_host::<Group>).map_err(|e| e.json())?;
    attach(&mut l);
    start_block(&mut l.store, base, size, crate::play::layout_gen::Game::SIZE, crate::play::layout_gen::SimGlobals::SIZE, [0; 3], streams)?;
    Ok(l)
}

/// The word of the generator of `RandomInt`: `SimGlobals.g_randomSeed`.
pub fn seed_addr<T: HasEngine + 'static>(c: &mut impl AsContextMut<Data = T>) -> u32 {
    with_eng(c, |e| e.sim) + crate::play::layout_gen::SimGlobals::g_randomSeed
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rig() -> Loader<Group> {
        group_rig(true, 1).expect("the rig")
    }

    fn slot(l: &mut Loader<Group>, name: &str, args: &[i32]) -> i32 {
        call(&mut l.store, name, args).unwrap_or_else(|e| panic!("{name}: {e}"))
    }

    fn failure(l: &mut Loader<Group>, name: &str, args: &[i32]) -> String {
        assert!(call(&mut l.store, name, args).is_err(), "{name} did not fail");
        l.store.data_mut().eng.failure.take().expect("a message")
    }

    #[test]
    fn allocations_are_zeroed_distinct_and_aligned() {
        let mut l = rig();
        let (a, b) = (slot(&mut l, "SimAlloc", &[0]) as u32, slot(&mut l, "SimAlloc", &[13]) as u32);
        assert!(a != 0 && b != 0 && a != b && a % 8 == 0 && b % 8 == 0);
        bytes(&mut l.store)[b as usize..b as usize + 13].fill(7);
        slot(&mut l, "SimFree", &[b as i32]);
        // a second free does nothing, and the freed bytes come back zeroed
        slot(&mut l, "SimFree", &[b as i32]);
        let c = slot(&mut l, "SimAlloc", &[13]) as u32;
        assert!(bytes(&mut l.store)[c as usize..c as usize + 13].iter().all(|x| *x == 0));
        // null and a dead address inside the block change nothing
        slot(&mut l, "SimFree", &[0]);
        slot(&mut l, "SimFree", &[(a + 4) as i32]);
        assert_eq!(slot(&mut l, "SimRealloc", &[(a + 4) as i32, 8]), 0);
    }

    #[test]
    fn free_and_realloc_outside_the_block_are_refused() {
        let mut l = rig();
        assert_eq!(failure(&mut l, "SimFree", &[16]), "import SimFree: the pointer is outside the sim block");
        let mut l = rig();
        assert_eq!(failure(&mut l, "SimRealloc", &[16, 8]), "import SimRealloc: the pointer is outside the sim block");
    }

    #[test]
    fn realloc_keeps_the_asked_size_and_zeroes_the_rest() {
        let mut l = rig();
        let p = slot(&mut l, "SimRealloc", &[0, 24]) as u32;
        bytes(&mut l.store)[p as usize..p as usize + 24].fill(9);
        // shrunk and grown again: what the allocation did not hold reads 0
        let q = slot(&mut l, "SimRealloc", &[p as i32, 8]) as u32;
        let r = slot(&mut l, "SimRealloc", &[q as i32, 24]) as u32;
        let m = &bytes(&mut l.store)[r as usize..r as usize + 24];
        assert_eq!(&m[..8], &[9; 8]);
        assert!(m[8..].iter().all(|x| *x == 0));
        // a move keeps the bytes and frees the old address
        let keep = slot(&mut l, "SimAlloc", &[8]) as u32;
        let s = slot(&mut l, "SimRealloc", &[r as i32, 4000]) as u32;
        assert!(bytes(&mut l.store)[s as usize..s as usize + 8].iter().all(|x| *x == 9));
        assert_ne!(keep, s);
        // a size of 0 frees and returns null
        assert_eq!(slot(&mut l, "SimRealloc", &[s as i32, 0]), 0);
        assert_eq!(slot(&mut l, "SimRealloc", &[s as i32, 8]), 0);
    }

    #[test]
    fn free_neighbours_are_merged_when_a_request_finds_no_room() {
        let mut l = rig();
        let ps: Vec<i32> = (0..27).map(|_| slot(&mut l, "SimAlloc", &[1 << 20])).collect();
        for p in &ps[..26] {
            slot(&mut l, "SimFree", &[*p]);
        }
        let big = slot(&mut l, "SimAlloc", &[26 << 20]) as u32;
        assert!(big != 0 && big as i32 != ps[26]);
    }

    #[test]
    fn a_small_free_chunk_serves_a_smaller_request() {
        let mut l = rig();
        // a block with room for 8 allocations of 64 bytes and no more, every second one freed: no two free chunks are neighbours (few
        // chunks of near sizes, because in a debug build every instruction the module runs takes some of the test's stack)
        let base = with_eng(&mut l.store, |e| e.block_base);
        let first = slot(&mut l, "SimAlloc", &[64]);
        let second = slot(&mut l, "SimAlloc", &[64]);
        let each = (second - first) as u32;
        wr32(&mut l.store, base + HEAD_SIZE, first as u32 - base + 7 * each + 64);
        let mut ps = vec![first, second];
        ps.extend((2..8).map(|_| slot(&mut l, "SimAlloc", &[64])));
        for p in &ps {
            bytes(&mut l.store)[*p as usize..*p as usize + 64].fill(7);
        }
        for p in ps.iter().step_by(2) {
            slot(&mut l, "SimFree", &[*p]);
        }
        // each freed chunk holds two of these
        let small: Vec<usize> = (0..8).map(|_| slot(&mut l, "SimAlloc", &[16]) as usize).collect();
        for p in &small {
            let m = &mut bytes(&mut l.store)[*p..*p + 16];
            assert!(m.iter().all(|x| *x == 0));
            m.fill(9);
        }
        // the allocations that stay are as they were
        for p in ps.iter().skip(1).step_by(2) {
            assert!(bytes(&mut l.store)[*p as usize..*p as usize + 64].iter().all(|x| *x == 7));
        }
    }

    #[test]
    fn chunks_freed_after_a_merging_pass_are_merged() {
        let mut l = rig();
        // a full block of 8 neighbours of 1024 bytes
        let base = with_eng(&mut l.store, |e| e.block_base);
        let ps: Vec<i32> = (0..8).map(|_| slot(&mut l, "SimAlloc", &[1024])).collect();
        wr32(&mut l.store, base + HEAD_SIZE, ps[7] as u32 - base + 1024);
        // the first two requests find no room and make a pass, the second with nothing freed since
        slot(&mut l, "SimFree", &[ps[0]]);
        slot(&mut l, "SimFree", &[ps[6]]);
        for _ in 0..2 {
            assert_ne!(slot(&mut l, "SimAlloc", &[32]), 0);
        }
        // two neighbours, then the end of the block with what the small ones left of the chunk before it
        slot(&mut l, "SimFree", &[ps[2]]);
        slot(&mut l, "SimFree", &[ps[3]]);
        assert_ne!(slot(&mut l, "SimAlloc", &[2000]), 0);
        slot(&mut l, "SimFree", &[ps[7]]);
        assert_ne!(slot(&mut l, "SimAlloc", &[1900]), 0);
    }

    #[test]
    fn a_small_request_does_not_split_a_run_of_free_chunks() {
        let mut l = rig();
        // a full block with 8 neighbours of 1024 bytes, all freed, the middle one last, and a live allocation after them
        let base = with_eng(&mut l.store, |e| e.block_base);
        let ps: Vec<i32> = (0..8).map(|_| slot(&mut l, "SimAlloc", &[1024])).collect();
        let last = slot(&mut l, "SimAlloc", &[1024]);
        wr32(&mut l.store, base + HEAD_SIZE, last as u32 - base + 1024);
        for p in ps.iter().filter(|p| **p != ps[4]) {
            slot(&mut l, "SimFree", &[*p]);
        }
        slot(&mut l, "SimFree", &[ps[4]]);
        assert_ne!(slot(&mut l, "SimAlloc", &[32]), 0);
        assert_ne!(slot(&mut l, "SimAlloc", &[8000]), 0);
    }

    #[test]
    fn the_block_runs_out_with_the_text_of_section_13() {
        let mut l = rig();
        let msg = failure(&mut l, "SimAlloc", &[-1]);
        assert_eq!(msg, "sim block: out of memory, the match setup's block size is too small (size 33554432, ceiling 268435456)");
    }

    #[test]
    fn the_load_region_follows_the_brackets() {
        let mut l = rig();
        assert_eq!(failure(&mut l, "LoadAlloc", &[8]), "load_data: LoadAlloc outside a load");
        let mut l = rig();
        let base = 269484032u32;
        slot(&mut l, "LoadBegin", &[0]);
        assert_eq!(slot(&mut l, "LoadAlloc", &[196]) as u32, base);
        slot(&mut l, "LoadEnd", &[0]);
        // a match load starts at the mark, and the same sizes give the same addresses
        slot(&mut l, "LoadBegin", &[1]);
        let (a, b) = (slot(&mut l, "LoadAlloc", &[24]) as u32, slot(&mut l, "LoadAlloc", &[40]) as u32);
        slot(&mut l, "LoadEnd", &[1]);
        slot(&mut l, "LoadBegin", &[1]);
        assert_eq!((slot(&mut l, "LoadAlloc", &[24]) as u32, slot(&mut l, "LoadAlloc", &[40]) as u32), (a, b));
        assert_eq!(a, base + 200);
        assert_eq!(slot(&mut l, "LoadAlloc", &[0]) as u32, b + 40);
        assert_eq!(failure(&mut l, "LoadAlloc", &[-1]), "load_data: the region is full");
    }

    #[test]
    fn events_fill_the_queue_and_the_arena() {
        let mut l = rig();
        let bb = l.store.data().eng.block_base;
        let q = bb + rd32(&mut l.store, bb + HEAD_QUEUE);
        let scratch = 720896u32;
        for i in 0..7 {
            wr32(&mut l.store, scratch + 4 * i, 68075 + i);
        }
        let game = l.store.data().eng.game;
        wr32(&mut l.store, game + 232007, 9);
        slot(&mut l, "RecordSimEvent", &[3, 1, scratch as i32, 7]);
        assert_eq!((rd32(&mut l.store, q), rd32(&mut l.store, q + 4)), (0, 2));
        let r1 = &bytes(&mut l.store)[(q + 16 + 32) as usize..(q + 16 + 64) as usize];
        assert_eq!(u16::from_le_bytes([r1[2], r1[3]]), 32769);
        assert_eq!(u32::from_le_bytes([r1[4], r1[5], r1[6], r1[7]]), 9);
        // ignored: kind 24 and 36, a null array with a count
        slot(&mut l, "RecordSimEvent", &[24, 0, scratch as i32, 1]);
        slot(&mut l, "RecordSimEvent", &[36, 0, scratch as i32, 1]);
        slot(&mut l, "RecordSimEvent", &[1, 0, 0, 3]);
        assert_eq!(rd32(&mut l.store, q + 4), 2);
        for _ in 0..4094 {
            slot(&mut l, "RecordSimEvent", &[1, 0, 0, 0]);
        }
        assert_eq!(failure(&mut l, "RecordSimEvent", &[1, 0, 0, 0]), "The sim event queue is full.");
        // the arena
        let a = bb + rd32(&mut l.store, bb + HEAD_ARENA);
        assert_eq!(slot(&mut l, "SimCaptureAlloc", &[8, 0]), 0);
        let at = slot(&mut l, "SimCaptureAlloc", &[100, scratch as i32]) as u32;
        assert_eq!(at, a + 16);
        assert_eq!((rd32(&mut l.store, scratch), rd32(&mut l.store, a)), (0, 104));
        assert_eq!(failure(&mut l, "SimCaptureAlloc", &[2097152, scratch as i32]), "The sim radar arena is full.");
    }

    #[test]
    fn the_heads_sizes_replace_the_kits() {
        let mut l = rig();
        let bb = l.store.data().eng.block_base;
        let scratch = 720896u32;
        // areas after the block's own queue and arena, as a match above the default unit limit has them outside the block
        let far = sim_alloc(&mut l.store, 16 + 32 * 8192 + 16 + (4 << 20)).unwrap();
        let (q, a) = (far, far + 16 + 32 * 8192);
        for (w, v) in [(HEAD_QUEUE, q - bb), (HEAD_QUEUE_RECORDS, 8192), (HEAD_ARENA, a - bb), (HEAD_ARENA_BYTES, 4 << 20)] {
            wr32(&mut l.store, bb + w, v);
        }
        // a ring that has wrapped: the last record's index is taken modulo the larger size
        wr32(&mut l.store, q, 5000);
        wr32(&mut l.store, q + 4, 5000);
        for _ in 0..8192 {
            slot(&mut l, "RecordSimEvent", &[1, 0, 0, 0]);
        }
        assert_eq!(rd32(&mut l.store, q + 4), 13192);
        assert_eq!(rd32(&mut l.store, q + 16 + 32 * 8191) as u16, 1);
        assert_eq!(rd32(&mut l.store, a), 0, "the ring ends before the arena");
        assert_eq!(slot(&mut l, "SimCaptureAlloc", &[4 << 20, scratch as i32]) as u32, a + 16);
        assert_eq!(failure(&mut l, "RecordSimEvent", &[1, 0, 0, 0]), "The sim event queue is full.");
        assert_eq!(failure(&mut l, "SimCaptureAlloc", &[8, scratch as i32]), "The sim radar arena is full.");
    }
}
