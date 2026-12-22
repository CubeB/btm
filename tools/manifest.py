"""The module manifests: combine them, compare them with a kit's, and embed one in its module.

usage: manifest.py combine            writes core/src/play/manifest.json from core/manifest.json and <module>/manifest.json
       manifest.py check              fails when that file is stale
       manifest.py compare FILE       compares it with another combined manifest (the kit's wasm/modules.json)
       manifest.py embed MANIFEST WASM   puts MANIFEST in WASM as the custom section `btm.manifest`
       manifest.py merge BASE EXTRA OUT  writes BASE with EXTRA's groups added to OUT; a group BASE has already fails;
                                         a list of EXTRA (the data words) is appended to BASE's, and an item it has already fails
"""
import json
import os
import re
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
CORE = os.path.join(ROOT, "core", "manifest.json")
COMBINED = os.path.join(ROOT, "core", "src", "play", "manifest.json")
KINDS = os.path.join(ROOT, "core", "src", "play", "routes_gen.rs")
SECTION = b"btm.manifest"
HEADER = b"\0asm\x01\0\0\0"


def read(path):
    with open(path, encoding="utf-8") as f:
        return json.load(f)


def read_module(path):
    """A module's manifest, with the names of the kinds it publishes turned into the numbers the kit and the core use."""
    own = read(path)
    if "publishes" in own:
        with open(KINDS, encoding="utf-8") as f:
            block = f.read().partition("pub mod kind {")[2].partition("\n}")[0]
        kinds = dict(re.findall(r"pub const (\w+): u32 = (\d+);", block))
        numbers = {}
        for name, size in own["publishes"].items():
            number = name if name.isdecimal() else kinds.get(name)
            if number is None:
                sys.exit(f"{path}: publishes {name}, which is no event kind")
            if number in numbers:
                sys.exit(f"{path}: publishes kind {number} twice")
            numbers[number] = size
        own["publishes"] = numbers
    return own


def combine():
    core = read(CORE)
    out = {k: v for k, v in core.items() if k not in ("majors", "signatures", "calls", "adapters", "modules")}
    majors = dict(core["majors"])
    signatures = {}
    modules = []
    for placed in core["modules"]:
        name = placed["name"]
        own = read_module(os.path.join(ROOT, name, "manifest.json"))
        if own["name"] != name:
            sys.exit(f"{name}/manifest.json: names the module {own['name']}")
        iface = own["interface"]
        if iface in majors:
            sys.exit(f"{name}: the interface {iface} has a provider already")
        if own["exports"] != list(own["slots"]):
            sys.exit(f"{name}: exports and slots differ")
        native = core["signatures"].get(iface, {})
        both = [s for s in {**native, **placed.get("engine", {})} if s in own["slots"]]
        if both:
            sys.exit(f"{name}: {', '.join(both)}: a slot of both the module and the core")
        majors[iface] = own["majors"][iface]
        signatures[iface] = {**own["slots"], **native}
        modules.append({**own, **placed})
    for group, slots in core["signatures"].items():
        signatures.setdefault(group, slots)
    out["majors"] = dict(sorted(majors.items()))
    out["signatures"] = dict(sorted(signatures.items()))
    out["adapters"] = core["adapters"]
    out["modules"] = modules
    return out


def differences(a, b, path=""):
    if isinstance(a, dict) and isinstance(b, dict):
        for k in sorted(a.keys() | b.keys()):
            at = f"{path}/{k}"
            if k not in a:
                yield f"{at}: only in the other"
            elif k not in b:
                yield f"{at}: missing from the other"
            else:
                yield from differences(a[k], b[k], at)
    elif isinstance(a, list) and isinstance(b, list) and len(a) == len(b):
        for i, (x, y) in enumerate(zip(a, b)):
            name = x.get("name", i) if isinstance(x, dict) else i
            yield from differences(x, y, f"{path}/{name}")
    elif type(a) is not type(b) or a != b:
        yield f"{path}: {json.dumps(a)} here, {json.dumps(b)} in the other"


def uleb(n):
    out = bytearray()
    while True:
        n, low = n >> 7, n & 0x7F
        out.append(low | (0x80 if n else 0))
        if not n:
            return bytes(out)


def read_uleb(data, at):
    value = shift = 0
    while True:
        byte = data[at]
        value |= (byte & 0x7F) << shift
        at, shift = at + 1, shift + 7
        if byte < 0x80:
            return value, at


def embed(wasm, manifest):
    if wasm[:8] != HEADER:
        sys.exit("not a WASM module")
    out = bytearray(HEADER)
    at = 8
    while at < len(wasm):
        size, body = read_uleb(wasm, at + 1)
        end = body + size
        if end > len(wasm):
            sys.exit("a section runs past the end of the module")
        ours = False
        if wasm[at] == 0:
            length, name = read_uleb(wasm, body)
            ours = wasm[name:name + length] == SECTION
        if not ours:
            out += wasm[at:end]
        at = end
    text = json.dumps(manifest, separators=(",", ":"), ensure_ascii=False).encode()
    payload = uleb(len(SECTION)) + SECTION + text
    return bytes(out) + b"\0" + uleb(len(payload)) + payload


def main(args):
    if args == ["combine"]:
        text = json.dumps(combine(), indent=1, ensure_ascii=False) + "\n"
        with open(COMBINED, "w", encoding="utf-8", newline="\n") as f:
            f.write(text)
    elif args == ["check"] or (len(args) == 2 and args[0] == "compare"):
        other = COMBINED if args[0] == "check" else args[1]
        found = list(differences(combine(), read(other)))
        for line in found:
            print(line)
        if found:
            sys.exit(f"{other}: {len(found)} differences" + (": run tools/manifest.py combine" if args[0] == "check" else ""))
    elif len(args) == 4 and args[0] == "merge":
        base, extra = read(args[1]), read(args[2])
        for key, add in extra.items():
            have = base.setdefault(key, type(add)())
            if isinstance(have, list) and isinstance(add, list):
                if set(have) & set(add):
                    sys.exit(f"{args[2]}: {key} overlaps {args[1]}")
                have.extend(add)
                continue
            if not isinstance(have, dict) or not isinstance(add, dict) or have.keys() & add.keys():
                sys.exit(f"{args[2]}: {key} overlaps {args[1]}")
            have.update(add)
        with open(args[3], "w", encoding="utf-8") as f:
            json.dump(base, f, indent=1)
    elif len(args) == 3 and args[0] == "embed":
        with open(args[2], "rb") as f:
            wasm = f.read()
        wasm = embed(wasm, read_module(args[1]))
        with open(args[2], "wb") as f:
            f.write(wasm)
    else:
        sys.exit(__doc__)


if __name__ == "__main__":
    main(sys.argv[1:])
