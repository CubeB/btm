//! The WebAssembly runtime of a play session: the compiling one (wasmtime) with the `jit` feature, the default, or the
//! interpreter (wasmi) without it and on the architectures Cranelift lacks. `cfg(compiled)` (build.rs) tells which.
//!
//! The two have nearly the same interface. This module names the one in use and holds the few calls that differ, so that the
//! rest of the core is written once. The gate groups (`host`, `loader`, `runtime`) keep the interpreter in both builds.

#[cfg(not(compiled))]
mod imp {
    pub use wasmi::{
        AsContext, AsContextMut, Caller, Engine, Error, Extern, Func, FuncType, Instance, Linker, Memory, MemoryType, Module, Ref, RefType, Store, Table, TableType, TypedFunc, Val,
        ValType,
    };

    #[cfg(feature = "mods")]
    pub use wasmi::{Global, Mutability};

    pub const NAME: &str = "wasmi (interpreter)";

    pub fn engine() -> Engine {
        let mut cfg = wasmi::Config::default();
        cfg.ignore_custom_sections(true);
        Engine::new(&cfg)
    }

    pub fn module(engine: &Engine, _name: &str, wasm: &[u8]) -> Result<Module, String> {
        Module::new(engine, wasm).map_err(|e| e.to_string())
    }

    pub fn error(msg: String) -> Error {
        Error::new(msg)
    }

    pub fn func_type(_engine: &Engine, params: Vec<ValType>, results: Vec<ValType>) -> FuncType {
        FuncType::new(params, results)
    }

    pub fn memory<T>(store: &mut Store<T>, pages: u32) -> Result<Memory, String> {
        Memory::new(store, MemoryType::new(pages, Some(pages))).map_err(|e| e.to_string())
    }

    pub fn func_table<T>(store: &mut Store<T>, size: u32) -> Result<Table, String> {
        Table::new(store, TableType::new(RefType::Func, size, Some(size)), Ref::Func(wasmi::Nullable::Null)).map_err(|e| e.to_string())
    }

    pub fn func_ref(f: Func) -> Ref {
        Ref::Func(wasmi::Nullable::Val(f))
    }

    #[cfg(feature = "mods")]
    pub fn set_global_i32(ctx: impl AsContextMut, g: &Global, value: i32) -> Result<(), String> {
        g.set(ctx, Val::I32(value)).map_err(|e| e.to_string())
    }

    #[cfg(feature = "mods")]
    pub fn global_i32<T>(store: &mut Store<T>, value: i32, mutable: bool) -> Result<Global, String> {
        Ok(Global::new(store, Val::I32(value), if mutable { Mutability::Var } else { Mutability::Const }))
    }

    pub fn define<T>(linker: &mut Linker<T>, _store: &Store<T>, group: &str, name: &str, item: impl Into<Extern>) -> Result<(), String> {
        linker.define(group, name, item).map(|_| ()).map_err(|e| e.to_string())
    }

    pub fn instantiate<T>(linker: &Linker<T>, store: impl AsContextMut<Data = T>, module: &Module) -> Result<Instance, Error> {
        Ok(linker.instantiate_and_start(store, module)?)
    }

    pub fn val_f32(v: f32) -> Val {
        Val::F32(v.into())
    }

    pub fn val_f64(v: f64) -> Val {
        Val::F64(v.into())
    }

    pub fn f64_of(v: &Val) -> Option<f64> {
        match v {
            Val::F64(x) => Some(f64::from(*x)),
            _ => None,
        }
    }

    /// The type of a function's first result.
    #[allow(dead_code)] pub fn result_type(f: &Func, ctx: impl AsContext) -> Option<ValType> {
        f.ty(ctx).results().first().cloned()
    }

    /// Whether a function takes one `i32` and returns one.
    pub fn is_i32_to_i32(t: &FuncType) -> bool {
        matches!(t.params(), [ValType::I32]) && matches!(t.results(), [ValType::I32])
    }

    /// A host function of the given type.
    pub fn host_func<T: 'static>(store: &mut Store<T>, ty: FuncType, f: impl Fn(Caller<'_, T>, &[Val], &mut [Val]) -> Result<(), Error> + Send + Sync + 'static) -> Func {
        Func::new(store, ty, f)
    }
}

#[cfg(compiled)]
mod imp {
    pub use wasmtime::{
        AsContext, AsContextMut, Caller, Engine, Error, Extern, Func, FuncType, Instance, Linker, Memory, MemoryType, Module, Ref, RefType, Store, Table, TableType, TypedFunc, Val,
        ValType,
    };

    #[cfg(feature = "mods")]
    pub use wasmtime::{Global, Mutability};

    pub const NAME: &str = "wasmtime (compiled)";

    /// The stack a chain of module calls may use. The threads that run a session have a stack of 1 GiB (`play::run`, the
    /// play-test's simulation thread); the interpreter keeps its frames on the heap and has no such bound.
    const WASM_STACK: usize = 256 << 20;

    pub fn engine() -> Engine {
        let mut cfg = wasmtime::Config::new();
        cfg.cranelift_opt_level(wasmtime::OptLevel::Speed);
        cfg.max_wasm_stack(WASM_STACK);
        // no call here is async; the runtime only wants this bound no smaller than the one above
        cfg.async_stack_size(WASM_STACK);
        // the float results are already made canonical by the rewrite of `crate::nan`, in the module's own code
        cfg.cranelift_nan_canonicalization(false);
        #[cfg(feature = "guest-profile")]
        super::guestprof::configure(&mut cfg);
        Engine::new(&cfg).expect("the wasmtime configuration is one the host supports")
    }

    pub fn module(engine: &Engine, name: &str, wasm: &[u8]) -> Result<Module, String> {
        super::cache::module(engine, name, wasm)
    }

    pub fn error(msg: String) -> Error {
        Error::msg(msg)
    }

    pub fn func_type(engine: &Engine, params: Vec<ValType>, results: Vec<ValType>) -> FuncType {
        FuncType::new(engine, params, results)
    }

    pub fn memory<T>(store: &mut Store<T>, pages: u32) -> Result<Memory, String> {
        let ty = MemoryType::new(pages, Some(pages)).map_err(|e| e.to_string())?;
        Memory::new(store, ty).map_err(|e| e.to_string())
    }

    pub fn func_table<T>(store: &mut Store<T>, size: u32) -> Result<Table, String> {
        let ty = TableType::new(RefType::FUNCREF, size, Some(size)).map_err(|e| e.to_string())?;
        Table::new(store, ty, Ref::Func(None)).map_err(|e| e.to_string())
    }

    pub fn func_ref(f: Func) -> Ref {
        Ref::Func(Some(f))
    }

    #[cfg(feature = "mods")]
    pub fn set_global_i32(ctx: impl AsContextMut, g: &Global, value: i32) -> Result<(), String> {
        g.set(ctx, Val::I32(value)).map_err(|e| e.to_string())
    }

    #[cfg(feature = "mods")]
    pub fn global_i32<T>(store: &mut Store<T>, value: i32, mutable: bool) -> Result<Global, String> {
        let ty = wasmtime::GlobalType::new(ValType::I32, if mutable { Mutability::Var } else { Mutability::Const });
        Global::new(store, ty, Val::I32(value)).map_err(|e| e.to_string())
    }

    pub fn define<T: 'static>(linker: &mut Linker<T>, store: &Store<T>, group: &str, name: &str, item: impl Into<Extern>) -> Result<(), String> {
        linker.define(store, group, name, item).map(|_| ()).map_err(|e| e.to_string())
    }

    pub fn instantiate<T: 'static>(linker: &Linker<T>, store: impl AsContextMut<Data = T>, module: &Module) -> Result<Instance, Error> {
        linker.instantiate(store, module)
    }

    pub fn val_f32(v: f32) -> Val {
        Val::F32(v.to_bits())
    }

    pub fn val_f64(v: f64) -> Val {
        Val::F64(v.to_bits())
    }

    pub fn f64_of(v: &Val) -> Option<f64> {
        match v {
            Val::F64(x) => Some(f64::from_bits(*x)),
            _ => None,
        }
    }

    /// The type of a function's first result.
    pub fn result_type(f: &Func, ctx: impl AsContext) -> Option<ValType> {
        f.ty(ctx).results().next()
    }

    /// Whether a function takes one `i32` and returns one.
    pub fn is_i32_to_i32(t: &FuncType) -> bool {
        let (p, r): (Vec<ValType>, Vec<ValType>) = (t.params().collect(), t.results().collect());
        matches!(p.as_slice(), [ValType::I32]) && matches!(r.as_slice(), [ValType::I32])
    }

    /// A host function of the given type. One whose arguments are all `i32` and whose result is an `i32` or none (nearly
    /// every import of the modules) is made with its type known when the host is built, which a module calls several times
    /// faster than the general form: the modules make thousands of such calls a tick.
    pub fn host_func<T: 'static>(store: &mut Store<T>, ty: FuncType, f: impl Fn(Caller<'_, T>, &[Val], &mut [Val]) -> Result<(), Error> + Send + Sync + 'static) -> Func {
        let ints = |mut it: Box<dyn Iterator<Item = ValType> + '_>| it.all(|t| matches!(t, ValType::I32));
        let (np, nr) = (ty.params().len(), ty.results().len());
        if !ints(Box::new(ty.params())) || !ints(Box::new(ty.results())) || nr > 1 {
            return Func::new(store, ty, f);
        }
        macro_rules! typed {
            ($($n:literal => ($($a:ident),*)),*) => {
                match (np, nr) {
                    $(($n, 0) => Func::wrap(&mut *store, move |c: Caller<'_, T>, $($a: i32),*| -> Result<(), Error> { f(c, &[$(Val::I32($a)),*], &mut []) }),
                    ($n, 1) => Func::wrap(&mut *store, move |c: Caller<'_, T>, $($a: i32),*| -> Result<i32, Error> {
                        let mut r = [Val::I32(0)];
                        f(c, &[$(Val::I32($a)),*], &mut r)?;
                        Ok(match r[0] {
                            Val::I32(v) => v,
                            _ => 0,
                        })
                    }),)*
                    _ => Func::new(store, ty, f),
                }
            };
        }
        typed!(0 => (), 1 => (a), 2 => (a, b), 3 => (a, b, c2), 4 => (a, b, c2, d), 5 => (a, b, c2, d, e), 6 => (a, b, c2, d, e, g), 7 => (a, b, c2, d, e, g, h),
            8 => (a, b, c2, d, e, g, h, i), 9 => (a, b, c2, d, e, g, h, i, j), 10 => (a, b, c2, d, e, g, h, i, j, k))
    }
}

#[cfg(compiled)]
mod cache;
#[cfg(all(compiled, feature = "guest-profile"))]
pub mod guestprof;

pub use imp::*;

macro_rules! int_func {
    ($($one:ident $none:ident ($($a:ident: $t:ty),*);)*) => {
        /// A function of at most ten `i32`s with an `i32` result or none, its type checked once, here, and not at every call: the
        /// general `Func::call` looks the type up in the engine's shared registry each time, which costs more than most slots' own work.
        pub enum IntFunc {
            $($one(TypedFunc<($($t,)*), i32>), $none(TypedFunc<($($t,)*), ()>),)*
        }

        impl IntFunc {
            /// None for a function of another type.
            pub fn new(f: &Func, ctx: impl AsContext) -> Option<IntFunc> {
                let ctx = ctx.as_context();
                $(
                    if let Ok(t) = f.typed::<($($t,)*), i32>(&ctx) {
                        return Some(IntFunc::$one(t));
                    }
                    if let Ok(t) = f.typed::<($($t,)*), ()>(&ctx) {
                        return Some(IntFunc::$none(t));
                    }
                )*
                None
            }

            /// Calls it, and gives its result if it has one. None, and no call, when the arguments are not of its type.
            pub fn call(&self, ctx: impl AsContextMut, args: &[Val]) -> Option<Result<Option<i32>, Error>> {
                Some(match (self, args) {
                    $(
                        (IntFunc::$one(f), [$(Val::I32($a)),*]) => f.call(ctx, ($(*$a,)*)).map(Some),
                        (IntFunc::$none(f), [$(Val::I32($a)),*]) => f.call(ctx, ($(*$a,)*)).map(|()| None),
                    )*
                    _ => return None,
                })
            }
        }
    };
}
int_func! {
    I0 V0 ();
    I1 V1 (a: i32);
    I2 V2 (a: i32, b: i32);
    I3 V3 (a: i32, b: i32, c: i32);
    I4 V4 (a: i32, b: i32, c: i32, d: i32);
    I5 V5 (a: i32, b: i32, c: i32, d: i32, e: i32);
    I6 V6 (a: i32, b: i32, c: i32, d: i32, e: i32, f1: i32);
    I7 V7 (a: i32, b: i32, c: i32, d: i32, e: i32, f1: i32, g: i32);
    I8 V8 (a: i32, b: i32, c: i32, d: i32, e: i32, f1: i32, g: i32, h: i32);
    I9 V9 (a: i32, b: i32, c: i32, d: i32, e: i32, f1: i32, g: i32, h: i32, i: i32);
    I10 V10 (a: i32, b: i32, c: i32, d: i32, e: i32, f1: i32, g: i32, h: i32, i: i32, j: i32);
}
