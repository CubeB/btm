#!/usr/bin/env python3
"""The localhost check of docs/multiplayer-implementation.md, section 9.4: processes of btm-netplay on 127.0.0.1.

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
  * refused: a guest with another secret gets no answer, and a guest given another scenario is refused with the reason;
  * over: with `--to-end`, two peers of `duel` stop after the same tick when the match is decided, with one record;
  * code: the guest is given only the host's invite code: it gets its slot and the match's text from the host;
  * lan: the host makes its code of this machine's address on its network (`--lan`) and the guest joins by it. Both are on this
    machine, so nothing leaves it;
  * stun: the host learns its address from two fake STUN servers on loopback and makes its code of it; when the two report
    different ports it says the router maps per destination; when none answers it says so and stops.

  * punch: the host hears no hello (as behind a router that lets nothing in) until it is given the guest's reply code. The
    guest, with no answer, asks a fake STUN server for its address, shows a reply code, and the test types it into the host:
    the host punches towards it, the guest sees the punch, and the match is played.

  * luamod: two peers play combat with a mod set of one synced Lua mod (`specs/lua.md`) whose CanTarget handler refuses
    some candidates and whose UnitCreated handler writes its store; as sync, and the record replays with the mod store. Needs
    btm-netplay built with the feature mods.

  * mod: the match's text names a computer-player mod by its digest. A host with no such file does not start; a guest with none
    is told so and leaves, and the host, told at once, takes another guest in its slot; a guest with the file plays.

  * lobby: a host with `--lobby` and a match made of its flags (`--map`), its terminal written to by the test: guests join and
    wait; `players` shows them with their names; `kick` removes one, which is told and leaves with code 4, and another takes its
    slot; `map` to a map the game data does not have is refused; `start` fixes the match with the people present and their names,
    and every peer plays it to its last tick with one record;
  * kickstart: the host's terminal gives `kick` and `start` at once; the match is made for the guest who is left.

  * lobbymap: the host changes the map to another the game data has; the guest sees it, and both play the new map in sync. The
    guest joined in slot 2 of 3 and plays slot 1 of the match made again for the two present;
  * lobbyfile: with a scenario file the map cannot be changed, and a match started with fewer people than its slots of people
    keeps the others as players who do nothing.

In the other cases the guest is given the host's address and the secret apart, so that a proxy can stand between them.

    netplay_check.py --netplay btm-netplay.exe --game TA_DIR --out DIR [--only NAME[,NAME]]

Exit status 0 when every case passes.
"""
import argparse
import hashlib
import heapq
import json
import os
import random
import socket
import subprocess
import sys
import threading
import time

HERE = os.path.dirname(os.path.abspath(__file__))
SCEN = os.path.join(HERE, "..", "scenarios")
SECRET = "0011223344"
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


def peer(a, d, name, slot, extra, tick_ms=5, tag=None, stdin=None, env=None):
    """Starts a peer. `name` is the scenario it is given (None for a guest that takes the host's); `slot` None leaves it to the host."""
    out = os.path.join(d, tag or "slot%d" % slot)
    os.makedirs(out, exist_ok=True)
    cmd = [a.netplay, "--game", a.game, "--out", out, "--tick-ms", str(tick_ms)] + extra
    if slot is not None:
        cmd += ["--slot", str(slot)]
    if "--secret" not in extra and "--code" not in extra:
        cmd += ["--secret", SECRET]
    cmd = [c for c in cmd if c != "--code"]
    if name:
        cmd.append(name if os.path.isabs(name) else os.path.join(SCEN, name + ".txt"))
    log = open(os.path.join(out, "log.txt"), "w")
    e = dict(os.environ)
    for k in ("BTM_NET_TEST_BUILD_SALT", "BTM_NET_TEST_DATA_SALT", "BTM_NET_ALLOW_MISMATCH"):
        e.pop(k, None)
    e.update(env or {})
    return subprocess.Popen(cmd, stdout=log, stderr=subprocess.STDOUT, stdin=stdin, env=e), out


def wait_for(path, seconds=30):
    t0 = time.time()
    while time.time() - t0 < seconds:
        try:
            v = open(path).read().strip()
            if v:
                return v
        except OSError:
            pass
        time.sleep(0.05)
    return None


class FakeStun(threading.Thread):
    """A STUN server on loopback: answers a Binding request with the address it saw, its port changed by `shift`."""

    def __init__(self, shift=0, silent=False):
        super().__init__(daemon=True)
        self.sock = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
        self.sock.bind((LOOP, 0))
        self.sock.settimeout(0.05)
        self.port = self.sock.getsockname()[1]
        self.shift, self.silent, self.asked, self.stop = shift, silent, 0, False

    def run(self):
        cookie = 0x2112a442
        while not self.stop:
            try:
                d, src = self.sock.recvfrom(2048)
            except (socket.timeout, ConnectionResetError):
                continue
            # a Binding request: 20 bytes, type 1, no attribute, the cookie
            if len(d) != 20 or d[:4] != b"\x00\x01\x00\x00" or int.from_bytes(d[4:8], "big") != cookie:
                continue
            self.asked += 1
            if self.silent:
                continue
            port = (src[1] + self.shift) ^ (cookie >> 16)
            addr = int.from_bytes(socket.inet_aton(src[0]), "big") ^ cookie
            body = b"\x00\x20\x00\x08\x00\x01" + port.to_bytes(2, "big") + addr.to_bytes(4, "big")
            self.sock.sendto(b"\x01\x01\x00\x0c" + d[4:20] + body, src)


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


def wait_log(out, text, seconds=60):
    """Waits until the peer's log holds `text`; True when it does."""
    t0 = time.time()
    while time.time() - t0 < seconds:
        try:
            if text in open(os.path.join(out, "log.txt")).read():
                return True
        except OSError:
            pass
        time.sleep(0.1)
    return False


def log_of(out):
    try:
        return open(os.path.join(out, "log.txt")).read()
    except OSError:
        return ""


def scenario_of(out):
    """The match's text a peer played, as its record holds it."""
    try:
        path = open(os.path.join(out, "record.txt")).read().strip()
        for l in open(path):
            if l.startswith("scenario "):
                return bytes.fromhex(l.split()[1]).decode()
    except (OSError, ValueError):
        pass
    return ""


def typed(proc, line):
    proc.stdin.write((line + "\n").encode())
    proc.stdin.flush()


def lobby_case(a, d, res):
    """A host with `--lobby` and a match made of its flags: guests join and wait; `players` shows them; `kick` removes one, which is
    told and leaves, and its slot is taken by another; `map` to a map the game data does not have is refused; `start` fixes the
    match with the people present and their names, and every peer plays it to its last tick with one record."""
    port = free_port()
    ticks = 300
    host, hout = peer(a, d, None, None, ["--host", "--players", "3", "--port", str(port), "--advertise", LOOP, "--lobby", "--map", "Painted Desert", "--ticks", str(ticks), "--name", "Hostess"], tag="host", stdin=subprocess.PIPE)
    wait_for(os.path.join(hout, "port.txt"))
    join = ["--join", "%s:%d" % (LOOP, port)]
    bob, bout = peer(a, d, None, None, join + ["--name", "Bob"], tag="bob")
    ok = wait_log(hout, 'joined as "Bob"')
    carol, cout = peer(a, d, None, None, join + ["--name", "Carol"], tag="carol")
    ok = ok and wait_log(hout, 'joined as "Carol"')
    time.sleep(1.0)
    res.append(("guests join and wait: nobody starts", ok and host.poll() is None and "the match is fixed" not in log_of(hout), ""))
    typed(host, "players")
    wait_log(hout, "slot 2: Carol")
    hlog = log_of(hout)
    res.append(("players shows the roster with the names", "slot 0: Hostess (the host, this machine)" in hlog and "slot 1: Bob" in hlog and "slot 2: Carol" in hlog, ""))
    res.append(("a guest sees the roster too", wait_log(cout, "slot 1: Bob", 10) and "slot 2: Carol (this machine)" in log_of(cout), ""))
    typed(host, "kick 1")
    try:
        cb = bob.wait(timeout=30)
    except subprocess.TimeoutExpired:
        bob.kill()
        cb = "timeout"
    res.append(("kick: the guest is told at once and leaves", cb == 4 and "lockstep: ended before tick 1: the host removed this player from the match" in last_line(bout), "exit %s, %s" % (cb, last_line(bout))))
    res.append(("the host says so", wait_log(hout, 'slot 1 ("Bob") is removed from the match by the host', 10), ""))
    dave, dout = peer(a, d, None, None, join + ["--name", "Dave"], tag="dave")
    res.append(("the slot is free: another guest takes it", wait_log(hout, 'slot 1 joined as "Dave"'), ""))
    typed(host, "map Nowhere Land")
    res.append(("a map the game data does not have is refused", wait_log(hout, 'the game data has no map named "Nowhere Land"', 10), ""))
    typed(host, "start")
    codes = {}
    for k, (p, out) in (("host", (host, hout)), ("carol", (carol, cout)), ("dave", (dave, dout))):
        try:
            codes[k] = p.wait(timeout=600)
        except subprocess.TimeoutExpired:
            p.kill()
            codes[k] = "timeout"
    want = "lockstep: reached tick %d;" % ticks
    outs = {"host": hout, "carol": cout, "dave": dout}
    res.append(("start: every peer plays to the last tick", all(codes[k] == 0 and last_line(outs[k]).startswith(want) for k in outs), ", ".join("%s exit %s" % (k, codes[k]) for k in outs)))
    recs = {k: record(outs[k])[1] for k in outs}
    res.append(("with one record", recs["host"] == recs["carol"] == recs["dave"] and len(recs["host"]) > 0, "%d lines" % len(recs["host"])))
    texts = {k: scenario_of(outs[k]) for k in outs}
    t = texts["host"]
    names = "player0.name Hostess" in t and "player1.name Dave" in t and "player2.name Carol" in t and "Bob" not in t
    res.append(("the match holds the people present and their names", texts["carol"] == t == texts["dave"] and names and "map Painted Desert" in t and "player3." not in t, ""))


def map_case(a, d, res):
    """A host with `--lobby` and a match made of its flags changes the map; a guest that joined in the last slot of three plays in slot
    1 of a match made again for the two people present."""
    port = free_port()
    ticks = 300
    host, hout = peer(a, d, None, None, ["--host", "--players", "3", "--port", str(port), "--advertise", LOOP, "--lobby", "--map", "Painted Desert", "--ticks", str(ticks), "--name", "Alice"], tag="host", stdin=subprocess.PIPE)
    wait_for(os.path.join(hout, "port.txt"))
    bob, bout = peer(a, d, None, 2, ["--join", "%s:%d" % (LOOP, port), "--name", "Bob"], tag="bob")
    ok = wait_log(hout, 'slot 2 joined as "Bob"')
    typed(host, 'map "Red Hot Lava"')
    ok = ok and wait_log(hout, "the map is now Red Hot Lava", 10)
    res.append(("the host changes the map", ok, ""))
    res.append(("the guest sees the new map", wait_log(bout, "map Red Hot Lava", 10), ""))
    typed(host, "start")
    codes = {}
    for k, p in (("host", host), ("bob", bob)):
        try:
            codes[k] = p.wait(timeout=600)
        except subprocess.TimeoutExpired:
            p.kill()
            codes[k] = "timeout"
    want = "lockstep: reached tick %d;" % ticks
    res.append(("both reach the last tick", codes == {"host": 0, "bob": 0} and last_line(hout).startswith(want) and last_line(bout).startswith(want), "exit %s and %s" % (codes["host"], codes["bob"])))
    _, r0 = record(hout)
    _, r1 = record(bout)
    res.append(("in sync, with one record", r0 == r1 and len(r0) > 0, "%d lines" % len(r0)))
    t0, t1 = scenario_of(hout), scenario_of(bout)
    res.append(("both played the new map", t0 == t1 and "map Red Hot Lava" in t0, ""))
    res.append(("the match is made again for the two present: the guest plays slot 1", "player1.name Bob" in t0 and "player2." not in t0 and "joined as slot 1" in log_of(bout), ""))


def kick_start_case(a, d, res):
    """The host removes a guest and starts in one go, so that both are read before the guest's drop is handled: the match is made for
    the one who is left, who takes the slot of the one who is gone."""
    port = free_port()
    ticks = 300
    host, hout = peer(a, d, None, None, ["--host", "--players", "3", "--port", str(port), "--advertise", LOOP, "--lobby", "--map", "Painted Desert", "--ticks", str(ticks), "--name", "Alice"], tag="host", stdin=subprocess.PIPE)
    wait_for(os.path.join(hout, "port.txt"))
    outs, procs = {"host": hout}, {"host": host}
    for slot, name in ((1, "Bob"), (2, "Carol")):
        procs[name], outs[name] = peer(a, d, None, None, ["--join", "%s:%d" % (LOOP, port), "--name", name], tag=name.lower())
        wait_log(hout, 'slot %d joined as "%s"' % (slot, name))
    typed(host, "kick 1\nstart")
    codes = {}
    for k in ("Bob", "Carol", "host"):
        try:
            codes[k] = procs[k].wait(timeout=60)
        except subprocess.TimeoutExpired:
            procs[k].kill()
            codes[k] = "timeout"
    want = "lockstep: reached tick %d;" % ticks
    res.append(("the two who are left reach the last tick", codes == {"Bob": 4, "Carol": 0, "host": 0} and all(last_line(outs[k]).startswith(want) for k in ("host", "Carol")), str(codes)))
    t = scenario_of(hout)
    res.append(("the match is theirs alone", t == scenario_of(outs["Carol"]) and "player1.name Carol" in t and "Bob" not in t and "player2." not in t, ""))


def lobby_file_case(a, d, res):
    """A host with `--lobby` and a scenario file: its map cannot be changed, and a match started with fewer people than the scenario's
    slots of people keeps the others as players who do nothing."""
    port = free_port()
    host, hout = peer(a, d, "defeat3", 0, ["--host", "--players", "3", "--port", str(port), "--advertise", LOOP, "--lobby"], tag="host", stdin=subprocess.PIPE)
    wait_for(os.path.join(hout, "port.txt"))
    g, gout = peer(a, d, None, None, ["--join", "%s:%d" % (LOOP, port), "--name", "Gail"], tag="guest")
    wait_log(hout, 'joined as "Gail"')
    typed(host, "map Greenhaven")
    res.append(("a scenario file's map cannot be changed", wait_log(hout, "its map cannot be changed here", 10), ""))
    typed(host, "start")
    codes = (host.wait(timeout=600), g.wait(timeout=600))
    want = "lockstep: reached tick %d;" % ticks_of("defeat3")
    res.append(("started with one guest of two, both reach the last tick", codes == (0, 0) and last_line(hout).startswith(want) and last_line(gout).startswith(want), "exit %s and %s" % codes))
    res.append(("the slot nobody took is said to stay as a player who does nothing", "slot 2 of the scenario has nobody" in log_of(hout), ""))
    _, r0 = record(hout)
    _, r1 = record(gout)
    res.append(("with one record, and the guest's name in the match", r0 == r1 and len(r0) > 0 and "player1.name Gail" in scenario_of(gout), "%d lines" % len(r0)))


def match(a, d, name, humans, proxied=False, kill=None, stranger=False, poke=None, tick_ms=5, drop_ms=None, to_end=False, mods=()):
    """Runs a host in slot 0 and a guest in each other slot of `humans`. Returns the outs and exit codes by slot, and extras."""
    port = free_port()
    extra = ["--host", "--players", str(len(humans)), "--port", str(port), "--advertise", LOOP] + list(mods)
    if drop_ms:
        extra += ["--drop-ms", str(drop_ms)]
    if to_end:
        extra += ["--to-end"]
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
        extra = ["--join", "%s:%d" % (LOOP, to)] + list(mods)
        if poke and i == 0:
            extra += ["--poke", str(poke)]
        if to_end:
            extra += ["--to-end"]
        # a guest is not given the scenario: the host sends it
        procs[slot] = peer(a, d, None, slot, extra, tick_ms)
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


def replay(a, d, rec_path, slot, mods=()):
    out = os.path.join(d, "replay-as-%d" % slot)
    os.makedirs(out, exist_ok=True)
    log = open(os.path.join(out, "log.txt"), "w")
    code = subprocess.call([a.netplay, "--game", a.game, "--out", out, "--replay", rec_path, "--slot", str(slot)] + list(mods), stdout=log, stderr=subprocess.STDOUT)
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
        code, line = replay(a, d, path0, humans[-1], kw.get("mods", ())[:2])
        res.append(("the host's record replays as slot %d" % humans[-1], code == 0 and ("%d sync hashes equal" % hashes) in line, line))
    return outs, proxies, s


LUA_MOD = """
local created, refused = 0, 0
Mod.on("UnitCreated", function(owner, kind)
  created = created + 1
  Store.save({created = created, refused = refused})
end)
Mod.on("CanTarget", function(shooter, slot, weapon, items)
  local out = {}
  for i = 1, #items do
    if (items[i] + shooter) % 3 == 0 then out[i] = false refused = refused + 1 end
  end
  return out
end)
"""


def lua_mod(d):
    """A mod store holding a mod of one synced Lua script: the store's path and the mod's digest."""
    store = os.path.join(d, "store")

    def put(b):
        h = hashlib.sha256(b).hexdigest()
        os.makedirs(os.path.join(store, "blobs", h[:2]), exist_ok=True)
        with open(os.path.join(store, "blobs", h[:2], h), "wb") as f:
            f.write(b)
        return h

    script = put(LUA_MOD.encode())
    manifest = {"format": 1, "name": "Picky", "version": "0.1", "requires": {"hooks": 1, "lua": 1}, "store": 256,
                "parts": [{"kind": "lua", "digest": script, "name": "main.lua"}],
                "hooks": [{"hook": "UnitCreated", "part": "main.lua"}, {"hook": "CanTarget", "part": "main.lua"}]}
    return store, put(json.dumps(manifest).encode())


def run_case(a, case):
    d = os.path.join(a.out, case)
    os.makedirs(d, exist_ok=True)
    res = []
    if case == "sync2":
        for name in ("combat", "build", "radar"):
            check_sync(a, os.path.join(d, name), name, [0, 1], res)
    elif case == "sync3":
        check_sync(a, d, "defeat3", [0, 1, 2], res)
    elif case == "luamod":
        store, digest = lua_mod(d)
        check_sync(a, d, "combat", [0, 1], res, mods=["--mod-store", store, "--mod-set", digest])
    elif case == "lossy":
        _, proxies, _ = check_sync(a, d, "combat", [0, 1], res, proxied=True, tick_ms=10)
        lost = sum(p.lost for p in proxies)
        res.append(("the proxy lost datagrams", lost > 100, "%d lost" % lost))
    elif case == "garbage":
        outs, _, s = check_sync(a, d, "combat", [0, 1], res, stranger=True)
        line = last_line(outs[0])
        refused = int(line.split(";")[-1].split()[0]) if "refused" in line else 0
        res.append(("the host refused the stranger's datagrams", s.sent > 1000 and refused >= s.sent * 0.8, "%d sent, %d refused" % (s.sent, refused)))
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
        # the killed peer's record is cut off: it replays as far as it goes
        path2, r2 = record(outs[2])
        hashes = sum(1 for l in r2 if l[0] == "h")
        code, line = replay(a, d, path2, 2) if path2 else (None, "no record")
        res.append(("the killed peer's record replays to its end", code == 0 and hashes > 1 and ("%d sync hashes equal to the record's" % hashes) in line, "exit %s, %s" % (code, line)))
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
    elif case == "over":
        outs, codes, _, _ = match(a, d, "duel", [0, 1], to_end=True)
        lines = [last_line(outs[s]).split(";")[0:2] for s in (0, 1)]
        res.append(("both peers stop when the match is decided", codes == {0: 0, 1: 0} and lines[0] == lines[1] and "the match is over after tick" in lines[0][0], "; ".join(lines[0])))
        _, r0 = record(outs[0])
        _, r1 = record(outs[1])
        res.append(("with one record", r0 == r1 and len(r0) > 0, "%d lines" % len(r0)))
    elif case in ("code", "lan", "stun"):
        port = free_port()
        how = {"code": ["--advertise", LOOP], "lan": ["--lan"], "stun": []}[case]
        servers = []
        if case == "stun":
            servers = [FakeStun(), FakeStun()]
            for s in servers:
                s.start()
                how += ["--stun", "%s:%d" % (LOOP, s.port)]
        hd = os.path.join(d, "match")
        host, hout = peer(a, hd, "combat", None, ["--host", "--players", "2", "--port", str(port), "--code"] + how, tag="host")
        code = wait_for(os.path.join(hout, "invite.txt"))
        res.append(("the host prints a code", bool(code) and code.startswith("BTM-") and len(code) == 28, "a code of %d characters" % len(code or "")))
        guest, gout = peer(a, hd, None, None, ["--join", code or "none", "--code"], tag="guest")
        ch, cg = host.wait(timeout=600), guest.wait(timeout=600)
        want = "lockstep: reached tick %d;" % ticks_of("combat")
        res.append(("both reach the last tick", (ch, cg) == (0, 0) and last_line(hout).startswith(want) and last_line(gout).startswith(want), "exit %s and %s, %s" % (ch, cg, last_line(gout))))
        glog = open(os.path.join(gout, "log.txt")).read()
        res.append(("the guest was given its slot and the match", "joined as slot 1" in glog and os.path.exists(os.path.join(gout, "scenario.txt")), ""))
        _, r0 = record(hout)
        _, r1 = record(gout)
        res.append(("with one record", r0 == r1 and len(r0) > 0, "%d lines" % len(r0)))
        hlog = open(os.path.join(hout, "log.txt")).read()
        where = [l for l in hlog.splitlines() if "the code holds" in l]
        if case == "lan":
            res.append(("the code is of a private address that is not loopback", bool(where) and "private address (" in where[0] and "(127." not in where[0], "the host's line says private" if where else "no line"))
        if case == "stun":
            res.append(("the notice comes before the servers are asked", "are about to be asked: %s:%d, %s:%d" % (LOOP, servers[0].port, LOOP, servers[1].port) in hlog and "public IP address and nothing else" in hlog, ""))
            res.append(("each server was asked, and the code is of what they saw", all(s.asked >= 1 for s in servers) and bool(where) and "(%s:%d)" % (LOOP, port) in where[0], "asked %s times" % [s.asked for s in servers]))
            for s in servers:
                s.stop = True
            # two servers that see different ports
            a1, a2 = FakeStun(), FakeStun(shift=7)
            a1.start()
            a2.start()
            h2, o2 = peer(a, os.path.join(d, "symmetric"), "combat", None, ["--host", "--players", "2", "--code", "--stun", "%s:%d" % (LOOP, a1.port), "--stun", "%s:%d" % (LOOP, a2.port)], tag="host")
            ok = wait_for(os.path.join(o2, "invite.txt")) is not None
            asked_first = a1.asked
            # while its lobby is open the host asks again every 5 seconds, which keeps a router's mapping alive
            time.sleep(6.5)
            l2 = open(os.path.join(o2, "log.txt")).read()
            h2.kill()
            res.append(("two servers that disagree: the host says the router maps per destination", ok and "maps per destination" in l2, ""))
            res.append(("the host asks the servers again while it waits", a1.asked > asked_first and a2.asked > 1, "asked %d and %d times" % (a1.asked, a2.asked)))
            a1.stop = a2.stop = True
            # no server answers
            q = FakeStun(silent=True)
            q.start()
            h3, o3 = peer(a, os.path.join(d, "silent"), "combat", None, ["--host", "--players", "2", "--code", "--stun", "%s:%d" % (LOOP, q.port)], tag="host")
            c3 = h3.wait(timeout=60)
            l3 = open(os.path.join(o3, "log.txt")).read()
            res.append(("no answer: the host says so and stops", c3 == 2 and "no STUN server answered" in l3 and q.asked == 4, "exit %s, asked %d times" % (c3, q.asked)))
            q.stop = True
            # --no-stun with no address to give
            h4, o4 = peer(a, os.path.join(d, "no-stun"), "combat", None, ["--host", "--players", "2", "--code", "--no-stun"], tag="host")
            c4 = h4.wait(timeout=60)
            res.append(("--no-stun asks nobody and wants an address", c4 == 2 and "say --lan or --advertise" in open(os.path.join(o4, "log.txt")).read(), "exit %s" % c4))
    elif case == "punch":
        port = free_port()
        st = FakeStun()
        st.start()
        host, hout = peer(a, d, "combat", None, ["--host", "--players", "2", "--port", str(port), "--advertise", LOOP, "--deaf", "--code"], tag="host", stdin=subprocess.PIPE)
        code = wait_for(os.path.join(hout, "invite.txt"))
        guest, gout = peer(a, d, None, None, ["--join", code or "none", "--code", "--stun", "%s:%d" % (LOOP, st.port), "--reply-after-ms", "300"], tag="guest")
        reply = None
        t0 = time.time()
        while time.time() - t0 < 30 and not reply:
            lines = open(os.path.join(gout, "log.txt")).read().splitlines()
            for i, l in enumerate(lines):
                if "the reply code" in l and i + 1 < len(lines) and lines[i + 1].strip().startswith("BTM-"):
                    reply = lines[i + 1].strip()
            time.sleep(0.1)
        glog = open(os.path.join(gout, "log.txt")).read()
        res.append(("with no answer, the guest says which server it asks and shows a reply code", bool(reply) and "are about to be asked" in glog and "the session's secret" in glog and st.asked >= 1, "a code of %d characters" % len(reply or "")))
        hlog = open(os.path.join(hout, "log.txt")).read()
        res.append(("until then the host has welcomed nobody", "joined as" not in hlog, ""))
        # what is typed first is not a code; then the guest's
        host.stdin.write(("hello\n%s\n" % (reply or "")).encode())
        host.stdin.flush()
        ch, cg = host.wait(timeout=600), guest.wait(timeout=600)
        hlog = open(os.path.join(hout, "log.txt")).read()
        glog = open(os.path.join(gout, "log.txt")).read()
        res.append(("a line that is no code is said to be none", "not a reply code" in hlog, ""))
        res.append(("the host punches towards the guest, and the guest sees it", "punching towards %s:" % LOOP in hlog and "the host's punch arrived" in glog, ""))
        want = "lockstep: reached tick %d;" % ticks_of("combat")
        res.append(("and the match is played", (ch, cg) == (0, 0) and last_line(hout).startswith(want) and last_line(gout).startswith(want), "exit %s and %s" % (ch, cg)))
        _, r0 = record(hout)
        _, r1 = record(gout)
        res.append(("with one record", r0 == r1 and len(r0) > 0, "%d lines" % len(r0)))
        st.stop = True
    elif case == "mod":
        os.makedirs(d, exist_ok=True)
        mod = os.path.join(d, "mod.bin")
        with open(mod, "wb") as f:
            f.write(b"not a real mod: only its digest matters to the join" * 20)
        digest = subprocess.run([a.netplay, "--digest", mod], capture_output=True, text=True).stdout.strip()
        res.append(("the program gives a file's digest", len(digest) == 64, digest[:12] + "..."))
        sc = os.path.join(d, "with-mod.txt")
        with open(sc, "w", newline="\n") as f:
            f.write(open(os.path.join(SCEN, "walk.txt")).read() + "ai_mod %s\nai_mod_players 0\n" % digest)
        port = free_port()
        h0, o0 = peer(a, os.path.join(d, "host-without"), sc, 0, ["--host", "--players", "2", "--port", str(port), "--advertise", LOOP])
        c0 = h0.wait(timeout=60)
        res.append(("a host with no file of that digest does not start", c0 == 2 and "was given none" in open(os.path.join(o0, "log.txt")).read(), "exit %s" % c0))
        host, hout = peer(a, d, sc, 0, ["--host", "--players", "2", "--port", str(port), "--advertise", LOOP, "--ai-mod", mod])
        time.sleep(0.5)
        g1, o1 = peer(a, os.path.join(d, "guest-without"), None, 1, ["--join", "%s:%d" % (LOOP, port)])
        c1 = g1.wait(timeout=120)
        res.append(("a guest with no such file is told and leaves", c1 == 4 and "plays its computer players with a mod" in last_line(o1), "exit %s, %s" % (c1, last_line(o1))))
        other = os.path.join(d, "other.bin")
        with open(other, "wb") as f:
            f.write(b"another file")
        # by now the host has loaded the match: a guest who leaves must not make it start
        time.sleep(4)
        g2, o2 = peer(a, os.path.join(d, "guest-other"), None, 1, ["--join", "%s:%d" % (LOOP, port), "--ai-mod", other])
        c2 = g2.wait(timeout=120)
        res.append(("a guest with another file is told so", c2 == 4 and "is another" in last_line(o2), "exit %s" % c2))
        time.sleep(0.5)
        hlog = open(os.path.join(hout, "log.txt")).read()
        res.append(("the host is told at once and frees the slot", hlog.count("is gone before the match began") == 2, ""))
        g3, o3 = peer(a, d, None, 1, ["--join", "%s:%d" % (LOOP, port), "--ai-mod", mod])
        c3, ch = g3.wait(timeout=300), host.wait(timeout=300)
        want = "lockstep: reached tick %d;" % ticks_of("walk")
        res.append(("a guest with the file plays the match", (ch, c3) == (0, 0) and last_line(o3).startswith(want), "exit %s and %s" % (ch, c3)))
    elif case == "kickstart":
        kick_start_case(a, d, res)
    elif case == "lobby":
        lobby_case(a, d, res)
    elif case == "lobbymap":
        map_case(a, d, res)
    elif case == "lobbyfile":
        lobby_file_case(a, d, res)
    elif case == "refused":
        port = free_port()
        host, hout = peer(a, d, "combat", 0, ["--host", "--players", "2", "--port", str(port), "--advertise", LOOP])
        time.sleep(0.5)
        # another scenario: the host has the secret's proof and refuses with the reason
        g1, o1 = peer(a, os.path.join(d, "other-scenario"), "walk", 1, ["--join", "%s:%d" % (LOOP, port)])
        c1 = g1.wait(timeout=120)
        res.append(("a guest given another match is refused", c1 == 4 and "the host was given another match" in last_line(o1), "exit %s, %s" % (c1, last_line(o1))))
        # another secret: no answer at all, so the guest gives up after its 20 seconds
        g2, o2 = peer(a, os.path.join(d, "other-secret"), "combat", 1, ["--secret", "ffeeddccbb", "--join", "%s:%d" % (LOOP, port)])
        c2 = g2.wait(timeout=120)
        res.append(("a guest with another secret gets no answer", c2 == 4 and "no answer from the host's address" in last_line(o2), "exit %s, %s" % (c2, last_line(o2))))
        # other game data (a test knob makes this peer's digest another)
        g4, o4 = peer(a, os.path.join(d, "other-data"), None, 1, ["--join", "%s:%d" % (LOOP, port)], env={"BTM_NET_TEST_DATA_SALT": "x"})
        c4 = g4.wait(timeout=120)
        res.append(("a guest with other game data is refused", c4 == 4 and "game data differs" in last_line(o4), "exit %s, %s" % (c4, last_line(o4))))
        res.append(("the host still waits", host.poll() is None, ""))
        host.kill()
        host.wait()
        # the guest of another secret sent a hello every 250 ms: after 20 the host stopped hearing that source for a minute
        res.append(("a source that keeps sending a wrong secret is shut out", "hellos with a wrong secret within 10 s" in open(os.path.join(hout, "log.txt"), errors="replace").read(), ""))
        # another build is a warning: the host takes the guest and says so, and the match is played (the two are in truth the same build)
        port2 = free_port()
        h3, ho3 = peer(a, os.path.join(d, "other-build"), "walk", 0, ["--host", "--players", "2", "--port", str(port2), "--advertise", LOOP])
        time.sleep(0.5)
        g3, go3 = peer(a, os.path.join(d, "other-build"), None, 1, ["--join", "%s:%d" % (LOOP, port2)], env={"BTM_NET_TEST_BUILD_SALT": "x"})
        c3 = (h3.wait(timeout=300), g3.wait(timeout=300))
        warned = "runs another build" in open(os.path.join(ho3, "log.txt")).read()
        res.append(("a guest of another build is taken with a warning and the match is played", c3 == (0, 0) and warned and "reached tick" in last_line(go3), "exit %s and %s, warned %s" % (c3 + (warned,))))
        # a host told to allow a mismatch takes a guest with other game data, and the match is played (the data is in truth the same)
        port3 = free_port()
        h5, ho5 = peer(a, os.path.join(d, "allowed"), "walk", 0, ["--host", "--players", "2", "--port", str(port3), "--advertise", LOOP], env={"BTM_NET_ALLOW_MISMATCH": "1"})
        time.sleep(0.5)
        g5, go5 = peer(a, os.path.join(d, "allowed"), None, 1, ["--join", "%s:%d" % (LOOP, port3)], env={"BTM_NET_TEST_DATA_SALT": "x"})
        c5 = (h5.wait(timeout=300), g5.wait(timeout=300))
        res.append(("with the override the host takes it and the match is played", c5 == (0, 0) and "reached tick" in last_line(go5), "exit %s and %s" % c5))
    return case, res


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--netplay", required=True)
    ap.add_argument("--game", required=True)
    ap.add_argument("--out", required=True)
    ap.add_argument("--only", default="")
    a = ap.parse_args()
    a.netplay = os.path.abspath(a.netplay)
    cases = ["sync2", "sync3", "lossy", "garbage", "kill", "desync", "over", "code", "lan", "stun", "punch", "luamod", "mod", "refused", "lobby", "kickstart", "lobbymap", "lobbyfile"]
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
