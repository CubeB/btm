//! Loads lua.wasm into a memory of its own, as the engine would give it the shared memory, and calls its exports.

use std::path::PathBuf;

pub const LUA_OK: i32 = 0;
pub const LUA_ERRRUN: i32 = 2;
pub const LUA_ERRSYNTAX: i32 = 3;
pub const BTM_ENOTINT: i32 = -2;

const PAGE: usize = 65536;
const SCRATCH: usize = PAGE;

pub fn module_path() -> PathBuf {
    std::env::var_os("LUA_WASM")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../lua.wasm")))
}

pub fn module_bytes() -> Vec<u8> {
    let p = module_path();
    std::fs::read(&p)
        .unwrap_or_else(|e| panic!("{}: {e} (build it with lua/build.sh)", p.display()))
}

/// A call into the module that trapped.
#[derive(Debug)]
pub struct Trap(pub String);

/// What the tests need from a runtime.
pub trait Runtime {
    /// Calls an export with i32 arguments; its i32 result, or 0 when it has none.
    fn call(&mut self, name: &str, args: &[i32]) -> Result<i32, Trap>;
    fn set_fuel(&mut self, fuel: i64);
    fn read(&mut self, at: usize, len: usize) -> Vec<u8>;
    fn write(&mut self, at: usize, bytes: &[u8]);
}

/// One instance of the module, with an arena for each Lua state after its data and a scratch area last.
pub struct Lua<R> {
    pub rt: R,
    pub arena: usize,
    scratch: usize,
}

/// The memory a runtime makes: the pages the module asks for, then the arena, then the scratch area.
pub fn layout(min_pages: u32, arena_size: usize) -> (u32, usize, usize) {
    let arena = min_pages as usize * PAGE;
    let scratch = arena + arena_size;
    (((scratch + SCRATCH) / PAGE) as u32, arena, scratch)
}

impl<R: Runtime> Lua<R> {
    pub fn with(rt: R, arena: usize, scratch: usize) -> Self {
        Lua { rt, arena, scratch }
    }

    pub fn new_state(&mut self, size: usize) -> i32 {
        self.rt
            .call("btm_lua_new", &[self.arena as i32, size as i32])
            .expect("btm_lua_new trapped")
    }

    pub fn load(&mut self, chunk: &str) -> Result<i32, Trap> {
        assert!(chunk.len() <= SCRATCH);
        self.rt.write(self.scratch, chunk.as_bytes());
        self.rt.call(
            "btm_lua_load",
            &[self.arena as i32, self.scratch as i32, chunk.len() as i32],
        )
    }

    /// Calls a global function with integer arguments: the status and the integer result.
    pub fn call(&mut self, name: &str, args: &[i64]) -> Result<(i32, i64), Trap> {
        let (n, a, r) = (
            self.scratch,
            self.scratch + 256,
            self.scratch + 256 + 8 * args.len(),
        );
        self.rt.write(n, name.as_bytes());
        let bytes: Vec<u8> = args.iter().flat_map(|v| v.to_le_bytes()).collect();
        self.rt.write(a, &bytes);
        let st = self.rt.call(
            "btm_lua_call",
            &[
                self.arena as i32,
                n as i32,
                name.len() as i32,
                a as i32,
                args.len() as i32,
                r as i32,
            ],
        )?;
        let v = i64::from_le_bytes(self.rt.read(r, 8).try_into().unwrap());
        Ok((st, v))
    }

    /// The state's last value, as text.
    pub fn text(&mut self) -> String {
        let cap = SCRATCH as i32;
        let n = self
            .rt
            .call(
                "btm_lua_text",
                &[self.arena as i32, self.scratch as i32, cap],
            )
            .expect("btm_lua_text trapped");
        assert!((0..=cap).contains(&n), "btm_lua_text returned {n}");
        String::from_utf8(self.rt.read(self.scratch, n as usize)).unwrap()
    }

    /// Calls a global function with no arguments and returns its result as text.
    pub fn text_of(&mut self, name: &str) -> String {
        let (st, _) = self
            .call(name, &[])
            .unwrap_or_else(|t| panic!("{name} trapped: {}", t.0));
        let text = self.text();
        assert!(
            st == LUA_OK || st == BTM_ENOTINT,
            "{name}: status {st}: {text}"
        );
        text
    }
}

pub mod interp {
    use super::*;
    use wasmi::{Engine, Linker, Memory, MemoryType, Module, Store, Val};

    pub struct Wasmi {
        store: Store<()>,
        inst: wasmi::Instance,
        mem: Memory,
    }

    /// The module under wasmi, configured as core configures it (core/src/wasm.rs).
    pub fn lua(arena_size: usize) -> Lua<Wasmi> {
        let mut cfg = wasmi::Config::default();
        cfg.ignore_custom_sections(true);
        let engine = Engine::new(&cfg);
        let module = Module::new(&engine, module_bytes()).unwrap();
        let min = module
            .imports()
            .find_map(|i| match i.ty() {
                wasmi::ExternType::Memory(m) => Some(m.minimum() as u32),
                _ => None,
            })
            .expect("lua.wasm imports its memory");
        let (pages, arena, scratch) = layout(min, arena_size);
        let mut store = Store::new(&engine, ());
        let mem = Memory::new(&mut store, MemoryType::new(pages, Some(pages))).unwrap();
        let mut linker = Linker::<()>::new(&engine);
        linker.define("env", "memory", mem).unwrap();
        let inst = linker.instantiate_and_start(&mut store, &module).unwrap();
        let mut rt = Wasmi { store, inst, mem };
        rt.set_fuel(i64::MAX);
        Lua::with(rt, arena, scratch)
    }

    impl Runtime for Wasmi {
        fn call(&mut self, name: &str, args: &[i32]) -> Result<i32, Trap> {
            let f = self
                .inst
                .get_func(&self.store, name)
                .unwrap_or_else(|| panic!("no export {name}"));
            let a: Vec<Val> = args.iter().map(|&x| Val::I32(x)).collect();
            let mut r = vec![Val::I32(0); f.ty(&self.store).results().len()];
            f.call(&mut self.store, &a, &mut r)
                .map_err(|e| Trap(e.to_string()))?;
            Ok(r.first().map_or(0, |v| v.i32().unwrap()))
        }
        fn set_fuel(&mut self, fuel: i64) {
            let f = self
                .inst
                .get_func(&self.store, "__fuel_set")
                .expect("lua.wasm is metered");
            f.call(&mut self.store, &[Val::I64(fuel)], &mut []).unwrap();
        }
        fn read(&mut self, at: usize, len: usize) -> Vec<u8> {
            self.mem.data(&self.store)[at..at + len].to_vec()
        }
        fn write(&mut self, at: usize, bytes: &[u8]) {
            self.mem.data_mut(&mut self.store)[at..at + bytes.len()].copy_from_slice(bytes);
        }
    }
}

#[cfg(feature = "jit")]
pub mod jit {
    use super::*;
    use wasmtime::{Config, Engine, Linker, Memory, MemoryType, Module, Store, Val};

    pub struct Wasmtime {
        store: Store<()>,
        inst: wasmtime::Instance,
        mem: Memory,
    }

    /// The module under wasmtime, with core's settings (core/src/wasm.rs).
    pub fn lua(arena_size: usize) -> Lua<Wasmtime> {
        let mut cfg = Config::new();
        cfg.cranelift_opt_level(wasmtime::OptLevel::Speed);
        cfg.max_wasm_stack(256 << 20);
        cfg.async_stack_size(256 << 20);
        cfg.cranelift_nan_canonicalization(false);
        let engine = Engine::new(&cfg).unwrap();
        let module = Module::new(&engine, module_bytes()).unwrap();
        let min = module
            .imports()
            .find_map(|i| match i.ty() {
                wasmtime::ExternType::Memory(m) => Some(m.minimum() as u32),
                _ => None,
            })
            .expect("lua.wasm imports its memory");
        let (pages, arena, scratch) = layout(min, arena_size);
        let mut store = Store::new(&engine, ());
        let mem = Memory::new(&mut store, MemoryType::new(pages, Some(pages)).unwrap()).unwrap();
        let mut linker = Linker::<()>::new(&engine);
        linker.define(&store, "env", "memory", mem).unwrap();
        let inst = linker.instantiate(&mut store, &module).unwrap();
        let mut rt = Wasmtime { store, inst, mem };
        rt.set_fuel(i64::MAX);
        Lua::with(rt, arena, scratch)
    }

    impl Runtime for Wasmtime {
        fn call(&mut self, name: &str, args: &[i32]) -> Result<i32, Trap> {
            let f = self
                .inst
                .get_func(&mut self.store, name)
                .unwrap_or_else(|| panic!("no export {name}"));
            let a: Vec<Val> = args.iter().map(|&x| Val::I32(x)).collect();
            let mut r = vec![Val::I32(0); f.ty(&self.store).results().len()];
            f.call(&mut self.store, &a, &mut r)
                .map_err(|e| Trap(format!("{e:?}")))?;
            Ok(r.first().map_or(0, |v| v.unwrap_i32()))
        }
        fn set_fuel(&mut self, fuel: i64) {
            let f = self
                .inst
                .get_func(&mut self.store, "__fuel_set")
                .expect("lua.wasm is metered");
            f.call(&mut self.store, &[Val::I64(fuel)], &mut []).unwrap();
        }
        fn read(&mut self, at: usize, len: usize) -> Vec<u8> {
            self.mem.data(&self.store)[at..at + len].to_vec()
        }
        fn write(&mut self, at: usize, bytes: &[u8]) {
            self.mem.data_mut(&mut self.store)[at..at + bytes.len()].copy_from_slice(bytes);
        }
    }
}
