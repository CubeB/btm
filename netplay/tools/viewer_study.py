#!/usr/bin/env python3
"""The viewer-invariance study of docs/multiplayer-implementation.md, section 9.6.

Plays one scenario once for each `local_player` given, with the core's state dumps and sync hashes on, and reports:
  * which bytes of the state differ between the runs, named by record and field where the trace schema knows them;
  * whether the sync hashes (the state hash with the viewer's fields masked) are equal at every tick.

    viewer_study.py --core core.exe --game TA_DIR --out DIR [--pres] [--players 0,1] [--ticks 1,300] scenario.txt
"""
import argparse
import json
import os
import subprocess
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
SCHEMA = os.path.join(HERE, "..", "..", "core", "src", "statehash", "trace_schema.json")


LAYOUT = os.path.join(HERE, "..", "..", "core", "src", "play", "layout_gen.rs")
_LAYOUT = {}


def fields_of(_schema, table):
    """The fields of a record of the kit's layout: (offset, size, name), by offset."""
    if not _LAYOUT:
        mod = None
        vals = {}
        for line in open(LAYOUT):
            line = line.strip()
            if line.startswith("pub mod "):
                mod = line.split()[2]
                vals = _LAYOUT.setdefault(mod, {})
            elif line.startswith("pub const ") and mod:
                name = line.split()[2].rstrip(":")
                try:
                    vals[name] = int(line.split("=")[1].strip(" ;"))
                except ValueError:
                    pass
    vals = _LAYOUT.get(table, {})
    out = [(v, vals[n + "_SZ"], n) for n, v in vals.items() if n + "_SZ" in vals]
    # the narrowest field that holds an offset is the one to name
    return sorted(out, key=lambda f: (f[1], f[0]))


def owner_of(fields, mem, base, block_base, addr):
    """The pointer field of a record whose allocation most likely holds `addr`: the nearest block offset at or below it."""
    best = None
    for o, s, n in fields:
        if s != 4:
            continue
        v = int.from_bytes(mem[base + o:base + o + 4], "little")
        if v and block_base + v <= addr and (best is None or v > best[0]):
            best = (v, n)
    return best


def name_in(fields, off):
    for o, s, n in fields:
        if o <= off < o + s:
            return n if s == 1 else "%s+%d" % (n, off - o)
    return "+%d" % off


def read_dump(d, tick):
    meta = {}
    with open(os.path.join(d, "state-%d.txt" % tick)) as f:
        for line in f:
            k, v = line.split()
            meta[k] = int(v)
    with open(os.path.join(d, "state-%d.bin" % tick), "rb") as f:
        return meta, f.read()


def diff(schema, a_dir, b_dir, tick, limit):
    ma, a = read_dump(a_dir, tick)
    mb, b = read_dump(b_dir, tick)
    lines = []
    if ma["alloc_top"] != mb["alloc_top"] or len(a) != len(b):
        lines.append("  the block's top differs: %d and %d" % (ma["alloc_top"], mb["alloc_top"]))
    n = min(len(a), len(b))
    unit_f = fields_of(schema, "Unit")
    player_f = fields_of(schema, "Player")
    game_f = fields_of(schema, "Game")
    sim_f = fields_of(schema, "SimGlobals")
    groups = {}
    # compare in chunks so that equal memory costs little
    step = 4096
    for base in range(0, n, step):
        if a[base:base + step] == b[base:base + step]:
            continue
        for i in range(base, min(base + step, n)):
            if a[i] == b[i]:
                continue
            m = ma
            if m["units"] and m["units"] <= i < m["units"] + m["unit_size"] * m["pool"]:
                key = "Unit." + name_in(unit_f, (i - m["units"]) % m["unit_size"])
                who = "unit %d" % ((i - m["units"]) // m["unit_size"])
            elif m["players"] <= i < m["players"] + m["player_size"] * 11:
                key = "Player." + name_in(player_f, (i - m["players"]) % m["player_size"])
                who = "player %d" % ((i - m["players"]) // m["player_size"])
            elif m["game"] <= i < m["game"] + m["game_size"]:
                key = "Game." + name_in(game_f, i - m["game"])
                who = ""
            elif m["sim"] <= i < m["sim"] + m["sim_size"]:
                key = "SimGlobals." + name_in(sim_f, i - m["sim"])
                who = ""
            elif i < m["block_base"]:
                key = "low memory (module data, scratch) page %d" % (i // 65536)
                who = ""
            else:
                g1 = owner_of(game_f, a, m["game"], m["block_base"], i)
                g2 = owner_of(sim_f, a, m["sim"], m["block_base"], i)
                cands = [("Game." + g1[1], g1[0])] if g1 else []
                cands += [("SimGlobals." + g2[1], g2[0])] if g2 else []
                if cands:
                    nm, v = max(cands, key=lambda c: c[1])
                    key = "block, at or after *%s" % nm
                    who = "+%d" % (i - m["block_base"] - v)
                else:
                    key = "block, other records"
                    who = "@%d" % i
            g = groups.setdefault(key, [0, []])
            g[0] += 1
            if len(g[1]) < 4:
                g[1].append("%s %02x/%02x" % (who, a[i], b[i]))
    for key in sorted(groups):
        cnt, ex = groups[key]
        lines.append("  %-52s %6d bytes   e.g. %s" % (key, cnt, "; ".join(ex)))
        if len(lines) >= limit:
            lines.append("  ...")
            break
    return lines


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--core", required=True)
    ap.add_argument("--game", required=True)
    ap.add_argument("--out", required=True)
    ap.add_argument("--pres", action="store_true", help="load the presentation module too")
    ap.add_argument("--players", default="0,1")
    ap.add_argument("--ticks", default="1")
    ap.add_argument("--limit", type=int, default=80)
    ap.add_argument("scenario")
    a = ap.parse_args()
    schema = json.load(open(SCHEMA))
    text = open(a.scenario).read()
    stem = os.path.splitext(os.path.basename(a.scenario))[0]
    players = [int(p) for p in a.players.split(",")]
    ticks = [int(t) for t in a.ticks.split(",") if t]
    dirs = []
    for p in players:
        d = os.path.join(a.out, "%s-lp%d" % (stem, p))
        os.makedirs(d, exist_ok=True)
        sc = os.path.join(d, "scenario.txt")
        with open(sc, "w", newline="\n") as f:
            f.write(text.rstrip("\n") + "\nlocal_player %d\n" % p)
        env = dict(os.environ)
        env["CORE_STATEDUMP_DIR"] = d
        env["CORE_STATEDUMP_TICKS"] = a.ticks
        env["CORE_SYNC"] = os.path.join(d, "sync.txt")
        if a.pres:
            env.pop("CORE_NOPRES", None)
        else:
            env["CORE_NOPRES"] = "1"
        r = subprocess.run([os.path.abspath(a.core), "play", "--game", a.game, sc, "--out", d], env=env, capture_output=True, text=True)
        last = [l for l in r.stderr.splitlines() if l.startswith("testmode")]
        print("%s local_player %d: exit %d, %s" % (stem, p, r.returncode, last[-1] if last else r.stderr.strip()[-300:]))
        dirs.append(d)
    ok = True
    base = dirs[0]
    for d, p in zip(dirs[1:], players[1:]):
        for t in ticks:
            if not os.path.exists(os.path.join(d, "state-%d.bin" % t)) or not os.path.exists(os.path.join(base, "state-%d.bin" % t)):
                continue
            print("tick %d, local_player %d against %d:" % (t, players[0], p))
            for l in diff(schema, base, d, t, a.limit):
                print(l)
            sec = [dict(l.split() for l in open(os.path.join(x, "sections-%d.txt" % t)) if l.strip()) for x in (base, d)]
            names = [n for n in sec[0] if sec[0].get(n) != sec[1].get(n)] + [n for n in sec[1] if n not in sec[0]]
            print("  hashed sections that differ under the mask: %s" % (" ".join(names[:40]) if names else "none"))
        sa = open(os.path.join(base, "sync.txt")).read().splitlines()
        sb = open(os.path.join(d, "sync.txt")).read().splitlines()
        bad = [i for i in range(min(len(sa), len(sb))) if sa[i] != sb[i]]
        if bad or len(sa) != len(sb):
            ok = False
            first = sa[bad[0]].split()[0] if bad else "(length %d and %d)" % (len(sa), len(sb))
            print("sync hashes of local_player %d and %d: %d of %d ticks differ, first at tick %s" % (players[0], p, len(bad), len(sa), first))
        else:
            print("sync hashes of local_player %d and %d: equal at all %d ticks" % (players[0], p, len(sa)))
    sys.exit(0 if ok else 1)


if __name__ == "__main__":
    main()
