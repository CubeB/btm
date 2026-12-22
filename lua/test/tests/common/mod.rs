#![allow(dead_code)]

pub use btm_lua_test::*;

/// The module with a fake set and a counter for the script numbers that probes load.
pub struct T<R> {
    pub l: Lua<R>,
    next: i32,
}

pub const MIB: u32 = 1 << 20;

impl<R: Runtime> T<R> {
    pub fn new(l: Lua<R>) -> Self {
        T { l, next: 100 }
    }

    /// Starts every mod.
    pub fn started(mut self) -> Self {
        for m in 0..self.l.mods.len() {
            assert_eq!(self.l.start(m), 0, "Start of mod {m}");
        }
        self
    }

    /// Loads a chunk as a new script of mod m: its script number, and Load's result.
    pub fn load(&mut self, m: usize, text: &str) -> (i32, i32) {
        self.next += 1;
        let s = self.next;
        let r = self.l.load(m, s, &format!("s{s}.lua"), text);
        (s, r)
    }

    /// Loads a chunk that must load: its script number.
    pub fn script(&mut self, m: usize, text: &str) -> i32 {
        let (s, r) = self.load(m, text);
        assert_eq!(r, 0, "load failed: {}", self.l.message(m));
        s
    }

    /// Runs `body` as a function in a new script of mod m, which needs a store: its results, as tostring gives them
    /// and joined by spaces, or "error: " and the error.
    pub fn probe(&mut self, m: usize, body: &str) -> String {
        let text = format!(
            "local function body()\n{body}\nend\nlocal r = table.pack(pcall(body))\nlocal out = {{}}\n\
             for i = 2, r.n do out[#out + 1] = tostring(r[i]) end\n\
             local s = r[1] and table.concat(out, ' ') or 'error: ' .. tostring(r[2])\n\
             assert(Store.write(0, string.pack('<s4', s)))"
        );
        let (_, r) = self.load(m, &text);
        assert_eq!(r, 0, "probe failed to load: {}", self.l.message(m));
        let st = self.l.store_bytes(m);
        let n = u32::from_le_bytes(st[..4].try_into().unwrap()) as usize;
        String::from_utf8_lossy(&st[4..4 + n]).to_string()
    }
}

/// Defines a test of each runtime from a function generic over it.
#[macro_export]
macro_rules! both {
    ($name:ident, $mods:expr, $body:ident) => {
        mod $name {
            use super::*;
            #[test]
            fn wasmi() {
                $body(T::new(interp::lua(&$mods)));
            }
            #[cfg(feature = "jit")]
            #[test]
            fn wasmtime() {
                $body(T::new(jit::lua(&$mods)));
            }
        }
    };
}
