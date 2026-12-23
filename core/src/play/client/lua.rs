//! One running mod's instance of the client Lua module (`lua/client/client.c`): its calls, and the values that cross.
use crate::play::host::Host;
use crate::play::mem::Mem;
use crate::wasm::{AsContextMut, Engine, Extern, Func, Instance, Linker, Module, Store, Val};

pub const WASM: &[u8] = include_bytes!("../../../modules/lua_client.wasm");
pub const LOAD_FUEL: i64 = 1_100_000_000;
pub const CALL_FUEL: i64 = 110_000_000;
const INBOX: usize = 4096;
const RECORD_INBOX: u32 = 48;
/// The arguments of a call, and the names of a table of them, that client.c gives at most.
pub const MAX_ARGS: u32 = 14;
const MAX_FIELDS: usize = 16;
/// The module's own arena, which bounds every length a script can give.
pub const ARENA: usize = 16_777_216;

const T_NIL: u32 = 0;
const T_BOOL: u32 = 1;
const T_INT: u32 = 2;
const T_FLOAT: u32 = 3;
const T_STRING: u32 = 4;
const T_INTS: u32 = 5;
const T_BOOLS: u32 = 6;
const T_MAP: u32 = 7;
const T_ERROR: u32 = 8;
const T_LIST: u32 = 9;
const T_STRINGS: u32 = 10;
const T_FIELDS: u32 = 12;
const T_FLOATS: u32 = 13;

/// Values for a script, in the form `push` of client.c reads.
#[derive(Default)]
pub struct Enc(pub Vec<u8>);

impl Enc {
    fn head(&mut self, tag: u32, n: usize) {
        self.0.extend_from_slice(&tag.to_le_bytes());
        self.0.extend_from_slice(&(n as u32).to_le_bytes());
    }
    fn bytes(&mut self, tag: u32, b: &[u8]) {
        self.head(tag, b.len());
        self.0.extend_from_slice(b);
        self.0.resize(self.0.len().next_multiple_of(4), 0);
    }
    pub fn nil(&mut self) -> &mut Enc {
        self.head(T_NIL, 0);
        self
    }
    pub fn bool(&mut self, v: bool) -> &mut Enc {
        self.head(T_BOOL, v as usize);
        self
    }
    pub fn int(&mut self, v: impl Into<i64>) -> &mut Enc {
        self.head(T_INT, 0);
        self.0.extend_from_slice(&v.into().to_le_bytes());
        self
    }
    pub fn float(&mut self, v: f64) -> &mut Enc {
        self.head(T_FLOAT, 0);
        self.0.extend_from_slice(&v.to_le_bytes());
        self
    }
    pub fn str(&mut self, v: &[u8]) -> &mut Enc {
        self.bytes(T_STRING, v);
        self
    }
    pub fn ints(&mut self, v: &[i32]) -> &mut Enc {
        self.head(T_INTS, v.len());
        v.iter().for_each(|x| self.0.extend_from_slice(&x.to_le_bytes()));
        self
    }
    pub fn bools(&mut self, v: &[i32]) -> &mut Enc {
        self.head(T_BOOLS, v.len());
        v.iter().for_each(|x| self.0.extend_from_slice(&x.to_le_bytes()));
        self
    }
    /// A table of `n` keys: each a `key` with one value after it.
    pub fn map(&mut self, n: usize) -> &mut Enc {
        self.head(T_MAP, n);
        self
    }
    pub fn key(&mut self, k: &str) -> &mut Enc {
        self.str(k.as_bytes())
    }
    pub fn list(&mut self, n: usize) -> &mut Enc {
        self.head(T_LIST, n);
        self
    }
    pub fn error(&mut self, text: &str) -> &mut Enc {
        self.bytes(T_ERROR, text.as_bytes());
        self
    }
}

/// An argument of an API function, or a callback's result.
#[derive(Clone, Debug, PartialEq)]
pub enum Arg {
    Nil,
    Bool(bool),
    Int(i64),
    Float(f64),
    Str(Vec<u8>),
    Ints(Vec<i32>),
    /// A list of numbers that aren't all integers of 32 bits.
    Floats(Vec<f32>),
    Strs(Vec<Vec<u8>>),
    /// A table of named values, for an API name that ends in `{}`.
    Fields(Vec<(Vec<u8>, Arg)>),
    Other,
}

impl Arg {
    pub fn read(m: &Mem, at: u32) -> Arg {
        let (tag, n, p) = (m.r32(at), m.r32(at + 4), m.r32(at + 8));
        let len = n as usize;
        match tag {
            T_NIL => Arg::Nil,
            T_BOOL => Arg::Bool(n != 0),
            T_INT => Arg::Int(m.r64(at + 8) as i64),
            T_FLOAT => Arg::Float(f64::from_bits(m.r64(at + 8))),
            T_STRING if m.ok(p, len) => Arg::Str(m.read(p, len)),
            T_INTS if len <= ARENA / 4 && m.ok(p, 4 * len) => Arg::Ints(m.read(p, 4 * len).chunks_exact(4).map(|c| i32::from_le_bytes(c.try_into().unwrap())).collect()),
            T_STRINGS if len <= ARENA / 16 && m.ok(p, 16 * len) => {
                let each = (0..n).map(|i| match Arg::read(m, p + 16 * i) {
                    Arg::Str(s) => s,
                    _ => Vec::new(),
                });
                Arg::Strs(each.collect())
            }
            T_FLOATS if len <= ARENA / 4 && m.ok(p, 4 * len) => Arg::Floats(m.read(p, 4 * len).chunks_exact(4).map(|c| f32::from_le_bytes(c.try_into().unwrap())).collect()),
            T_FIELDS if len <= MAX_FIELDS && m.ok(p, 32 * len) => {
                let each = (0..n).map(|i| match (Arg::read(m, p + 32 * i), m.r32(p + 32 * i + 16)) {
                    (Arg::Str(name), T_NIL..=T_STRING | T_FLOATS) => (name, Arg::read(m, p + 32 * i + 16)),
                    (Arg::Str(name), _) => (name, Arg::Other),
                    _ => (Vec::new(), Arg::Other),
                });
                Arg::Fields(each.collect())
            }
            _ => Arg::Other,
        }
    }
}

/// How a call ended that didn't end well.
pub enum Failed {
    /// A Lua error, with its text.
    Error(String),
    /// A trap, or the fuel's end.
    Trap(String),
}

#[derive(Clone)]
pub struct Inst {
    pub mem: Mem,
    record: u32,
    start: Func,
    load: Func,
    event: Func,
    fuel_set: Func,
    /// The memory as instantiation left it, up to its last byte that isn't 0.
    image: std::sync::Arc<Vec<u8>>,
}

/// The compiled module with its imports defined.
#[derive(Clone)]
pub struct Runtime {
    module: Module,
    linker: Linker<Host>,
}

impl Runtime {
    pub fn new(engine: &Engine, store: &mut Store<Host>) -> Result<Runtime, String> {
        let who = "mods: the client Lua module";
        wasmparser::Validator::new_with_features(wasmparser::WasmFeatures::all()).validate_all(WASM).map_err(|e| format!("{who}: compile: {e}"))?;
        if let Some(why) = crate::nan::refusal(WASM) {
            return Err(format!("{who}: nan_unwrapped: {why}"));
        }
        let module = crate::wasm::module(engine, "lua_client", WASM).map_err(|e| format!("{who}: compile: {e}"))?;
        let mut linker = <Linker<Host>>::new(engine);
        for imp in module.imports() {
            let (group, n) = (imp.module(), imp.name());
            let ty = imp.ty().func().cloned().ok_or_else(|| format!("{who}: import {group}.{n} is not a function"))?;
            let native = super::lua_import(n).filter(|_| group == "client_lua").ok_or_else(|| format!("{who}: imports {group}.{n}"))?;
            let f = crate::wasm::host_func(store, ty, move |mut c, p, r| native(&mut c, p, r));
            crate::wasm::define(&mut linker, store, group, n, f).map_err(|e| format!("{who}: {e}"))?;
        }
        Ok(Runtime { module, linker })
    }

    pub fn instance<C: AsContextMut<Data = Host>>(&self, c: &mut C) -> Result<Inst, String> {
        let i: Instance = crate::wasm::instantiate(&self.linker, &mut *c, &self.module).map_err(|e| e.to_string())?;
        let Some(Extern::Memory(memory)) = i.get_export(&mut *c, "memory") else { return Err("no memory".into()) };
        // the module has no memory.grow (lua/client/build.sh), so the memory never moves
        let mem = Mem::new(memory.data_ptr(&mut *c), memory.data_size(&mut *c));
        let mut func = |n: &str| match i.get_export(&mut *c, n) {
            Some(Extern::Func(f)) => Ok(f),
            _ => Err(format!("no export {n}")),
        };
        let (start, load, event, fuel_set, record) = (func("Start")?, func("Load")?, func("Event")?, func("__fuel_set")?, func("Record")?);
        let mut r = [Val::I32(0)];
        record.call(&mut *c, &[], &mut r).map_err(|e| e.to_string())?;
        let Val::I32(record) = r[0] else { return Err("Record gave no address".into()) };
        let all = mem.all();
        let image = std::sync::Arc::new(all[..all.iter().rposition(|b| *b != 0).map_or(0, |p| p + 1)].to_vec());
        Ok(Inst { mem, record: record as u32, start, load, event, fuel_set, image })
    }
}

impl Inst {
    /// Makes the memory what instantiation made it, for another match. Only for an instance that never trapped: a trap leaves the
    /// module's stack pointer where it was.
    pub fn reset(&self) {
        self.mem.fill(0, self.mem.len(), 0);
        self.mem.write(0, &self.image);
    }

    pub fn has(&self, event: u32) -> bool {
        self.mem.r32(self.record) & (1 << event) != 0
    }

    fn call<C: AsContextMut<Data = Host>>(&self, c: &mut C, f: Func, args: &[Val], fuel: i64) -> Result<(), Failed> {
        let trap = |e: crate::wasm::Error| Failed::Trap(format!("{e:#}").lines().next().unwrap_or("a trap").to_string());
        self.fuel_set.call(&mut *c, &[Val::I64(fuel)], &mut []).map_err(trap)?;
        let mut r = [Val::I32(0)];
        f.call(&mut *c, args, &mut r).map_err(trap)?;
        match r[0] {
            Val::I32(0) => Ok(()),
            _ => {
                let (n, at) = (self.mem.r32(self.record + 8) as usize, self.mem.r32(self.record + 12));
                Err(Failed::Error(String::from_utf8_lossy(&self.mem.read(at, n.min(1024))).into_owned()))
            }
        }
    }

    pub fn start<C: AsContextMut<Data = Host>>(&self, c: &mut C) -> Result<(), Failed> {
        self.call(c, self.start, &[], LOAD_FUEL)
    }

    fn inbox(&self, b: &[u8]) {
        self.mem.write(self.record + RECORD_INBOX, &b[..b.len().min(INBOX)]);
    }

    /// Runs the script the host's reader holds (`Read`).
    pub fn load<C: AsContextMut<Data = Host>>(&self, c: &mut C, name: &str, limit: u32) -> Result<(), Failed> {
        let mut chunk = vec![b'@'];
        chunk.extend(name.bytes().take(255));
        chunk.push(0);
        self.inbox(&chunk);
        self.call(c, self.load, &[Val::I32(limit as i32)], LOAD_FUEL)
    }

    /// Calls the callback `event` with one value: its two results, and the firings of its count hook, which an error gives too.
    pub fn event<C: AsContextMut<Data = Host>>(&self, c: &mut C, event: u32, value: &Enc, limit: u32) -> (u32, Result<[Arg; 2], Failed>) {
        self.inbox(&value.0);
        let r = self.call(c, self.event, &[Val::I32(event as i32), Val::I32(limit as i32)], CALL_FUEL);
        let tally = self.mem.r32(self.record + 4);
        (tally, r.map(|_| [Arg::read(&self.mem, self.record + 16), Arg::read(&self.mem, self.record + 32)]))
    }
}
