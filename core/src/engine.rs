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
