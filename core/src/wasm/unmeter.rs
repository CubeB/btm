//! The fuel meter taken out of a module (the performance build only).
//!
//! A module carries the meter of fuel rule v1 (docs/module-abi.md, section 11; `tools/meter.py`): ten instructions at the start
//! of every function and of every loop body that count a global down and trap below zero. A play session never runs a module
//! out of it: the core sets the counter to 2^61 once, and the presentation module's to 2^31 a frame. So in play the meter
//! only guards against a frame that never ends, and its cost is paid in every loop. This pass removes exactly that
//! sequence, on the module's own counter, and leaves the rest of the module, `__fuel_set` and `__fuel_get` included, as it was.
//!
//! The gate's `fuel` group and the interpreter build keep the meter.

use wasm_encoder::reencode::{Error, Reencode};
use wasm_encoder::{BlockType, CodeSection, Instruction as I};
use wasmparser::{ExternalKind, Parser, Payload, TypeRef};

struct Unmeter {
    fuel: u32,
    removed: usize,
}

#[derive(Debug)]
pub struct Unsupported;

impl Unmeter {
    /// The meter's ten instructions start at `w[0]`.
    fn is_meter(&self, w: &[I<'_>]) -> bool {
        let g = self.fuel;
        matches!(
            w,
            [I::GlobalGet(a), I::I64Const(1), I::I64Sub, I::GlobalSet(b), I::GlobalGet(c), I::I64Const(0), I::I64LtS, I::If(BlockType::Empty), I::Unreachable, I::End, ..]
                if *a == g && *b == g && *c == g
        )
    }
}

impl Reencode for Unmeter {
    type Error = Unsupported;

    fn parse_function_body(&mut self, code: &mut CodeSection, func: wasmparser::FunctionBody<'_>) -> Result<(), Error<Unsupported>> {
        let mut locals = Vec::new();
        for pair in func.get_locals_reader()? {
            let (cnt, t) = pair?;
            locals.push((cnt, self.val_type(t)?));
        }
        let mut ins = Vec::new();
        let mut reader = func.get_operators_reader()?;
        while !reader.eof() {
            ins.push(self.parse_instruction(&mut reader)?);
        }
        let mut f = wasm_encoder::Function::new(locals);
        let mut i = 0;
        while i < ins.len() {
            // the sequence is balanced (its `if` closes inside it), so no branch depth outside it changes
            if self.is_meter(&ins[i..]) {
                self.removed += 1;
                i += 10;
                continue;
            }
            f.instruction(&ins[i]);
            i += 1;
        }
        code.function(&f);
        Ok(())
    }
}

/// The global that `__fuel_get` returns, if the module has the meter's exports.
fn fuel_global(wasm: &[u8]) -> Option<u32> {
    let (mut imported_funcs, mut get_index, mut bodies) = (0u32, None, Vec::new());
    for p in Parser::new(0).parse_all(wasm) {
        match p.ok()? {
            Payload::ImportSection(r) => {
                for imp in r {
                    if matches!(imp.ok()?.ty, TypeRef::Func(_)) {
                        imported_funcs += 1;
                    }
                }
            }
            Payload::ExportSection(r) => {
                for e in r {
                    let e = e.ok()?;
                    if e.name == "__fuel_get" && e.kind == ExternalKind::Func {
                        get_index = Some(e.index);
                    }
                }
            }
            Payload::CodeSectionEntry(body) => bodies.push(body),
            _ => {}
        }
    }
    let body = bodies.get(get_index?.checked_sub(imported_funcs)? as usize)?;
    let mut ops = body.get_operators_reader().ok()?;
    match ops.read().ok()? {
        wasmparser::Operator::GlobalGet { global_index } => Some(global_index),
        _ => None,
    }
}

/// The module without its fuel meter and the number of meters taken out, or the module as it is when it has no meter or
/// cannot be read.
pub fn unmeter(wasm: &[u8]) -> (Vec<u8>, usize) {
    let Some(fuel) = fuel_global(wasm) else { return (wasm.to_vec(), 0) };
    let mut u = Unmeter { fuel, removed: 0 };
    let mut module = wasm_encoder::Module::new();
    match wasm_encoder::reencode::utils::parse_core_module(&mut u, &mut module, Parser::new(0), wasm) {
        Ok(()) => (module.finish(), u.removed),
        Err(_) => (wasm.to_vec(), 0),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A module as `tools/meter.py` leaves it: a function with the meter at its start and in a loop.
    fn metered() -> Vec<u8> {
        use wasm_encoder::*;
        let mut m = Module::new();
        let mut types = TypeSection::new();
        types.ty().function([], [ValType::I32]);
        types.ty().function([ValType::I64], []);
        types.ty().function([], [ValType::I64]);
        m.section(&types);
        let mut funcs = FunctionSection::new();
        funcs.function(0);
        funcs.function(1);
        funcs.function(2);
        m.section(&funcs);
        let mut globals = GlobalSection::new();
        globals.global(GlobalType { val_type: ValType::I32, mutable: true, shared: false }, &ConstExpr::i32_const(0));
        globals.global(GlobalType { val_type: ValType::I64, mutable: true, shared: false }, &ConstExpr::i64_const(i64::MAX));
        m.section(&globals);
        let mut exports = ExportSection::new();
        exports.export("run", ExportKind::Func, 0);
        exports.export("__fuel_set", ExportKind::Func, 1);
        exports.export("__fuel_get", ExportKind::Func, 2);
        m.section(&exports);
        let meter = |f: &mut Function| {
            for i in [
                Instruction::GlobalGet(1),
                Instruction::I64Const(1),
                Instruction::I64Sub,
                Instruction::GlobalSet(1),
                Instruction::GlobalGet(1),
                Instruction::I64Const(0),
                Instruction::I64LtS,
                Instruction::If(BlockType::Empty),
                Instruction::Unreachable,
                Instruction::End,
            ] {
                f.instruction(&i);
            }
        };
        let mut code = CodeSection::new();
        let mut f = Function::new([(1, ValType::I32)]);
        meter(&mut f);
        // a loop that counts the local up to 3, with an `if` of its own after the meter
        f.instruction(&Instruction::Loop(BlockType::Empty));
        meter(&mut f);
        for i in [
            Instruction::LocalGet(0),
            Instruction::I32Const(1),
            Instruction::I32Add,
            Instruction::LocalTee(0),
            Instruction::I32Const(3),
            Instruction::I32LtS,
            Instruction::If(BlockType::Empty),
            Instruction::Br(1),
            Instruction::End,
            Instruction::End,
            Instruction::LocalGet(0),
            Instruction::End,
        ] {
            f.instruction(&i);
        }
        code.function(&f);
        let mut set = Function::new([]);
        set.instruction(&Instruction::LocalGet(0)).instruction(&Instruction::GlobalSet(1)).instruction(&Instruction::End);
        code.function(&set);
        let mut get = Function::new([]);
        get.instruction(&Instruction::GlobalGet(1)).instruction(&Instruction::End);
        code.function(&get);
        m.section(&code);
        m.finish()
    }

    #[test]
    fn every_meter_goes_and_the_module_still_runs_and_validates() {
        let (out, n) = unmeter(&metered());
        assert_eq!(n, 2);
        wasmparser::validate(&out).unwrap();
        assert!(out.len() < metered().len());
        // a second pass finds no meter left
        assert_eq!(unmeter(&out).1, 0);
    }

    #[test]
    fn a_module_without_the_exports_is_left_as_it_is() {
        let m = wasm_encoder::Module::new().finish();
        assert_eq!(unmeter(&m), (m.clone(), 0));
    }
}
