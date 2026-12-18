#!/usr/bin/env python3
"""The in-game multiplayer screens (docs/multiplayer-screens.md, section 3), run with no window.

Two processes of btm-playtest, each `--headless --realtime` with a script of mouse and key input, go through the game's own menus:
nobody types on a terminal and no option names a match. Every socket is on the loopback address: the host's code is made to hold
127.0.0.1 by the test knob `BTM_NET_TEST_ADVERTISE`, or by a fake STUN server on loopback in the case `internet`. A file stands for
the clipboard (`BTM_CLIPBOARD_FILE`): the host's copy of its code and the guest's paste go through it, and the user's clipboard is
not touched. The host plays the scenario `decided` in the place of the room's map (`BTM_NET_TEST_SCENARIO`), so that the match ends
at tick 900 and the score screen follows.

Cases and checks:

  * main: the host clicks MULTI, the first line, Select, types its name; the room opens; the invite code is in the file that stands
    for the clipboard. The guest clicks MULTI, the third line, Select, types its name, pastes with Ctrl+V and presses Enter; it
    joins, and its room shows both names. The host presses Start; both play; each gives an order; the guest's pause key pauses the
    match and the notice is on both; the match is decided; both see the score screen with the names; both press its button and are at
    the main menu; a second match is hosted and joined in the same two processes and is decided too. The records of each match are
    equal on both machines, hold an order of each slot, and the host's replays headless as the other player.
  * code: a mistyped code is refused on the spot with the reason; nothing is sent.
  * nohost: a code whose host has gone: the guest says the host does not answer.
  * kick: the host removes the guest from its room; the guest is told.
  * build: a guest of another build joins, and the host warns that it runs another build.
  * internet: the host hosts "over the internet", accepts the notice, learns its address from a fake STUN server on loopback, and a
    guest joins by that code.
  * hostleave, guestleave: the host (the guest) leaves the room by Previous Menu; the other is told within 2 seconds ("The host
    closed the game.", "Bob left.").
  * computer: the host alone puts a computer player in an open seat, sets its colour, side and team, opens another seat and gives
    it back, and starts; the match's text has the computer player, the match plays 450 ticks (`BTM_NET_TEST_TICKS`) and its record
    replays headless.
  * seats: a guest sets its own colour, side and team and both rooms show them; a colour another seat has (asked for directly with
    the script's `act`, as the room never would) is refused; the host adds a computer player; with everybody on one team Start is
    refused with the reason in the messages; two allied people against the computer play 600 ticks with equal records, whose text
    carries the seats, and the host's replays headless as the guest.

The screenshots are written beside each case's logs (`<out>/<case>/<host|guest>/shots/frame-NNNNN.png`); they are what a person
looks at to judge the screens.

    screens_check.py --playtest btm-playtest.exe --netplay btm-netplay.exe --game TA_DIR --out DIR [--cases main,code,...]

Exit status 0 when every check passes.
"""
import argparse
import os
import re
import socket
import subprocess
import sys
import threading
import time

HERE = os.path.dirname(os.path.abspath(__file__))
SCEN = os.path.join(HERE, "..", "scenarios")
LOOP = "127.0.0.1"
CODE = re.compile(r"BTM-[0-9A-Z]{4}(-[0-9A-Z]{4}){7}")

# Where things are on the 640 by 480 menus.
MULTI = (185, 438)
ROWS = [(200, 106), (200, 121), (200, 136)]
SELECT = (533, 293)
START = (570, 452)
SEAT1 = (57, 99)
YES = (239, 183)
COMMANDER = (560, 103)
SCORE_MAIN_MENU = (520, 425)


def click(f, xy):
    """A left click at `xy` from frame `f`: three lines."""
    x, y = xy
    return "%d mouse move %d %d\n%d mouse left down %d %d\n%d mouse left up %d %d\n" % (f, x, y, f + 2, x, y, f + 4, x, y)


def typed(f, text):
    return "".join("%d char %s\n" % (f + i, c) for i, c in enumerate(text))


def paste(f):
    """Ctrl+V: the key code of V with Ctrl held."""
    return "%d key down 17\n%d key down 86\n%d key up 86\n%d key up 17\n" % (f, f + 1, f + 2, f + 3)


def enter(f):
    return "%d char 13\n" % f


def order(f):
    """The commander starts at the middle of the view: select it, then order it to a place (a right click, then a left click after a
    second selection, so that either setting of the interface gives an order)."""
    return click(f, (385, 232)) + "%d mouse move 300 330\n%d mouse right down 300 330\n%d mouse right up 300 330\n" % (f + 40, f + 42, f + 44) + click(f + 100, (385, 232)) + click(f + 120, (480, 300))


def host_session(f, name=None):
    """From the main menu to the host's room: MULTI, the first line, Select (the name box the first time). Ends with the room open."""
    s = click(f, MULTI) + click(f + 50, SELECT)
    if name:
        s += typed(f + 70, name) + enter(f + 80)
    return s + "%d wait phase 2\n" % (f + 90)


def guest_session(f, name=None, wait_ms=0):
    """From the main menu to the guest's room: MULTI, the third line, Select (the name box the first time), Ctrl+V, Enter."""
    s = click(f, MULTI) + click(f + 40, ROWS[2]) + click(f + 50, SELECT)
    if name:
        s += typed(f + 70, name) + enter(f + 80)
    if wait_ms:
        s += "%d wait ms %d\n" % (f + 95, wait_ms)
    return s + "%d shot\n" % (f + 98) + paste(f + 100) + "%d shot\n" % (f + 108) + enter(f + 110)


def free_port():
    s = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
    s.bind((LOOP, 0))
    p = s.getsockname()[1]
    s.close()
    return p


class FakeStun(threading.Thread):
    """A STUN server on loopback: answers a Binding request with the address it saw (as netplay_check.py's)."""

    def __init__(self):
        super().__init__(daemon=True)
        self.sock = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
        self.sock.bind((LOOP, 0))
        self.sock.settimeout(0.05)
        self.port = self.sock.getsockname()[1]
        self.asked, self.stop = 0, False

    def run(self):
        cookie = 0x2112a442
        while not self.stop:
            try:
                d, src = self.sock.recvfrom(2048)
            except (socket.timeout, ConnectionResetError):
                continue
            if len(d) != 20 or d[:4] != b"\x00\x01\x00\x00" or int.from_bytes(d[4:8], "big") != cookie:
                continue
            self.asked += 1
            port = src[1] ^ (cookie >> 16)
            addr = int.from_bytes(socket.inet_aton(src[0]), "big") ^ cookie
            body = b"\x00\x20\x00\x08\x00\x01" + port.to_bytes(2, "big") + addr.to_bytes(4, "big")
            self.sock.sendto(b"\x01\x01\x00\x0c" + d[4:20] + body, src)


class Case:
    """The two processes of a case: their directories, scripts and logs."""

    def __init__(self, a, name):
        self.a = a
        self.dir = os.path.join(a.out, name)
        os.makedirs(self.dir, exist_ok=True)
        self.clip = os.path.join(self.dir, "clipboard.txt")
        open(self.clip, "w").close()
        self.procs = {}

    def start(self, who, script, frames, env=None, tick_ms=33):
        d = os.path.join(self.dir, who)
        os.makedirs(d, exist_ok=True)
        path = os.path.join(d, "script.txt")
        with open(path, "w", newline="\n") as f:
            f.write(script)
        e = dict(os.environ)
        e["BTM_CLIPBOARD_FILE"] = self.clip
        e.update(env or {})
        cmd = [os.path.abspath(self.a.playtest), "--game", self.a.game, "--headless", "--realtime", "--frames", str(frames), "--tick-ms", str(tick_ms),
               "--script", path, "--shots", os.path.join(d, "shots"), "--net-out", os.path.join(d, "net")]
        log = open(os.path.join(d, "log.txt"), "w")
        self.procs[who] = subprocess.Popen(cmd, stdout=log, stderr=subprocess.STDOUT, cwd=d, env=e)

    def wait_code(self, old=""):
        """The invite code the host put on the clipboard (another than `old`)."""
        for _ in range(1200):
            m = CODE.search(open(self.clip).read())
            if m and m.group(0) != old:
                return m.group(0)
            time.sleep(0.05)
        return None

    def finish(self, timeout=900):
        codes = {}
        for k, p in self.procs.items():
            try:
                codes[k] = p.wait(timeout=timeout)
            except subprocess.TimeoutExpired:
                p.kill()
                codes[k] = "timeout"
        return codes

    def log(self, who):
        try:
            return open(os.path.join(self.dir, who, "log.txt"), errors="replace").read()
        except OSError:
            return ""

    def shot(self, who, frame):
        return os.path.exists(os.path.join(self.dir, who, "shots", "frame-%05d.png" % frame))

    def records(self, who):
        d = os.path.join(self.dir, who, "net", "replays")
        try:
            return sorted(os.path.join(d, f) for f in os.listdir(d) if f.endswith(".btmrec"))
        except OSError:
            return []


def rec_lines(path):
    try:
        return [l for l in open(path) if l[:2] in ("c ", "h ")]
    except OSError:
        return []


def main_case(a):
    c = Case(a, "main")
    res = []
    env = {"BTM_NET_TEST_ADVERTISE": LOOP, "BTM_NET_TEST_SCENARIO": os.path.join(SCEN, "decided.txt")}
    # the first match: the host's room opens at about frame 150, Start when the guest is in; the match is decided at tick 900, about
    # 30 seconds after it starts; the score screen's button at 1650
    h = host_session(60, "Alice") + "160 shot\n170 wait seats 2\n175 wait ms 1500\n200 shot\n" + click(210, START) + "230 wait started\n" + order(520) + "790 shot\n1600 shot\n"
    h += click(1650, SCORE_MAIN_MENU) + "1700 shot\n"
    # the second match: no name box this time
    h += host_session(1760) + "1860 shot\n1870 wait seats 2\n1875 wait ms 1500\n" + click(1900, START) + "1920 wait started\n3500 shot\n"
    h += click(3550, SCORE_MAIN_MENU) + "3600 shot\n"
    g = guest_session(60, "Bob") + "180 wait phase 2\n185 wait ms 500\n200 shot\n230 wait started\n" + order(560)
    # the pause key, twice: the notice on both
    g += "760 key down 19\n762 key up 19\n790 shot\n860 key down 19\n862 key up 19\n1600 shot\n"
    g += click(1650, SCORE_MAIN_MENU) + "1700 shot\n"
    g += guest_session(1760, None, wait_ms=8000) + "1880 wait phase 2\n1885 wait ms 500\n1890 shot\n1920 wait started\n3500 shot\n"
    g += click(3550, SCORE_MAIN_MENU) + "3600 shot\n"
    c.start("host", h, 3650, env)
    code1 = c.wait_code()
    res.append(("the host's room put its invite code on the clipboard", code1 is not None, code1 or "no code"))
    c.start("guest", g, 3650, env)
    codes = c.finish()
    hl, gl = c.log("host"), c.log("guest")
    res.append(("both end without an error", codes == {"host": 0, "guest": 0}, str(codes)))
    res.append(("the guest pasted the code and joined: the host has Bob", hl.count('slot 1 joined as "Bob"') >= 1, ""))
    res.append(("the guest's room shows both names", "slot 0: Alice" in gl and "slot 1: Bob (this machine)" in gl, ""))
    res.append(("the host's Start fixed the match with both names", 'slot 0 "Alice", slot 1 "Bob"' in hl, ""))
    res.append(("the guest's pause shows the notice on the host, and goes away", "status: paused by a player" in hl and hl.find("the match is paused") < hl.find("the match goes on"), ""))
    res.append(("and on the guest", "status: paused by a player" in gl, ""))
    over = "lockstep: the match is over after tick 900"
    res.append(("the first match is decided on both", hl.count(over) >= 1 and gl.count(over) >= 1, ""))
    res.append(("the second match is hosted, joined and decided in the same processes", hl.count('slot 1 joined as "Bob"') >= 2 and hl.count(over + ";") >= 2 and gl.count(over + ";") >= 2, "host %d, guest %d" % (hl.count(over + ";"), gl.count(over + ";"))))
    for k in ("host", "guest"):
        res.append(("the %s's screens were drawn (rooms, match, score screen, main menu)" % k, all(c.shot(k, f) for f in (200, 790, 1600, 1700, 3500, 3600)), ""))
    hr, gr = c.records("host"), c.records("guest")
    res.append(("each machine wrote a record of each match", len(hr) >= 2 and len(gr) >= 2, "host %d, guest %d" % (len(hr), len(gr))))
    for i in range(min(2, len(hr), len(gr))):
        a1, b1 = rec_lines(hr[i]), rec_lines(gr[i])
        n = min(len(a1), len(b1))
        hashes = sum(1 for l in a1[:n] if l[0] == "h")
        res.append(("match %d: the two records are equal as far as both go" % (i + 1), n > 0 and a1[:n] == b1[:n] and hashes >= 5, "%d lines, %d sync hashes" % (n, hashes)))
        if i == 0:
            slots = sorted(set(l.split()[2] for l in a1 if l[0] == "c"))
            res.append(("match 1: each player's order travelled", slots == ["0", "1"], "commands of slots %s" % (", ".join(slots) or "none")))
        rd = os.path.join(c.dir, "replay%d" % (i + 1))
        r = subprocess.run([os.path.abspath(a.netplay), "--game", a.game, "--out", rd, "--replay", hr[i], "--slot", "1"], capture_output=True, text=True)
        line = ([l for l in r.stderr.splitlines() if l.startswith("lockstep")] or ["(no line)"])[-1]
        all_h = sum(1 for l in a1 if l[0] == "h")
        res.append(("match %d: the host's record replays headless as the other player" % (i + 1), ("%d sync hashes equal to the record's" % all_h) in line and "desync" not in line, line))
    return res


def code_case(a):
    """A mistyped code: one character of a real code changed. Then a code of the widest characters: every one of its 43 must enter the
    box (a box too narrow would cut it, and the reason would be that it is not complete)."""
    res = []
    good = "BTM-25ZG-0001-XT3P-MHTP-ZXSX-SGR8-AZZP-PG0C"
    for name, text in (("code", good[:-1] + "D"), ("code-wide", "BTM-" + "-".join(["MWMW"] * 8))):
        c = Case(a, name)
        with open(c.clip, "w") as f:
            f.write(text)
        c.start("guest", guest_session(60, "Bob") + "200 shot\n", 260)
        codes = c.finish()
        gl = c.log("guest")
        what = "a mistyped code is refused on the spot, with the reason" if name == "code" else "a code of the widest characters enters the box whole"
        res.append((what, codes["guest"] == 0 and "menu: the code is refused: The code was mistyped somewhere." in gl and "joining the host" not in gl, "exit %s" % codes["guest"]))
    return res


def room_case(a):
    """The host's room alone: an option, a side, the map selector, the message box (a word, then a reply code), Previous Menu."""
    c = Case(a, "room")
    env = {"BTM_NET_TEST_ADVERTISE": LOOP}
    h = host_session(60, "Alice") + "160 shot\n" + click(170, COMMANDER) + "185 shot\n" + click(195, (149, 79)) + "210 shot\n"
    h += click(220, (387, 316)) + "240 shot\n" + click(250, (200, 150)) + "265 shot\n" + click(275, (489, 347)) + "300 shot\n"
    # the message box: a word is no reply code; the code on the clipboard (the host's own, a code of this session) is taken as one
    h += click(310, (160, 451)) + typed(320, "hello") + enter(330) + "345 shot\n" + paste(350) + enter(360) + "380 shot\n"
    h += click(400, (570, 425)) + "440 shot\n"
    c.start("host", h, 460, env)
    codes = c.finish()
    hl = c.log("host")
    return [("the room's option button changes the host's match", "the option commander_death is now 0" in hl, "exit %s" % codes),
            ("a side button changes the seat's side", "slot 0 plays CORE" in hl, ""),
            ("the map selector chooses another map", "netplay: the map is now" in hl, (re.findall(r"netplay: the map is now .*", hl) or ["none"])[-1]),
            ("a word in the message box is not taken as a reply code", "menu: room: Only a player's reply code can be pasted there." in hl, ""),
            ("a reply code in the message box is", "menu: room: Reply code taken" in hl, ""),
            ("Previous Menu leaves the room for Select Connection", c.shot("host", 440), "")]


def nohost_case(a):
    """A code whose host has gone: the host's process is ended (by its own id) once its code is out."""
    c = Case(a, "nohost")
    env = {"BTM_NET_TEST_ADVERTISE": LOOP}
    c.start("host", host_session(60, "Alice") + "200 shot\n2000 shot\n", 2100, env)
    code = c.wait_code()
    c.procs["host"].kill()
    c.procs["host"].wait()
    del c.procs["host"]
    # after 5 seconds with no answer the guest makes a reply code (its address as a fake STUN server on loopback sees it) and shows it;
    # it gives up after 60 seconds in all
    st = FakeStun()
    st.start()
    c.start("guest", guest_session(60, "Bob") + "400 shot\n2050 shot\n", 2100, dict(env, BTM_NET_STUN="%s:%d" % (LOOP, st.port)))
    codes = c.finish()
    st.stop = True
    gl = c.log("guest")
    reply = CODE.search(open(c.clip).read())
    return [("a guest with no answer shows a reply code, copied to the clipboard", st.asked >= 1 and reply is not None and reply.group(0) != code and "the reply code, for the host to paste" in gl, "asked %d times" % st.asked),
            ("and is told at last that the host does not answer", code is not None and codes["guest"] == 0 and "menu: failed: The host does not answer." in gl, "exit %s" % codes["guest"])]


def kick_case(a):
    c = Case(a, "kick")
    env = {"BTM_NET_TEST_ADVERTISE": LOOP}
    h = host_session(60, "Alice") + "170 wait seats 2\n175 wait ms 1000\n" + click(200, SEAT1) + "220 shot\n" + click(230, YES) + "260 shot\n400 shot\n"
    g = guest_session(60, "Bob") + "180 wait phase 2\n200 shot\n400 shot\n"
    c.start("host", h, 420, env)
    c.wait_code()
    c.start("guest", g, 420, env)
    codes = c.finish()
    hl, gl = c.log("host"), c.log("guest")
    return [("the host removes the guest from its room", "removed from the match by the host" in hl, "exit %s" % codes),
            ("and the guest is told so", "menu: failed: The host removed you from the game." in gl, "")]


def build_case(a):
    c = Case(a, "build")
    env = {"BTM_NET_TEST_ADVERTISE": LOOP}
    c.start("host", host_session(60, "Alice") + "170 wait seats 2\n500 shot\n", 520, env)
    c.wait_code()
    c.start("guest", guest_session(60, "Bob") + "180 wait phase 2\n300 shot\n", 320, dict(env, BTM_NET_TEST_BUILD_SALT="another"))
    codes = c.finish()
    hl, gl = c.log("host"), c.log("guest")
    return [("a guest of another build joins", "slot 1: Bob (this machine)" in gl and "menu: failed" not in gl, "exit %s" % codes),
            ("and the host warns that it runs another build", "runs another build" in hl, "")]


def internet_case(a):
    """Over the internet, on loopback: the notice, then the fake server's answer makes the code."""
    c = Case(a, "internet")
    st = FakeStun()
    st.start()
    env = {"BTM_NET_STUN": "%s:%d" % (LOOP, st.port)}
    # the second line, Select, the name; the notice box: Enter is its OK
    h = click(60, MULTI) + click(100, ROWS[1]) + click(110, SELECT) + typed(130, "Alice") + enter(140) + "160 shot\n" + enter(170) + "180 wait phase 2\n190 shot\n200 wait seats 2\n210 wait ms 1000\n220 shot\n"
    c.start("host", h, 240, env)
    code = c.wait_code()
    c.start("guest", guest_session(60, "Bob") + "180 wait phase 2\n200 shot\n", 220, env)
    codes = c.finish()
    st.stop = True
    hl = c.log("host")
    return [("over the internet: the notice, the server asked, a code of the address it saw", st.asked >= 1 and code is not None and "127.0.0.1" in hl and "about to be asked" in hl, "asked %d times" % st.asked),
            ("and a guest joins by that code", 'slot 1 joined as "Bob"' in hl, "exit %s" % codes)]


PREVMENU = (570, 425)


def seat_xy(p, k):
    """Where seat `p`'s name (k 0), side (1), colour (2) and team (3) are in the room."""
    return ((57, 149, 187, 267)[k], 79 + 20 * p)


class Watch(threading.Thread):
    """Watches the logs of a case while it runs: the time each pattern was first seen in each log."""

    def __init__(self, c, wanted):
        super().__init__(daemon=True)
        self.c, self.wanted, self.seen, self.stop = c, wanted, {}, False

    def run(self):
        while not self.stop:
            for who, pat in self.wanted:
                if (who, pat) not in self.seen and pat in self.c.log(who):
                    self.seen[(who, pat)] = time.time()
            time.sleep(0.02)

    def between(self, a, b):
        """Seconds from the first sight of `a` to that of `b` (each a (who, pattern)); None when either was not seen."""
        if a in self.seen and b in self.seen:
            return self.seen[b] - self.seen[a]
        return None


def leave_case(a, who_leaves):
    """The host (or the guest) leaves the room by Previous Menu: the other is told at once, not after the 15 seconds of silence."""
    c = Case(a, "%sleave" % who_leaves)
    env = {"BTM_NET_TEST_ADVERTISE": LOOP}
    h = host_session(60, "Alice") + "170 wait seats 2\n175 wait ms 1500\n"
    g = guest_session(60, "Bob") + "180 wait phase 2\n185 wait ms 1500\n"
    if who_leaves == "host":
        h += click(200, PREVMENU) + "230 shot\n"
        g += "190 wait phase 5\n200 shot\n"
        told = ("guest", "menu: failed: The host closed the game.")
    else:
        g += click(200, PREVMENU) + "230 shot\n"
        h += "190 wait seats 1\n195 wait ms 300\n200 shot\n"
        told = ("host", "menu: room: Bob left.")
    left = (who_leaves, "menu: left the session")
    w = Watch(c, [left, told])
    w.start()
    c.start("host", h, 300, env)
    c.wait_code()
    c.start("guest", g, 300, env)
    codes = c.finish()
    w.stop = True
    dt = w.between(left, told)
    hl = c.log("host")
    if who_leaves == "host":
        return [("the host leaves its room: the guest is told within 2 seconds", dt is not None and dt < 2, "%s s, exit %s" % ("%.2f" % dt if dt is not None else "never", codes))]
    return [("a guest leaves the room: its seat is free on the host at once", dt is not None and dt < 2 and "is gone before the match began (it left)" in hl,
             "%s s, exit %s" % ("%.2f" % dt if dt is not None else "never", codes))]


def hostleave_case(a):
    return leave_case(a, "host")


def guestleave_case(a):
    return leave_case(a, "guest")


def rec_text(path):
    """The match's text a record holds (its `scenario` line, in hex)."""
    try:
        for l in open(path, errors="replace"):
            if l.startswith("scenario "):
                return bytes.fromhex(l.split()[1]).decode("utf-8", "replace")
    except (OSError, ValueError):
        pass
    return ""


def reached(path, tick):
    """Whether a record holds the sync hash of `tick`: the match was played that far."""
    return any(l.startswith("h %d " % tick) for l in rec_lines(path))


def replay(a, c, rec, name, slot):
    rd = os.path.join(c.dir, name)
    r = subprocess.run([os.path.abspath(a.netplay), "--game", a.game, "--out", rd, "--replay", rec, "--slot", str(slot)], capture_output=True, text=True)
    line = ([l for l in r.stderr.splitlines() if l.startswith("lockstep")] or ["(no line)"])[-1]
    n = sum(1 for l in rec_lines(rec) if l[0] == "h")
    return ("%d sync hashes equal to the record's" % n) in line and "desync" not in line and n > 0, line


def computer_case(a):
    """The host alone puts a computer player in the open seat, gives it a colour and a team, and starts: the match is the host and
    the computer, its text says so, and it plays to its end (a short match, by a test knob) and replays headless."""
    c = Case(a, "computer")
    env = {"BTM_NET_TEST_ADVERTISE": LOOP, "BTM_NET_TEST_TICKS": "450"}
    h = host_session(60, "Alice") + "160 shot\n" + click(170, seat_xy(1, 0)) + "185 wait computers 1\n190 shot\n"
    # the computer's colour twice (1 to 2 to 3), its side, its team; then it is taken out and put back
    h += click(195, seat_xy(1, 2)) + click(210, seat_xy(1, 2)) + click(225, seat_xy(1, 1)) + click(240, seat_xy(1, 3)) + "255 wait ms 500\n260 shot\n"
    h += click(270, seat_xy(2, 0)) + "285 wait computers 2\n" + click(290, seat_xy(2, 0)) + "305 wait ms 500\n310 shot\n"
    h += click(320, START) + "335 wait started\n800 shot\n"
    c.start("host", h, 900, env)
    codes = c.finish()
    hl = c.log("host")
    recs = c.records("host")
    t = rec_text(recs[0]) if recs else ""
    res = [("an open seat takes a computer player on a click, and gives it back on another", "slot 1 is a computer player" in hl and "slot 2 is open again" in hl, "exit %s" % codes),
           ("the host sets the computer player's colour, side and team", "slot 1 has colour 3" in hl and "slot 1 plays ARM" in hl and "slot 1 is on team 1" in hl, ""),
           ("Start works with the host and a computer player", "starting with the 0 who joined and 1 computer players" in hl, ""),
           ("the match's text has the computer player as it was set", "player1.controller ai" in t and "player1.side ARM" in t and "player1.color 3" in t and "player1.team 1" in t and "player2." not in t, "")]
    # the match stands at its last tick (nobody is beaten in 15 seconds) until the program ends
    res.append(("the match plays its 450 ticks", bool(recs) and reached(recs[0], 450), ""))
    if recs:
        ok, line = replay(a, c, recs[0], "replay", 0)
        res.append(("its record replays headless", ok, line))
    else:
        res.append(("its record replays headless", False, "no record"))
    return res


def seats_case(a):
    """A guest sets its own colour, side and team; a colour another seat has is refused; the host adds a computer player; with
    everybody on one team Start is refused; with the computer on another team the match of two allied people against the computer
    plays, with equal records that replay headless."""
    c = Case(a, "seats")
    env = {"BTM_NET_TEST_ADVERTISE": LOOP, "BTM_NET_TEST_TICKS": "600"}
    h = host_session(60, "Alice") + "170 wait seats 2\n175 wait ms 500\n" + click(180, seat_xy(3, 0)) + "195 wait computers 1\n200 shot\n"
    h += "210 wait ms 4000\n215 shot\n"
    # the host's team and the computer's: all on team 1, Start is refused; the computer on team 2, Start
    h += click(220, seat_xy(0, 3)) + click(235, seat_xy(3, 3)) + "250 wait ms 500\n" + click(255, START) + "270 wait ms 500\n275 shot\n"
    h += click(285, seat_xy(3, 3)) + "300 wait ms 500\n305 shot\n" + click(310, START) + "325 wait started\n900 shot\n"
    g = guest_session(60, "Bob") + "180 wait phase 2\n185 wait ms 1500\n"
    # the guest's colour (1 to 2: the next nobody has), its side (CORE to ARM), its team (none to 1); then colour 0, the host's, asked
    # for directly as the room never would
    g += click(190, seat_xy(1, 2)) + click(205, seat_xy(1, 1)) + click(220, seat_xy(1, 3)) + "235 act 15 1 0\n240 wait ms 1500\n245 shot\n"
    g += "260 wait ms 2500\n270 shot\n300 wait started\n900 shot\n"
    c.start("host", h, 1000, env)
    c.wait_code()
    c.start("guest", g, 1000, env)
    codes = c.finish()
    hl, gl = c.log("host"), c.log("guest")
    res = [("both end without an error", codes == {"host": 0, "guest": 0}, str(codes)),
           ("the guest's own colour, side and team reach the host", "slot 1 has colour 2, as its player asked" in hl and "slot 1 plays ARM, as its player asked" in hl and "slot 1 is on team 1, as its player asked" in hl, ""),
           ("the guest's room shows them", "slot 1: Bob (this machine), ARM, colour 2, team 1" in gl, ""),
           ("and the computer player the host added", "slot 3: a computer player, CORE, colour 3" in gl, ""),
           ("a colour another seat has is refused", "refused: colour 0 is slot 0's" in hl and "colour 0, as its player asked" not in hl, ""),
           ("with everybody on one team, Start is refused with the reason in the messages", "menu: room: Everybody is on one team" in hl, ""),
           ("with the computer on another team, the match starts", "starting with the 1 who joined and 1 computer players" in hl, "")]
    hr, gr = c.records("host"), c.records("guest")
    t = rec_text(hr[0]) if hr else ""
    want = ["player0.team 1", "player1.controller human", "player1.side ARM", "player1.color 2", "player1.team 1", "player2.controller ai", "player2.color 3", "player2.team 2", "player3."]
    # the computer of lobby slot 3 is slot 2 of the match: the seats are numbered again for the players present, alike on every machine
    res.append(("the match's text carries the seats", all(w in t for w in want[:-1]) and want[-1] not in t, ", ".join(w for w in want[:-1] if w not in t)))
    res.append(("the match plays its 600 ticks on both", bool(hr and gr) and reached(hr[0], 600) and reached(gr[0], 600), ""))
    if hr and gr:
        a1, b1 = rec_lines(hr[0]), rec_lines(gr[0])
        n = min(len(a1), len(b1))
        res.append(("the two records are equal", n > 0 and a1[:n] == b1[:n] and rec_text(hr[0]) == rec_text(gr[0]), "%d and %d lines" % (len(a1), len(b1))))
        ok, line = replay(a, c, hr[0], "replay", 1)
        res.append(("the host's record replays headless as the guest", ok, line))
    else:
        res.append(("the two records are equal", False, "host %d, guest %d records" % (len(hr), len(gr))))
    return res


CASES = {"main": main_case, "room": room_case, "code": code_case, "nohost": nohost_case, "kick": kick_case, "build": build_case, "internet": internet_case,
         "hostleave": hostleave_case, "guestleave": guestleave_case, "computer": computer_case, "seats": seats_case}


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--playtest", required=True)
    ap.add_argument("--netplay", required=True)
    ap.add_argument("--game", required=True)
    ap.add_argument("--out", required=True)
    ap.add_argument("--cases", default=",".join(CASES))
    a = ap.parse_args()
    a.out = os.path.abspath(a.out)
    os.makedirs(a.out, exist_ok=True)
    res = []
    for name in a.cases.split(","):
        res += CASES[name](a)
    bad = 0
    for what, ok, detail in res:
        print("%s %-72s %s" % ("pass" if ok else "FAIL", what, detail), flush=True)
        bad += not ok
    print("%d checks, %d failed" % (len(res), bad))
    sys.exit(1 if bad else 0)


if __name__ == "__main__":
    main()
