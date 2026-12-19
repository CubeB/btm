//! The canonical-NaN refusal (specs/engine-core.md, section 4.9; docs/module-abi.md, section 3.3): the loader reads every
//! function body of a module as the file holds it and refuses a module whose float operations are not wrapped.
use wasmparser::{BinaryReaderError, Operator as O, Parser, Payload, TypeRef};

/// The float operation of the list that `op` is, with the width of its result, and its name.
fn listed(op: &O) -> Option<(bool, &'static str)> {
    Some(match op {
        O::F32Add => (false, "f32.add"),
        O::F32Sub => (false, "f32.sub"),
        O::F32Mul => (false, "f32.mul"),
        O::F32Div => (false, "f32.div"),
        O::F32Sqrt => (false, "f32.sqrt"),
        O::F32Min => (false, "f32.min"),
        O::F32Max => (false, "f32.max"),
        O::F32Ceil => (false, "f32.ceil"),
        O::F32Floor => (false, "f32.floor"),
        O::F32Trunc => (false, "f32.trunc"),
        O::F32Nearest => (false, "f32.nearest"),
        O::F32DemoteF64 => (false, "f32.demote_f64"),
        O::F64Add => (true, "f64.add"),
        O::F64Sub => (true, "f64.sub"),
        O::F64Mul => (true, "f64.mul"),
        O::F64Div => (true, "f64.div"),
        O::F64Sqrt => (true, "f64.sqrt"),
        O::F64Min => (true, "f64.min"),
        O::F64Max => (true, "f64.max"),
        O::F64Ceil => (true, "f64.ceil"),
        O::F64Floor => (true, "f64.floor"),
        O::F64Trunc => (true, "f64.trunc"),
        O::F64Nearest => (true, "f64.nearest"),
        O::F64PromoteF32 => (true, "f64.promote_f32"),
        _ => return None,
    })
}

/// The name of a vector float operation (`f32x4.add`), or None for any other operator.
fn vector_float(op: &O) -> Option<String> {
    let debug = format!("{op:?}");
    let name = debug.split([' ', '{', '(']).next().unwrap_or("");
    let (shape, rest) = match name.strip_prefix("F32x4") {
        Some(r) => ("f32x4", r),
        None => ("f64x2", name.strip_prefix("F64x2")?),
    };
    let arithmetic = [
        "Add", "Sub", "Mul", "Div", "Sqrt", "Min", "Max", "Ceil", "Floor", "Trunc", "Nearest", "DemoteF64x2Zero", "PromoteLowF32x4",
        "RelaxedMadd", "RelaxedNmadd", "RelaxedMin", "RelaxedMax",
    ];
    if !arithmetic.contains(&rest) {
        return None;
    }
    let mut snake = String::new();
    for c in rest.chars() {
        if c.is_ascii_uppercase() && !snake.is_empty() {
            snake.push('_');
        }
        snake.push(c.to_ascii_lowercase());
    }
    Some(format!("{shape}.{snake}"))
}

/// Whether `rest` starts with the six instructions of the wrap for a result of the given width.
fn wrapped(rest: &[O], wide: bool) -> bool {
    let [O::LocalTee { local_index: l }, c, O::LocalGet { local_index: a }, O::LocalGet { local_index: b }, eq, O::Select, ..] = rest else {
        return false;
    };
    let constant = match (c, wide) {
        (O::F32Const { value }, false) => value.bits() == 0x7fc0_0000,
        (O::F64Const { value }, true) => value.bits() == 0x7ff8_0000_0000_0000,
        _ => false,
    };
    let compare = matches!((eq, wide), (O::F32Eq, false) | (O::F64Eq, true));
    constant && compare && l == a && l == b
}

/// The first reason the module breaks the rule, as the kit words it (`function <n>: <instruction> is not wrapped`):
/// the lowest function index, imported functions first, and the first such operation of its body. None when it keeps the rule.
/// A module that cannot be read gives None too: the loader has judged it by then.
pub fn refusal(wasm: &[u8]) -> Option<String> {
    scan(wasm).ok().flatten()
}

fn scan(wasm: &[u8]) -> Result<Option<String>, BinaryReaderError> {
    let mut index = 0u32;
    for payload in Parser::new(0).parse_all(wasm) {
        match payload? {
            Payload::ImportSection(imports) => {
                for import in imports {
                    if matches!(import?.ty, TypeRef::Func(_)) {
                        index += 1;
                    }
                }
            }
            Payload::CodeSectionEntry(body) => {
                let ops = body.get_operators_reader()?.into_iter().collect::<Result<Vec<_>, _>>()?;
                for (i, op) in ops.iter().enumerate() {
                    if let Some((wide, name)) = listed(op) {
                        if !wrapped(&ops[i + 1..], wide) {
                            return Ok(Some(format!("function {index}: {name} is not wrapped")));
                        }
                    } else if let Some(name) = vector_float(op) {
                        return Ok(Some(format!("function {index}: {name} is a vector float operation")));
                    }
                }
                index += 1;
            }
            _ => {}
        }
    }
    Ok(None)
}
