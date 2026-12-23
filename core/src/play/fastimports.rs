//! The unit walk of the world views (`FirstUnit`, `LastUnit`, `NextUnit` of `pathworld` and `econworld`) as WebAssembly over
//! the shared memory, in place of host functions.
//!
//! A module walks a player's units with `for (u = FirstUnit(p); u <= LastUnit(p); u = NextUnit(u))`: two engine calls an
//! iteration, about 2,600 a tick for pathfinding alone. Each answer is a word of the player's record or a sum, so a call
//! from module to module gives the same answer without the way out to the host and back, which costs far more than the
//! work. The answers are `worlds.rs`'s `first_unit`, `last_unit` and `next_unit`, which the test below compares against.

use super::host::{GAME_WORD, HOST_PAGES};
use super::layout_gen as L;
use crate::wasm::{Extern, Func, Linker, Memory, Store};
use wasm_encoder::{BlockType, CodeSection, EntityType, ExportKind, ExportSection, Function, FunctionSection, ImportSection, Instruction as I, MemArg, MemoryType, Module, TypeSection, ValType};


/// The names this module answers, in the order of its exports.
pub const NAMES: [&str; 3] = ["FirstUnit", "LastUnit", "NextUnit"];

/// The import groups whose unit walk it answers.
pub fn answers(group: &str, name: &str) -> bool {
    matches!(group, "pathworld" | "econworld") && NAMES.contains(&name)
}

fn player_word(f: &mut Function, field: u32) {
    // p in 0..10 (unsigned compare): the word at the player's record; else 0
    for i in [I::LocalGet(0), I::I32Const(10), I::I32LtU, I::If(BlockType::Result(ValType::I32)), I::LocalGet(0), I::I32Const(L::Player::SIZE as i32), I::I32Mul] {
        f.instruction(&i);
    }
    // the game record's address: the block's allocator placed it, and the host keeps it in a word of its own
    for i in [I::I32Const(GAME_WORD as i32), I::I32Load(MemArg { offset: 0, align: 0, memory_index: 0 }), I::I32Add] {
        f.instruction(&i);
    }
    f.instruction(&I::I32Load(MemArg { offset: (L::Game::players + field) as u64, align: 0, memory_index: 0 }));
    for i in [I::Else, I::I32Const(0), I::End, I::End] {
        f.instruction(&i);
    }
}

/// The module's bytes: it imports `env.memory` (the core's memory) and exports `NAMES`.
pub fn wasm() -> Vec<u8> {
    wasm_with(HOST_PAGES)
}

/// The module for a memory of `pages` pages.
pub fn wasm_with(pages: u32) -> Vec<u8> {
    let mut m = Module::new();
    let mut types = TypeSection::new();
    types.ty().function([ValType::I32], [ValType::I32]);
    m.section(&types);
    let mut imports = ImportSection::new();
    let pages = pages as u64;
    imports.import("env", "memory", EntityType::Memory(MemoryType { minimum: pages, maximum: Some(pages), memory64: false, shared: false, page_size_log2: None }));
    m.section(&imports);
    let mut funcs = FunctionSection::new();
    for _ in NAMES {
        funcs.function(0);
    }
    m.section(&funcs);
    let mut exports = ExportSection::new();
    for (i, n) in NAMES.iter().enumerate() {
        exports.export(n, ExportKind::Func, i as u32);
    }
    m.section(&exports);
    let mut code = CodeSection::new();
    let mut first = Function::new([]);
    player_word(&mut first, L::Player::unitsBegin);
    code.function(&first);
    let mut last = Function::new([]);
    player_word(&mut last, L::Player::unitsEnd);
    code.function(&last);
    // 0 stays 0; else the next record
    let mut next = Function::new([]);
    for i in [I::LocalGet(0), I::I32Eqz, I::If(BlockType::Result(ValType::I32)), I::I32Const(0), I::Else, I::LocalGet(0), I::I32Const(L::Unit::SIZE as i32), I::I32Add, I::End, I::End] {
        next.instruction(&i);
    }
    code.function(&next);
    m.section(&code);
    m.finish()
}

/// The module instantiated over `memory`: its functions by name.
pub fn instantiate<T: 'static>(engine: &crate::wasm::Engine, store: &mut Store<T>, memory: Memory) -> Result<Vec<(&'static str, Func)>, String> {
    #[cfg(feature = "mods")]
    let bytes = wasm_with((memory.data_size(&*store) / 65536) as u32);
    #[cfg(not(feature = "mods"))]
    let bytes = wasm();
    let module = crate::wasm::module(engine, "unitwalk", &bytes).map_err(|e| format!("unit walk: {e}"))?;
    let mut linker = <Linker<T>>::new(engine);
    crate::wasm::define(&mut linker, store, "env", "memory", memory)?;
    let instance = crate::wasm::instantiate(&linker, &mut *store, &module).map_err(|e| format!("unit walk: {e}"))?;
    NAMES
        .iter()
        .map(|n| match instance.get_export(&mut *store, n) {
            Some(Extern::Func(f)) => Ok((*n, f)),
            _ => Err(format!("unit walk: no {n}")),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wasm::Val;

    #[test]
    fn the_walk_gives_what_the_host_functions_give() {
        #[cfg(feature = "mods")]
        let _one = crate::mods::machine_test::ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
        let mut m = super::super::machine::Machine::new().expect("the machine");
        m.init_state();
        let game_base = m.store.data().game;
        let walk = instantiate(&m.engine, &mut m.store, m.memory).unwrap();
        let mem = m.store.data().mem;
        for p in 0..10u32 {
            let a = game_base + L::Game::players + L::Player::SIZE * p;
            mem.w32(a + L::Player::unitsBegin, 0x0010_0000 + 7 * p);
            mem.w32(a + L::Player::unitsEnd, 0x0020_0000 + 11 * p);
        }
        let host = m.store.data();
        let want = |n: &str, x: i32| -> i32 {
            let (f, l) = (L::Player::unitsBegin, L::Player::unitsEnd);
            let word = |field: u32| if (0..10).contains(&x) { host.mem.r32(game_base + L::Game::players + L::Player::SIZE * x as u32 + field) as i32 } else { 0 };
            match n {
                "FirstUnit" => word(f),
                "LastUnit" => word(l),
                _ => super::super::worlds::next_unit_for_test(x as u32) as i32,
            }
        };
        let cases: Vec<(&str, i32)> = NAMES.iter().flat_map(|n| [-1, 0, 3, 9, 10, 11, i32::MIN, 0x0010_0118, -280].map(|x| (*n, x))).collect();
        let expected: Vec<i32> = cases.iter().map(|(n, x)| want(n, *x)).collect();
        for ((n, x), w) in cases.iter().zip(expected) {
            let f = walk.iter().find(|(k, _)| k == n).unwrap().1;
            let mut r = [Val::I32(0)];
            f.call(&mut m.store, &[Val::I32(*x)], &mut r).unwrap();
            assert!(matches!(r[0], Val::I32(v) if v == w), "{n}({x}): {:?}, want {w}", r[0]);
        }
    }
}
