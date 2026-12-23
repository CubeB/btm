"""Error unwinding for a Lua module that never rewinds (lua/src/unwind.c), in place of Binaryen's Asyncify.

usage: wasm_unwind.py LINKED.wasm -o OUT.wasm

asyncify.start_unwind becomes the setting of a flag and asyncify.stop_unwind its clearing. After each call that can lead to a start_unwind, as
any call through the table can, the caller returns at once when the flag is set, with zeros for its results. btm_try is left as it is: it
looks at its own flag, so the unwind ends there. The module's imports may not unwind, and it has to keep the linker's names: this runs
before wasm-opt, which could inline btm_try.
"""
import argparse
import os
import re
import subprocess
import sys
import tempfile

START, STOP, CATCH, THROW = "$asyncify_start_unwind", "$asyncify_stop_unwind", "$btm_try", "$btm_throw"
FUNC = re.compile(r"  \(func (\$\S+)(?= |$)")
CALL = re.compile(r"\s+call (\S+)$")
INDIRECT = re.compile(r"\s+call_indirect\b")


def functions_that_throw(calls):
    """The names of those whose calls can lead to START, and "*" for a call through the table."""
    throws = {START, "*"}
    while True:
        more = {f for f, c in calls.items() if f != CATCH and f not in throws and c & throws}
        if not more:
            return throws
        throws |= more


def unwind(text):
    """The module's text, one instruction a line as `wasm-tools print` gives it, with the unwinding in it."""
    lines = text.split("\n")
    calls, now = {}, None
    for line in lines:
        if line.startswith("  (func "):
            m = FUNC.match(line)
            if not m or m[1] in calls:
                sys.exit(f"wasm_unwind: a function without a name of its own: {line.strip()}")
            now = m[1]
            calls[now] = set()
        elif m := CALL.match(line):
            calls[now].add(m[1])
        elif INDIRECT.match(line):
            calls[now].add("*")
        elif re.match(r"\s+(return_call|call_ref|try|throw)", line):
            sys.exit(f"wasm_unwind: an instruction this pass doesn't know: {line.strip()}")
    imported = set(re.findall(r'^  \(import "\S*" "\S*" \(func (\$\S+) ', text, re.M))
    unknown = {c for made in calls.values() for c in made} - set(calls) - imported - {"*"}
    if unknown or not {START, STOP} <= imported or not {CATCH, THROW} <= set(calls) or START not in calls[THROW]:
        sys.exit(f"wasm_unwind: not a module of lua/src/unwind.c, or without its names {sorted(unknown)}")
    if [f for f, c in calls.items() if c & {START, STOP}] not in ([THROW, CATCH], [CATCH, THROW]):
        sys.exit("wasm_unwind: something else than btm_throw and btm_try starts or stops an unwind")

    throws = functions_that_throw(calls)
    out, now, zeros = [], None, []
    for line in lines:
        if re.match(r'  \(import "asyncify" ', line):
            continue
        if m := FUNC.match(line):
            now = m[1]
            result = re.search(r"\(result ([^)]*)\)", line)
            zeros = [f"    {t}.const 0" for t in (result[1].split() if result else [])]
        m = CALL.match(line)
        if m and m[1] == START:
            out += ["    drop", "    i32.const 1", "    global.set $unwinding"]
            continue
        if m and m[1] == STOP:
            out += ["    i32.const 0", "    global.set $unwinding"]
            continue
        out.append(line)
        if now != CATCH and (m and m[1] in throws or INDIRECT.match(line)):
            out += ["    global.get $unwinding", "    if", *zeros, "    return", "    end"]
    end = max(i for i, line in enumerate(out) if line == ")")
    out.insert(end, "  (global $unwinding (mut i32) i32.const 0)")
    return "\n".join(out)


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("module")
    parser.add_argument("-o", "--output", required=True)
    args = parser.parse_args()
    tool = os.environ.get("WASM_TOOLS", "wasm-tools")
    text = subprocess.run([tool, "print", args.module], check=True, capture_output=True, encoding="utf-8").stdout
    with tempfile.TemporaryDirectory() as folder:
        path = os.path.join(folder, "module.wat")
        with open(path, "w", encoding="utf-8", newline="\n") as f:
            f.write(unwind(text))
        subprocess.run([tool, "parse", path, "-o", args.output], check=True)


if __name__ == "__main__":
    main()
