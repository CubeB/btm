#!/usr/bin/env python3
"""The lockstep check of docs/multiplayer-plan.md, section 9.3, with no network.

For each scenario of netplay/scenarios:
  * record: the match is played once as player 0 under the local hook, every player's scripted orders given as commands and
    delivered two ticks later, and the record is written;
  * replay: the record is played as each human player, and every sync hash must be the record's (two peers fed the same commands
    stay in sync, and a recorded match replays);
  * equal: with a delay of 0 the sync hash of every tick must be that of the same scenario with its orders applied as scripted
    lines, so that a command delivered through the hook does what the order did;
  * poke: one byte of the state is changed after a tick of a replay, and the replay must name the next hash tick as the desync.

    lockstep_check.py --core core.exe --game TA_DIR --out DIR [--jobs N] [--only NAME[,NAME]]

Exit status 0 when every case passes.
"""
import argparse
import concurrent.futures
import os
import subprocess
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
SCEN = os.path.join(HERE, "..", "scenarios")

# the scenario and its human players
CASES = [("walk", 2), ("combat", 2), ("targ", 2), ("sight", 2), ("radar", 2), ("jam", 2), ("cloak", 2), ("build", 2), ("sea", 2), ("ai", 2),
         ("allies", 2), ("defeat3", 3), ("ai4", 2), ("aiduel", 2)]
POKE = ("combat", 1000, 1020)


def play(a, d, name, player, env_extra):
    text = open(os.path.join(SCEN, name + ".txt")).read().rstrip("\n") + "\nlocal_player %d\n" % player
    sc = os.path.join(d, "%s-lp%d.txt" % (name, player))
    with open(sc, "w", newline="\n") as f:
        f.write(text)
    env = dict(os.environ)
    env["CORE_NOPRES"] = "1"
    for k in ("CORE_VIEWER", "CORE_LOCKSTEP", "CORE_LOCKSTEP_DELAY", "CORE_LOCKSTEP_POKE", "CORE_SYNC"):
        env.pop(k, None)
    env.update(env_extra)
    out = os.path.join(d, "out-%s" % "-".join("%s" % v.replace(":", "_").replace("\\", "_").replace("/", "_")[-24:] for v in [str(player)] + list(env_extra.values())))
    r = subprocess.run([a.core, "play", "--game", a.game, sc, "--out", out], env=env, capture_output=True, text=True)
    lines = [l for l in r.stderr.splitlines() if l.startswith(("lockstep", "testmode", "scenario"))]
    return lines[-1] if lines else r.stderr.strip()[-200:]


def run(case, a):
    name, humans = case
    d = os.path.join(a.out, name)
    os.makedirs(d, exist_ok=True)
    ticks = int([l.split()[1] for l in open(os.path.join(SCEN, name + ".txt")) if l.startswith("ticks ")][0])
    res = []
    rec = os.path.join(d, "match.btmrec")
    m = play(a, d, name, 0, {"CORE_LOCKSTEP": "record:" + rec})
    res.append(("record", m == "lockstep: reached tick %d" % ticks, m))
    hashes = sum(1 for l in open(rec) if l.startswith("h ")) if os.path.exists(rec) else 0
    commands = sum(1 for l in open(rec) if l.startswith("c ")) if os.path.exists(rec) else 0
    want = "lockstep: reached tick %d; %d sync hashes equal to the record's" % (ticks, hashes)
    for p in range(humans):
        m = play(a, d, name, p, {"CORE_LOCKSTEP": "replay:" + rec})
        res.append(("replay as %d" % p, m == want and hashes > 0, m))
    s1, s2 = os.path.join(d, "scripted.sync"), os.path.join(d, "delay0.sync")
    play(a, d, name, 0, {"CORE_VIEWER": "follow", "CORE_SYNC": s1})
    play(a, d, name, 0, {"CORE_LOCKSTEP": "record:" + os.path.join(d, "delay0.btmrec"), "CORE_LOCKSTEP_DELAY": "0", "CORE_SYNC": s2})
    same = os.path.exists(s1) and os.path.exists(s2) and open(s1).read() == open(s2).read() and len(open(s1).read().splitlines()) == ticks
    res.append(("equal to scripted orders at delay 0", same, "%d ticks" % ticks if same else "the sync hashes differ or a run failed"))
    if name == POKE[0]:
        m = play(a, d, name, 1, {"CORE_LOCKSTEP": "replay:" + rec, "CORE_LOCKSTEP_POKE": str(POKE[1])})
        res.append(("poke after tick %d" % POKE[1], ("desync at tick %d:" % POKE[2]) in m, m))
    return name, commands, res


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--core", required=True)
    ap.add_argument("--game", required=True)
    ap.add_argument("--out", required=True)
    ap.add_argument("--jobs", type=int, default=4)
    ap.add_argument("--only", default="")
    a = ap.parse_args()
    a.core = os.path.abspath(a.core)
    todo = [c for c in CASES if not a.only or c[0] in a.only.split(",")]
    bad = n = 0
    with concurrent.futures.ThreadPoolExecutor(a.jobs) as ex:
        for name, commands, res in ex.map(lambda c: run(c, a), todo):
            for what, ok, detail in res:
                print("%s %-8s %-36s %s" % ("pass" if ok else "FAIL", name, what, detail), flush=True)
                bad += not ok
                n += 1
            print("     %-8s %d commands in the record" % (name, commands), flush=True)
    print("%d checks, %d failed" % (n, bad))
    sys.exit(1 if bad else 0)


if __name__ == "__main__":
    main()
