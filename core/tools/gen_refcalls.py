"""Builds src/play/refcalls.txt: for the scenarios that still differ, the scalar reads and writes of the stored module recordings
(/data/tests/replay), resolved against /data/layout.json, so a probe build can compare its own state with them at each module call.

    python3 -I tools/gen_refcalls.py OUT SCENARIO...
"""
import json, re, sys, os

KIT = "/data"
lay = json.load(open(f"{KIT}/layout.json"))["records"]
windows = json.load(open(f"{KIT}/tests/replay/windows.json"))


def field(rec, name):
    for f in lay[rec]["fields"]:
        if f["name"] == name:
            return f
    return None


def parse_val(txt, ftype, size):
    m = re.fullmatch(r"-?\d+", txt)
    if m:
        v = int(txt)
    elif re.fullmatch(r"0x[0-9a-fA-F]+", txt):
        v = int(txt, 16)
    elif re.fullmatch(r"f32:0x[0-9a-fA-F]+", txt):
        v = int(txt[6:], 16)
    elif re.fullmatch(r"\(-?\d+,-?\d+\)", txt):
        x, y = map(int, txt[1:-1].split(","))
        v = (x & 0xffff) | ((y & 0xffff) << 16)
    elif txt == "null" and ("Ref" in ftype or "*" in ftype):
        v = 0
    else:
        return None
    if size not in (1, 2, 4):
        return None
    return v & ((1 << (8 * size)) - 1)


def resolve(path, val):
    """-> (kind, offset, size, value) or None"""
    m = re.fullmatch(r"rng\.(main|load|seed)", path)
    if m:
        v = parse_val(val, "", 4)
        return None if v is None else ("R", ["main", "load", "seed"].index(m.group(1)), 4, v, path)
    m = re.fullmatch(r"(Game|SimGlobals)\.(\w+)", path)
    if m:
        f = field(m.group(1), m.group(2))
        if not f:
            return None
        v = parse_val(val, f["type"], f["size"])
        return None if v is None else ("G" if m.group(1) == "Game" else "S", f["offset"], f["size"], v, path)
    m = re.fullmatch(r"(Player|Unit|UnitDef)#(\d+)\.(\w+)", path)
    if m:
        rec, idx, name = m.group(1), int(m.group(2)), m.group(3)
        if rec == "Unit" and name in ("posX", "posY", "posZ"):
            f = {"offset": 106 + 4 * "XYZ".index(name[3]), "size": 4, "type": "int"}
        else:
            f = field(rec, name)
        if not f:
            return None
        v = parse_val(val, f["type"], f["size"])
        if v is None:
            return None
        base = lay[rec]["size"] * idx + f["offset"]
        if rec == "Player":
            return ("G", field("Game", "players")["offset"] + base, f["size"], v, path)
        return ("U" if rec == "Unit" else "D", base, f["size"], v, path)
    return None


def main():
    out, scen = sys.argv[1], sys.argv[2:]
    res = []
    for s in scen:
        sec = []
        for mod in sorted(os.listdir(f"{KIT}/tests/replay")):
            p = f"{KIT}/tests/replay/{mod}/{s}.txt"
            if not os.path.isfile(p):
                continue
            win = windows.get(f"{mod}/{s}")
            lo, hi = (win if win else (1, 10**9))
            calls, cur = [], None
            seen_i = False
            for line in open(p):
                line = line.rstrip("\n")
                if line.startswith("call "):
                    _, t, slot = line.split(" ", 2)
                    cur = None
                    if t.isdigit() and lo <= int(t) <= hi:
                        cur = {"t": int(t), "slot": slot, "r": [], "w": [], "o": None}
                        calls.append(cur)
                        seen_i = False
                    continue
                if cur is None or not line.startswith("  "):
                    continue
                if line.startswith("  i "):
                    seen_i = True
                    continue
                m = re.match(r"  ([rwo]) (\S+) (.*)", line)
                if not m:
                    continue
                k, path, val = m.groups()
                if k == "r" and not seen_i:
                    x = resolve(path, val)
                    if x:
                        cur["r"].append(x)
                elif k == "w":
                    x = resolve(path, val)
                    if x:
                        cur["w"].append(x)
                elif k == "o" and path == "result" and re.fullmatch(r"-?\d+", val):
                    cur["o"] = int(val) & 0xffffffff
            if calls:
                sec.append((mod, calls))
        if sec:
            res.append((s, sec))
    with open(out, "w") as f:
        for s, sec in res:
            f.write(f"@ {s}\n")
            for mod, calls in sec:
                for c in calls:
                    f.write(f"C {mod} {c['t']} {c['slot']} {'' if c['o'] is None else c['o']}\n")
                    for k in ("r", "w"):
                        for (kind, off, size, v, path) in c[k]:
                            f.write(f"{k} {kind} {off} {size} {v} {path}\n")
    print(os.path.getsize(out), "bytes")


main()
