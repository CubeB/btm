#!/usr/bin/env python3
"""The viewer-invariance check of docs/multiplayer-implementation.md, section 9.6.

Plays every scenario of netplay/scenarios, and variants of them, once for each player as the local one, with the viewer handling of
a multiplayer match on (`CORE_VIEWER=follow`), and requires the sync hash to be equal at every tick whoever is local. A case fails
when a hash differs, a run fails, or a run ends at another tick than the others.

    viewer_check.py --core core.exe --game TA_DIR --out DIR [--jobs N] [--only NAME[,NAME]] [--quick]

Exit status 0 when every case passes.
"""
import argparse
import concurrent.futures
import os
import subprocess
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
SCEN = os.path.join(HERE, "..", "scenarios")

# every setting of mapping, line of sight and the sight type
VIS = [("m%d-l%d-t%d" % (m, l, t), ["mapping %d" % m, "line_of_sight %d" % l, "los_type %d" % t]) for m in (0, 1) for l in (0, 1) for t in (0, 2)]


def cases(quick):
    out = []

    def add(name, players="0,1", tag="", extra=(), pres=False):
        out.append({"scenario": name, "players": players, "tag": tag, "extra": list(extra), "pres": pres})

    for n in ("walk", "combat", "targ", "sight", "radar", "jam", "cloak", "build", "sea"):
        add(n)
    add("ai")
    add("allies", "0,1")
    add("defeat3", "0,1,2")
    if quick:
        return out
    add("ai4", "0,1")
    add("aiduel", "0,1")
    for n in ("combat", "targ", "radar", "jam", "cloak", "sea"):
        for tag, lines in VIS:
            add(n, tag=tag, extra=lines)
    for cd in (0, 1, 2):
        add("defeat3", "0,1,2", tag="cd%d" % cd, extra=["commander_death %d" % cd])
        add("combat", tag="cd%d" % cd, extra=["commander_death %d" % cd])
    # the multiplayer game type of the modules (the match configuration uses 2: section 7)
    for n in ("combat", "targ", "defeat3", "ai"):
        add(n, "0,1,2" if n == "defeat3" else "0,1", tag="gt3", extra=["game_type 3"])
    # other seeds
    for seed in (1, 2, 3):
        for n in ("combat", "radar", "ai"):
            add(n, tag="seed%d" % seed, extra=["game_seed %d" % (100 + seed), "crt_seed %d" % (200 + seed)])
    # with the presentation module loaded
    for n in ("walk", "combat", "targ", "build", "defeat3"):
        add(n, "0,1,2" if n == "defeat3" else "0,1", tag="pres", pres=True)
    return out


def run(case, a):
    name = case["scenario"] + ("-" + case["tag"] if case["tag"] else "")
    d = os.path.join(a.out, name)
    os.makedirs(d, exist_ok=True)
    text = open(os.path.join(SCEN, case["scenario"] + ".txt")).read().rstrip("\n") + "\n" + "".join(l + "\n" for l in case["extra"])
    sc = os.path.join(d, name + ".txt")
    with open(sc, "w", newline="\n") as f:
        f.write(text)
    env = dict(os.environ)
    env["CORE_VIEWER"] = "follow"
    cmd = [sys.executable, os.path.join(HERE, "viewer_study.py"), "--core", a.core, "--game", a.game, "--out", d, "--players", case["players"], "--ticks", "", sc]
    if case["pres"]:
        cmd.insert(-1, "--pres")
    r = subprocess.run(cmd, env=env, capture_output=True, text=True)
    with open(os.path.join(d, "study.log"), "w") as f:
        f.write(r.stdout + r.stderr)
    lines = r.stdout.splitlines()
    ends = [l.split(": ", 1)[1] for l in lines if " local_player " in l and ": exit " in l]
    sync = [l for l in lines if l.startswith("sync hashes")]
    ok = r.returncode == 0 and len(ends) == len(case["players"].split(",")) and len(set(ends)) == 1 and ends[0].startswith("exit 0") and all("equal at all" in l for l in sync) and len(sync) == len(ends) - 1
    detail = ends[0] if ok else "; ".join(sorted(set(ends)) + [l for l in sync if "equal at all" not in l]) or r.stderr.strip()[-200:]
    return name, ok, detail


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--core", required=True)
    ap.add_argument("--game", required=True)
    ap.add_argument("--out", required=True)
    ap.add_argument("--jobs", type=int, default=4)
    ap.add_argument("--only", default="")
    ap.add_argument("--quick", action="store_true", help="the base scenarios only, without their variants")
    a = ap.parse_args()
    a.core = os.path.abspath(a.core)
    todo = cases(a.quick)
    if a.only:
        want = set(a.only.split(","))
        todo = [c for c in todo if c["scenario"] in want]
    bad = 0
    with concurrent.futures.ThreadPoolExecutor(a.jobs) as ex:
        for name, ok, detail in ex.map(lambda c: run(c, a), todo):
            print("%s %-22s %s" % ("pass" if ok else "FAIL", name, detail), flush=True)
            bad += not ok
    print("%d cases, %d failed" % (len(todo), bad))
    sys.exit(1 if bad else 0)


if __name__ == "__main__":
    main()
