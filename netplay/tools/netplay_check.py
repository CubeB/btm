#!/usr/bin/env python3
"""The localhost check of docs/multiplayer-plan.md, section 9.4: processes of btm-netplay on 127.0.0.1.

Every socket is on the loopback address; nothing here reaches another machine.

  * sync: two and three peers play a scenario over UDP, each giving the orders of its own slot. Every peer must reach the last
    tick, the peers' records (every delivered command and every sync hash) must be equal, and the host's record must replay
    offline, as another player, with every hash equal;
  * lossy: the same through a proxy that loses a fifth of the datagrams, doubles some and delays each by up to 60 ms;
  * kill: one of three peers is killed mid-match; the host drops it, and the two that stay end in sync with its leave in
    their records;
  * garbage: a stranger sends noise and copies of real packets to the host's port; the match is the same and the host
    refuses them;
  * desync: one byte of a guest's state is changed; both peers stop, name the same tick and write a dump;
  * refused: a guest with another secret gets no answer, and a guest given another scenario is refused with the reason.

    netplay_check.py --netplay btm-netplay.exe --game TA_DIR --out DIR [--only NAME[,NAME]]

Exit status 0 when every case passes.
"""
import argparse
import heapq
import os
import random
import socket
import subprocess
import sys
import threading
import time

HERE = os.path.dirname(os.path.abspath(__file__))
SCEN = os.path.join(HERE, "..", "scenarios")
SECRET = "00112233445566778899"
LOOP = "127.0.0.1"


def free_port():
    s = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
    s.bind((LOOP, 0))
    p = s.getsockname()[1]
    s.close()
    return p


class Proxy(threading.Thread):
    """Stands between one guest and the host on loopback: loses, doubles and delays datagrams, by a seeded generator."""

    def __init__(self, host_port, seed, loss=0.2, dup=0.05, delay=0.06):
        super().__init__(daemon=True)
        self.sock = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
        self.sock.bind((LOOP, 0))
        self.sock.settimeout(0.002)
        self.port = self.sock.getsockname()[1]
        self.host = (LOOP, host_port)
        self.guest = None
        self.rng = random.Random(seed)
        self.loss, self.dup, self.delay = loss, dup, delay
        self.heap = []
        self.n = 0
        self.lost = 0
        self.stop = False

    def run(self):
        while not self.stop:
            try:
                data, src = self.sock.recvfrom(4096)
                if src == self.host:
                    dst = self.guest
                else:
                    self.guest = src
                    dst = self.host
                if dst is not None:
                    if self.rng.random() < self.loss:
                        self.lost += 1
                    else:
                        for _ in range(2 if self.rng.random() < self.dup else 1):
                            self.n += 1
                            heapq.heappush(self.heap, (time.time() + self.rng.random() * self.delay, self.n, dst, data))
            except (socket.timeout, ConnectionResetError):
                pass
            now = time.time()
            while self.heap and self.heap[0][0] <= now:
                _, _, dst, data = heapq.heappop(self.heap)
                try:
                    self.sock.sendto(data, dst)
                except OSError:
                    pass


class Stranger(threading.Thread):
    """Sends noise to a port, and copies of whatever it is shown."""

    def __init__(self, port):
        super().__init__(daemon=True)
        self.port = port
        self.sock = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
        self.rng = random.Random(99)
        self.sent = 0
        self.stop = False

    def run(self):
        magic = b"bT\x01"
        while not self.stop:
            n = self.rng.randrange(0, 200)
            junk = bytes(self.rng.randrange(256) for _ in range(n))
            # half of it with the start of a real packet, and now and then one longer than any packet
            if self.rng.random() < 0.5:
                junk = magic + bytes([self.rng.randrange(1, 15)]) + junk
            if self.rng.random() < 0.02:
                junk = junk + bytes(1500)
            try:
                self.sock.sendto(junk, (LOOP, self.port))
                self.sent += 1
            except OSError:
                pass
            time.sleep(0.001)


def peer(a, d, name, slot, extra, tick_ms=5):
    out = os.path.join(d, "slot%d" % slot)
    os.makedirs(out, exist_ok=True)
    cmd = [a.netplay, "--game", a.game, "--out", out, "--slot", str(slot), "--tick-ms", str(tick_ms)] + extra + [os.path.join(SCEN, name + ".txt")]
    if "--secret" not in extra:
        cmd[1:1] = ["--secret", SECRET]
    log = open(os.path.join(out, "log.txt"), "w")
    return subprocess.Popen(cmd, stdout=log, stderr=subprocess.STDOUT), out


def last_line(out):
    try:
        lines = [l.strip() for l in open(os.path.join(out, "log.txt")) if l.startswith(("lockstep", "netplay", "scenario", "testmode: game"))]
        return lines[-1] if lines else "(no line)"
    except OSError:
        return "(no log)"


def record(out):
    try:
        path = open(os.path.join(out, "record.txt")).read().strip()
        return path, [l for l in open(path) if l[:2] in ("c ", "h ")]
    except OSError:
        return None, []


def ticks_of(name):
    return int([l.split()[1] for l in open(os.path.join(SCEN, name + ".txt")) if l.startswith("ticks ")][0])


def match(a, d, name, humans, proxied=False, kill=None, stranger=False, poke=None, tick_ms=5, drop_ms=None):
    """Runs a host in slot 0 and a guest in each other slot of `humans`. Returns the outs and exit codes by slot, and extras."""
    port = free_port()
    extra = ["--host", "--players", str(len(humans)), "--port", str(port)]
    if drop_ms:
        extra += ["--drop-ms", str(drop_ms)]
    procs = {0: peer(a, d, name, 0, extra, tick_ms)}
    time.sleep(0.5)
    proxies = []
    for i, slot in enumerate(humans[1:]):
        to = port
        if proxied:
            p = Proxy(port, 1000 + slot)
            p.start()
            proxies.append(p)
            to = p.port
        extra = ["--join", "%s:%d" % (LOOP, to)]
        if poke and i == 0:
            extra += ["--poke", str(poke)]
        procs[slot] = peer(a, d, name, slot, extra, tick_ms)
    s = None
    if stranger:
        s = Stranger(port)
        s.start()
    if kill:
        slot, after = kill
        # once the match runs: the host says so in its log
        t0 = time.time()
        while time.time() - t0 < 60 and "the match starts" not in open(os.path.join(procs[0][1], "log.txt")).read():
            time.sleep(0.1)
        time.sleep(after)
        procs[slot][0].kill()
    codes = {}
    for slot, (p, _) in procs.items():
        try:
            codes[slot] = p.wait(timeout=600)
        except subprocess.TimeoutExpired:
            p.kill()
            codes[slot] = "timeout"
    for p in proxies:
        p.stop = True
    if s:
        s.stop = True
    return {slot: out for slot, (_, out) in procs.items()}, codes, proxies, s


def replay(a, d, rec_path, slot):
    out = os.path.join(d, "replay-as-%d" % slot)
    os.makedirs(out, exist_ok=True)
    log = open(os.path.join(out, "log.txt"), "w")
    code = subprocess.call([a.netplay, "--game", a.game, "--out", out, "--replay", rec_path, "--slot", str(slot)], stdout=log, stderr=subprocess.STDOUT)
    return code, last_line(out)


def check_sync(a, d, name, humans, res, **kw):
    outs, codes, proxies, s = match(a, d, name, humans, **kw)
    ticks = ticks_of(name)
    want = "lockstep: reached tick %d;" % ticks
    for slot in humans:
        res.append(("slot %d ends" % slot, codes[slot] == 0 and last_line(outs[slot]).startswith(want), "exit %s, %s" % (codes[slot], last_line(outs[slot]))))
    path0, rec0 = record(outs[0])
    hashes = sum(1 for l in rec0 if l[0] == "h")
    commands = sum(1 for l in rec0 if l[0] == "c")
    for slot in humans[1:]:
        _, rec = record(outs[slot])
        res.append(("slot %d has the host's record" % slot, rec == rec0 and hashes > 0, "%d commands, %d hashes" % (commands, hashes)))
    if path0:
        code, line = replay(a, d, path0, humans[-1])
        res.append(("the host's record replays as slot %d" % humans[-1], code == 0 and ("%d sync hashes equal" % hashes) in line, line))
    return outs, proxies, s


def run_case(a, case):
    d = os.path.join(a.out, case)
    os.makedirs(d, exist_ok=True)
    res = []
    if case == "sync2":
        for name in ("combat", "build", "radar"):
            check_sync(a, os.path.join(d, name), name, [0, 1], res)
    elif case == "sync3":
        check_sync(a, d, "defeat3", [0, 1, 2], res)
    elif case == "lossy":
        _, proxies, _ = check_sync(a, d, "combat", [0, 1], res, proxied=True, tick_ms=10)
        lost = sum(p.lost for p in proxies)
        res.append(("the proxy lost datagrams", lost > 100, "%d lost" % lost))
    elif case == "garbage":
        outs, _, s = check_sync(a, d, "combat", [0, 1], res, stranger=True)
        line = last_line(outs[0])
        refused = int(line.split(";")[-1].split()[0]) if "refused" in line else 0
        res.append(("the host refused the stranger's datagrams", s.sent > 1000 and refused >= s.sent * 0.9, "%d sent, %d refused" % (s.sent, refused)))
    elif case == "kill":
        outs, codes, _, _ = match(a, d, "defeat3", [0, 1, 2], kill=(2, 2.0), drop_ms=1500)
        ticks = ticks_of("defeat3")
        for slot in (0, 1):
            res.append(("slot %d ends" % slot, codes[slot] == 0 and ("reached tick %d" % ticks) in last_line(outs[slot]), "exit %s, %s" % (codes[slot], last_line(outs[slot]))))
        _, r0 = record(outs[0])
        _, r1 = record(outs[1])
        res.append(("the two that stayed have one record", r0 == r1 and len(r0) > 0, "%d lines" % len(r0)))
        # a leave is the wire byte 03
        leaves = [l.split() for l in r0 if l.startswith("c ") and l.split()[2] == "2" and l.split()[3] == "03"]
        res.append(("the killed peer leaves at one tick", len(leaves) == 1, "tick %s" % (leaves[0][1] if leaves else "none")))
        log = open(os.path.join(outs[0], "log.txt")).read()
        res.append(("the host says it dropped slot 2", "slot 2 is dropped" in log, ""))
    elif case == "desync":
        outs, codes, _, _ = match(a, d, "combat", [0, 1], poke=500)
        lines = {slot: last_line(outs[slot]) for slot in (0, 1)}
        named = [l.split("desync at tick ")[1].split(";")[0] if "desync at tick " in l else None for l in lines.values()]
        res.append(("both peers stop on the desync", codes == {0: 3, 1: 3}, "%s / %s" % (lines[0], lines[1])))
        res.append(("both name the tick after the change", named[0] == named[1] == "510", "%s and %s" % (named[0], named[1])))
        for slot in (0, 1):
            dump = os.path.join(outs[slot], "desync-510-slot%d" % slot)
            ok = all(os.path.exists(os.path.join(dump, f)) for f in ("sections.txt", "state.bin", "tick.txt"))
            res.append(("slot %d wrote its dump" % slot, ok, dump if ok else "missing"))
        if all(os.path.exists(os.path.join(outs[s], "desync-510-slot%d" % s, "sections.txt")) for s in (0, 1)):
            sec = [dict(l.split() for l in open(os.path.join(outs[s], "desync-510-slot%d" % s, "sections.txt"))) for s in (0, 1)]
            ticks = [open(os.path.join(outs[s], "desync-510-slot%d" % s, "tick.txt")).read().split()[3] for s in (0, 1)]
            differ = [n for n in sec[0] if sec[0][n] != sec[1].get(n)]
            res.append(("the dumps show where", "players" in differ or ticks[0] != ticks[1], "sections that differ: %s (dumped after ticks %s and %s)" % (" ".join(differ) or "none", ticks[0], ticks[1])))
    elif case == "refused":
        port = free_port()
        host, hout = peer(a, d, "combat", 0, ["--host", "--players", "2", "--port", str(port)])
        time.sleep(0.5)
        # another scenario: the host has the secret's proof and refuses with the reason
        g1, o1 = peer(a, os.path.join(d, "other-scenario"), "walk", 1, ["--join", "%s:%d" % (LOOP, port)])
        c1 = g1.wait(timeout=120)
        res.append(("a guest given another match is refused", c1 == 4 and "the host was given another match" in last_line(o1), "exit %s, %s" % (c1, last_line(o1))))
        # another secret: no answer at all, so the guest gives up after its 20 seconds
        g2, o2 = peer(a, os.path.join(d, "other-secret"), "combat", 1, ["--secret", "ffeeddccbbaa99887766", "--join", "%s:%d" % (LOOP, port)])
        c2 = g2.wait(timeout=120)
        res.append(("a guest with another secret gets no answer", c2 == 4 and "no answer from the host's address" in last_line(o2), "exit %s, %s" % (c2, last_line(o2))))
        res.append(("the host still waits", host.poll() is None, ""))
        host.kill()
    return case, res


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--netplay", required=True)
    ap.add_argument("--game", required=True)
    ap.add_argument("--out", required=True)
    ap.add_argument("--only", default="")
    a = ap.parse_args()
    a.netplay = os.path.abspath(a.netplay)
    cases = ["sync2", "sync3", "lossy", "garbage", "kill", "desync", "refused"]
    if a.only:
        cases = [c for c in cases if c in a.only.split(",")]
    bad = n = 0
    for c in cases:
        name, res = run_case(a, c)
        for what, ok, detail in res:
            print("%s %-8s %-44s %s" % ("pass" if ok else "FAIL", name, what, detail), flush=True)
            bad += not ok
            n += 1
    print("%d checks, %d failed" % (n, bad))
    sys.exit(1 if bad else 0)


if __name__ == "__main__":
    main()
