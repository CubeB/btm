#!/usr/bin/env python3
"""The lockstep check of docs/multiplayer-implementation.md, section 9.3, with no network.

For each scenario of netplay/scenarios:
  * record: the match is played once as player 0 under the local hook, every player's scripted orders given as commands and
    delivered two ticks later, and the record is written;
  * replay: the record is played as each human player, and every sync hash must be the record's (two peers fed the same commands
    stay in sync, and a recorded match replays);
  * equal: with a delay of 0 the sync hash of every tick must be that of the same scenario with its orders applied as scripted
    lines, so that a command delivered through the hook does what the order did;
  * poke: one byte of the state is changed after a tick of a replay, and the replay must name the next hash tick as the desync;
  * over: in `duel` a commander dies and its player's units with it. With the match set to stop when it is decided, the recording
    and its replay as each player must stop after the same tick, name the same player as still in, and agree on the last hash.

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
    for k in ("CORE_VIEWER", "CORE_LOCKSTEP", "CORE_LOCKSTEP_DELAY", "CORE_LOCKSTEP_POKE", "CORE_LOCKSTEP_END", "CORE_SYNC"):
        env.pop(k, None)
    env.update(env_extra)
    out = os.path.join(d, "out-%s" % "-".join("%s" % v.replace(":", "_").replace("\\", "_").replace("/", "_")[-24:] for v in [str(player)] + list(env_extra.values())))
    r = subprocess.run([a.core, "play", "--game", a.game, sc, "--out", out], env=env, capture_output=True, text=True)
    with open(os.path.join(d, "stderr-%s.txt" % os.path.basename(out)), "w") as f:
        f.write(r.stderr)
    play.last_stderr = r.stderr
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


def run_over(a):
    name = "duel"
    d = os.path.join(a.out, name + "-over")
    os.makedirs(d, exist_ok=True)
    rec = os.path.join(d, "match.btmrec")
    res = []
    m = play(a, d, name, 0, {"CORE_LOCKSTEP": "record:" + rec, "CORE_LOCKSTEP_END": "1"})
    res.append(("record stops when the match is decided", m.startswith("lockstep: the match is over after tick ") and m.endswith("still in: slot 0"), m))
    hashes = sum(1 for l in open(rec) if l.startswith("h ")) if os.path.exists(rec) else 0
    for p in (0, 1):
        r = play(a, d, name, p, {"CORE_LOCKSTEP": "replay:" + rec, "CORE_LOCKSTEP_END": "1"})
        res.append(("replay as %d stops at the same tick" % p, r == m + "; %d sync hashes equal to the record's" % hashes and hashes > 0, r))
    return name, 0, res


def run_kinds(a):
    """Every kind a player can send, given by both players of `combat` in a hand-made record, replayed as each player."""
    import struct
    name = "combat"
    d = os.path.join(a.out, "kinds")
    os.makedirs(d, exist_ok=True)
    text = open(os.path.join(SCEN, name + ".txt")).read()
    shared = "".join(l.rstrip() + "\n" for l in text.splitlines() if l.split()[:1] != ["local_player"])
    ref = lambda slot: 3315584 + 280 * slot
    w = lambda *v: b"".join(struct.pack("<I", x & 0xffffffff) for x in v)
    f = lambda x: struct.unpack("<I", struct.pack("<f", x))[0]

    def group(kind, first, mode, ty, pos, bits):
        b = w(kind, ref(first), mode, ty, 0, 0, 1 if pos else 0) + (w(*pos) if pos else w(0, 0, 0)) + w(0, 0)
        return b + bytes(bits) + bytes(64 - len(bits))

    # player 0 has units from slot 1 (its commander, then its tanks), player 1 from slot 251
    def kinds(me, other, first):
        tank = first + 1
        return [
            ("group order", group(297, first, 2, 0, (3000 << 16, 0, 3000 << 16), [0b110])),
            ("group build", group(298, first, 14, 0, (2000 << 16, 0, 1200 << 16), [0b1])),
            ("cancel", w(296, ref(tank), 45)),
            ("queue build", w(289, ref(first), 1) + b"ARMPW" + bytes(27)),
            ("set squad", w(226, ref(tank), 3)),
            ("forget attacker", w(398, ref(tank))),
            ("share map", w(136, me, other)),
            ("transfer", w(196, 0, me, other, 1, f(50.0), 1)),
            ("set watching", w(206, 0, me, 1)),
            ("compact ranks", w(205, 0)),
            ("give unit", w(192, ref(first + 2), other) + bytes(36)),
            # the two no player may send, and one of another player's unit: every peer must skip them alike
            ("set store (refused)", w(197, 0, me, 1, 0, f(99999.0))),
            ("leave game (refused)", w(202, 0)),
            ("cancel of the other's unit (refused)", w(296, ref(first + (250 if me == 0 else -250) + 1), 45)),
        ]

    lines, tick = [], 100
    for me, other, first in ((0, 1, 1), (1, 0, 251)):
        for _, payload in kinds(me, other, first):
            lines.append("c %d %d %s" % (tick, me, (bytes([0, len(payload)]) + payload).hex()))
            tick += 20
    lines.append("c %d 0 020a" % tick)        # a speed
    lines.append("c %d 1 03" % (tick + 200))  # player 1 leaves
    end = tick + 600

    def rec(path, cmds):
        with open(path, "w", newline="\n") as fh:
            fh.write("btmrec 1\nslot 0\ndelay 0\nhash_every 30\nscenario %s\n" % shared.encode().hex())
            fh.write("".join(l + "\n" for l in cmds) + "end %d\n" % end)

    full, empty = os.path.join(d, "kinds.btmrec"), os.path.join(d, "none.btmrec")
    rec(full, lines)
    rec(empty, [])
    sync = {}
    for tag, path, p in (("as0", full, 0), ("as1", full, 1), ("none", empty, 0)):
        s = os.path.join(d, tag + ".sync")
        m = play(a, d, name, p, {"CORE_LOCKSTEP": "replay:" + path, "CORE_SYNC": s})
        sync[tag] = (open(s).read().splitlines() if os.path.exists(s) else [], m, [l for l in play.last_stderr.splitlines() if "is refused" in l])
    res = []
    n = len(sync["as0"][0])
    res.append(("every kind replays to the record's end", n == end and "ended before tick %d" % (end + 1) in sync["as0"][1], sync["as0"][1]))
    res.append(("equal as either player, at every tick", n > 0 and sync["as0"][0] == sync["as1"][0], "%d ticks, %d commands" % (n, len(lines))))
    refused = sync["as0"][2]
    res.append(("the three no player may send are refused, twice", len(refused) == 6 and refused == sync["as1"][2], "; ".join(l.split("refused: ")[1] for l in refused)))
    changed = sum(1 for x, y in zip(sync["as0"][0], sync["none"][0]) if x != y)
    res.append(("and the commands change the match", changed > 0, "%d ticks differ from the match with no command" % changed))
    return "kinds", 0, res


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
    for key, fn in (("kinds", run_kinds), ("duel", run_over)):
        if a.only and key not in a.only.split(","):
            continue
        name, _, res = fn(a)
        for what, ok, detail in res:
            print("%s %-8s %-36s %s" % ("pass" if ok else "FAIL", name, what, detail), flush=True)
            bad += not ok
            n += 1
    if False:
        name, _, res = run_over(a)
        for what, ok, detail in res:
            print("%s %-8s %-36s %s" % ("pass" if ok else "FAIL", name, what, detail), flush=True)
            bad += not ok
            n += 1
    print("%d checks, %d failed" % (n, bad))
    sys.exit(1 if bad else 0)


if __name__ == "__main__":
    main()
