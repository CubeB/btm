"""Canonical NaNs for a wasm module: wrap each float operation whose NaN result is not fixed, so every host computes the same bits.

    python3 wasm_nan.py module.wasm -o wrapped.wasm [--wasm-tools PATH]
    python3 wasm_nan.py wrapped.wasm --check

The pass uses only the standard library and wasm-tools, found at --wasm-tools, in $WASM_TOOLS or on PATH. It reads the text
`wasm-tools print` writes, line by line: each function's header on one line indented by two spaces, its `(local ...)` lines
indented by four, one instruction a line. It was written against wasm-tools 1.262.0, the version tools.wasm-tools of the
module manifest pins; a printer that lays the text out otherwise can make it misread a module.

The rule (version 1, the "nan" entry of the module manifest):

    Each f32 and f64 add, sub, mul, div, sqrt, min, max, ceil, floor, trunc and nearest, each f32.demote_f64 and each
    f64.promote_f32 is followed at once by local.tee L, the canonical NaN constant of its type, local.get L,
    local.get L, the eq of its type and select, with one local L of that type. A module has no vector float
    arithmetic.

WebAssembly leaves the sign and payload of a NaN these operations return to the hardware; the wrapping replaces any NaN
by the canonical one (f32 0x7fc00000, f64 0x7ff8000000000000) and leaves every other result alone. neg, abs and copysign
change only the sign bit and keep a NaN's payload on every host, a conversion from an integer never makes a NaN, and
loads, stores, constants and reinterpretations keep the bits they are given, so none of those is wrapped.

The pass adds one f32 local and one f64 local to each function that needs them, after the locals it has, so no index
moves; it adds no function, loop or global, so the fuel pass (wasm_fuel.py) counts the same before and after, and the
two passes give the same bytes in either order. An operation that is already wrapped is left as it is, and a module
with nothing to wrap comes back byte for byte. A vector float operation has no wrapped form, and the pass refuses the
module. `--check` lists every operation that is not wrapped and every vector float operation, as a loader refuses them.
"""

import argparse
import os
import re
import shutil
import subprocess
import sys

RULE = ("Each f32 and f64 add, sub, mul, div, sqrt, min, max, ceil, floor, trunc and nearest, each f32.demote_f64 and each"
        " f64.promote_f32 is followed at once by local.tee L, the canonical NaN constant of its type, local.get L, local.get L,"
        " the eq of its type and select, with one local L of that type. A module has no vector float arithmetic.")
VERSION = 1
ARITHMETIC = ("add", "sub", "mul", "div", "sqrt", "min", "max", "ceil", "floor", "trunc", "nearest")
WRAPPED = {f"{t}.{op}": t for t in ("f32", "f64") for op in ARITHMETIC}
WRAPPED["f32.demote_f64"] = "f32"
WRAPPED["f64.promote_f32"] = "f64"
VECTOR = re.compile(r"^(?:f32x4|f64x2)\.(?:add|sub|mul|div|sqrt|min|max|ceil|floor|trunc|nearest|demote_f64x2_zero|promote_low_f32x4"
                    r"|relaxed_madd|relaxed_nmadd|relaxed_min|relaxed_max)$")
COMMENT = re.compile(r"\(;.*?;\)|;;.*$")
FUNC = re.compile(r"^  \(func ")
FUNC_INDEX = re.compile(r"\(;(\d+);\)")
LOCALS = re.compile(r"^    \(local ")


class NanError(Exception):
    pass


def find_wasm_tools(path=None):
    found = path or os.environ.get("WASM_TOOLS") or shutil.which("wasm-tools")
    if not found:
        raise NanError("wasm-tools not found: pass --wasm-tools, set WASM_TOOLS or put wasm-tools on PATH")
    return found


def tool(wasm_tools, args, data):
    result = subprocess.run([wasm_tools, *args], input=data, capture_output=True)
    if result.returncode:
        raise NanError(f"wasm-tools {' '.join(args)} failed: {result.stderr.decode(errors='replace').strip()}")
    return result.stdout


def instruction(line):
    """A line of a function body as its instruction text, without comments and surrounding space."""
    return " ".join(COMMENT.sub("", line).split())


def wrap_lines(kind, local):
    return [f"local.tee {local}", f"{kind}.const nan", f"local.get {local}", f"local.get {local}", f"{kind}.eq", "select"]


def wrapped_at(body, i, kind):
    """Whether the six instructions after body[i] wrap a result of the given type."""
    following = [instruction(line) for line in body[i + 1:i + 7]]
    if len(following) < 6 or not following[0].startswith("local.tee "):
        return False
    return following == wrap_lines(kind, following[0].split(" ", 1)[1])


def items(text):
    """The top-level items of an s-expression's contents: tokens and parenthesised groups."""
    out, depth, current = [], 0, ""
    for char in text:
        if char == "(":
            depth += 1
        elif char == ")":
            depth -= 1
        if depth == 0 and char.isspace():
            if current:
                out.append(current)
            current = ""
        else:
            current += char
    if current:
        out.append(current)
    return out


def declared(text, keyword):
    """How many values the `(param ...)` or `(local ...)` groups of a line declare."""
    count = 0
    for group in items(COMMENT.sub("", text).strip()):
        if group.startswith("(") and group.endswith(")"):
            inner = items(group[1:-1])
            if inner and inner[0] == keyword:
                values = inner[1:]
                count += 1 if values and values[0].startswith("$") else len(values)
    return count


def open_parens(line):
    """The parentheses a line opens minus those it closes, outside quoted names and strings."""
    bare = re.sub(r'"(?:[^"\\]|\\.)*"', "", line)
    return bare.count("(") - bare.count(")")


def header_params(line):
    inner = COMMENT.sub("", line).strip()
    if inner.startswith("(func"):
        inner = inner[len("(func"):]
    return declared(inner, "param")


def functions(lines):
    """(header index, first body index, end index) of each function the module defines, in the printed text."""
    i = 0
    while i < len(lines):
        if FUNC.match(lines[i]) and open_parens(lines[i]) > 0:
            start = i
            i += 1
            while i < len(lines) and LOCALS.match(lines[i]):
                i += 1
            body = i
            while i < len(lines) and lines[i] != "  )":
                i += 1
            yield start, body, i
        i += 1


def problems_text(text):
    """The reasons the printed module breaks the rule: each operation not wrapped, each vector float operation."""
    lines = text.split("\n")
    problems = []
    for start, body, end in functions(lines):
        found = FUNC_INDEX.search(lines[start])
        where = f"function {found.group(1)}" if found else "a function"
        code = lines[body:end]
        for i, line in enumerate(code):
            op = instruction(line)
            if op in WRAPPED and not wrapped_at(code, i, WRAPPED[op]):
                problems.append(f"{where}: {op} is not wrapped")
            elif VECTOR.match(op):
                problems.append(f"{where}: {op} is a vector float operation")
    return problems


def wrap_text(text):
    """The printed module with every operation of the rule wrapped; None when nothing needs it."""
    lines = text.split("\n")
    out = []
    copied = 0
    changed = False
    for start, body, end in functions(lines):
        code = lines[body:end]
        need = []
        for i, line in enumerate(code):
            op = instruction(line)
            if VECTOR.match(op):
                found = FUNC_INDEX.search(lines[start])
                raise NanError(f"function {found.group(1) if found else '?'}: {op} is a vector float operation, which has no wrapped form")
            if op in WRAPPED and not wrapped_at(code, i, WRAPPED[op]):
                need.append(i)
        if not need:
            continue
        changed = True
        base = header_params(lines[start]) + sum(declared(line, "local") for line in lines[start + 1:body])
        kinds = [k for k in ("f32", "f64") if any(WRAPPED[instruction(code[i])] == k for i in need)]
        local = {k: base + n for n, k in enumerate(kinds)}
        out.extend(lines[copied:body])
        out.extend(f"    (local {k})" for k in kinds)
        for i, line in enumerate(code):
            out.append(line)
            if i in need:
                indent = re.match(r"^\s*", line).group(0)
                kind = WRAPPED[instruction(line)]
                out.extend(indent + w for w in wrap_lines(kind, local[kind]))
        copied = end
    if not changed:
        return None
    out.extend(lines[copied:])
    return "\n".join(out)


def wrap(wasm, wasm_tools=None):
    """The wasm bytes of the module with its float operations wrapped; the same bytes when none needs it."""
    wasm_tools = find_wasm_tools(wasm_tools)
    text = wrap_text(tool(wasm_tools, ["print", "-"], wasm).decode())
    if text is None:
        return wasm
    return tool(wasm_tools, ["parse", "-"], text.encode())


def check(wasm, wasm_tools=None):
    """The reasons a module breaks the rule, as a loader refuses it; empty when it keeps it."""
    return problems_text(tool(find_wasm_tools(wasm_tools), ["print", "-"], wasm).decode())


def main():
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("module")
    parser.add_argument("-o", "--output")
    parser.add_argument("--wasm-tools")
    parser.add_argument("--check", action="store_true", help="list what breaks the rule instead of wrapping")
    args = parser.parse_args()
    with open(args.module, "rb") as f:
        data = f.read()
    try:
        if args.check:
            problems = check(data, args.wasm_tools)
            for problem in problems:
                print("FAIL", problem)
            return 1 if problems else 0
        if not args.output:
            parser.error("-o is needed")
        result = wrap(data, args.wasm_tools)
    except NanError as e:
        sys.exit(str(e))
    with open(args.output, "wb") as f:
        f.write(result)
    print(f"wrapped {args.module}: {len(data)} -> {len(result)} bytes")
    return 0


if __name__ == "__main__":
    sys.exit(main())
