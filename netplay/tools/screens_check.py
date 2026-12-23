#!/usr/bin/env python3
"""The in-game multiplayer screens (docs/multiplayer-implementation.md, section 9.8), run with no window.

Two processes of btm-playtest, each `--headless --realtime` with a script of mouse and key input, go through the game's own menus:
nobody types on a terminal and no option names a match. Every socket is on the loopback address: the host's code is made to hold
127.0.0.1 by the test knob `BTM_NET_TEST_ADVERTISE`, or by a fake STUN server on loopback in the case `internet`. A file stands for
the clipboard (`BTM_CLIPBOARD_FILE`): the host's copy of its code and the guest's paste go through it, and the user's clipboard is
not touched. The host plays the scenario `decided` in the place of the room's map (`BTM_NET_TEST_SCENARIO`), so that the match ends
at tick 1050 (decided at tick 900, then the countdown) and the score screen follows.

Cases and checks:

  * main: the host clicks MULTI, the first line, Select, types its name; the room opens; the invite code is in the file that stands
    for the clipboard. The guest clicks MULTI, the third line, Select, types its name, pastes with Ctrl+V and presses Enter; it
    joins, and its room shows both names. The host presses Start; both play; each gives an order; the guest's pause key pauses the
    match and the notice is on both; the match is decided; both see the score screen with the names; both press its button and are at
    the main menu; a second match is hosted and joined in the same two processes and is decided too. The records of each match are
    equal on both machines, hold an order of each slot, and the host's replays headless as the other player.
  * code: a mistyped code is refused on the spot with the reason; nothing is sent.
  * named: a guest whose name is already set (no name box after the code) is shown "Joining the game..." while the host does not
    answer: the wait box has its text, not an empty box tucked under Select Connection's list.
  * nohost: a code whose host has gone: the guest says the host does not answer.
  * kick: the host removes the guest from its room; the guest is told.
  * build: a guest of another build joins, and the host warns that it runs another build.
  * internet: the host hosts "over the internet", accepts the notice, learns its address from a fake STUN server on loopback, and a
    guest joins by that code.
  * hostexit, guestexit: the host (the guest) leaves a match by the options menu's Exit, to the main menu and to the desktop; a guest is
    told that the host ended the match, and a host left alone wins, though the exit menu had paused the match.
  * hostleave, guestleave: the host (the guest) leaves the room by Previous Menu; the other is told within 2 seconds ("The host
    closed the game.", "Bob left.").
  * computer: the host alone puts a computer player in an open seat, sets its colour, side and team, opens another seat and gives
    it back, and starts; the match's text has the computer player, the match plays 450 ticks (`BTM_NET_TEST_TICKS`) and its record
    replays headless.
  * seats: a guest sets its own colour, side and team and both rooms show them; a colour another seat has (asked for directly with
    the script's `act`, as the room never would) is refused; the host adds a computer player; with everybody on one team Start is
    refused with the reason in the messages; two allied people against the computer play 600 ticks with equal records, whose text
    carries the seats, and the host's replays headless as the guest.

  * found, unfound, gone, full, two: games on the local network (the test knob `BTM_NET_TEST_DISCOVER` puts the queries on
    loopback; no broadcast is sent): a LAN host is listed on a second process's Select Connection with its name, map and seats and
    is joined by selecting it (the name box after, which refuses a code pasted into it) and a match plays with equal records; a host
    over the internet is not listed; a host that leaves goes from the list within 2 s; a full or started game goes, and a game gone
    from the list is refused with a plain message; two hosts are both listed.
  * size: a match from the menus with the host at --size 1280x960 and the guest at 800x600: each is drawn at its size with the
    middle of the battle view drawn, and the records are equal.
  * portmap, upnp, portmap-refused, portmap-gone: a host over the internet asks a fake router on loopback (NAT-PMP, or UPnP) to
    forward its port: the code holds it, the room says the code is all a player needs, a guest joins with no reply code, the mapping
    is given back at the end; a refusing router leaves the old reply code way; a guest of a forwarded host that is gone is never
    shown a reply code.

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
CODE = re.compile(r"BTM-[0-9A-Z]{4}(-[0-9A-Z]{4}){4}")

# Where things are on the 640 by 480 menus.
MULTI = (185, 438)
ROWS = [(200, 106), (200, 121), (200, 136), (200, 151)]
SELECT = (533, 293)
YOUR_NAME = (533, 372)
START = (570, 452)
SEAT1 = (57, 99)
YES = (239, 183)
COMMANDER = (560, 103)
SCORE_MAIN_MENU = (520, 425)
EXIT = (62, 374)
EXIT_TO_MENU = (385, 190)
EXIT_GAME = (385, 221)
EXIT_YES = (312, 254)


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
    """From the main menu to the guest's room: MULTI, the third line, Select, Ctrl+V and Enter in the code box, then the first time
    the name box (it comes after the code box, so that the code is not pasted into it)."""
    s = click(f, MULTI) + click(f + 40, ROWS[2]) + click(f + 50, SELECT)
    if wait_ms:
        s += "%d wait ms %d\n" % (f + 60, wait_ms)
    s += "%d shot\n" % (f + 68) + paste(f + 70) + "%d shot\n" % (f + 78) + enter(f + 80)
    if name:
        s += "%d shot\n" % (f + 88) + typed(f + 90, name) + enter(f + 105)
    return s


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

    def start(self, who, script, frames, env=None, tick_ms=33, extra=()):
        d = os.path.join(self.dir, who)
        os.makedirs(d, exist_ok=True)
        path = os.path.join(d, "script.txt")
        with open(path, "w", newline="\n") as f:
            f.write(script)
        e = dict(os.environ)
        e["BTM_CLIPBOARD_FILE"] = self.clip
        e.update(env or {})
        cmd = [os.path.abspath(self.a.playtest), "--game", self.a.game, "--headless", "--realtime", "--frames", str(frames), "--tick-ms", str(tick_ms),
               "--script", path, "--shots", os.path.join(d, "shots"), "--net-out", os.path.join(d, "net")] + list(extra)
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
    # the first match: the host's room opens at about frame 150, Start when the guest is in; the match is decided at tick 900
    # and ends at 1050, about 35 seconds after it starts; the score screen's button at 1650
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
    over = "lockstep: the match is over after tick 1050"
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
        res.append(("match %d: the host's record replays headless as the other player" % (i + 1), ("%d sync hashes equal to the record's" % all_h) in line and r.returncode == 0, "exit %d, %s" % (r.returncode, line)))
    return res


def code_case(a):
    """A mistyped code: one character of a real code changed. Then a code of the widest characters: every one of its 43 must enter the
    box (a box too narrow would cut it, and the reason would be that it is not complete)."""
    res = []
    good = "BTM-8ZR0-000G-0281-081G-81EM"
    for name, text in (("code", good[:-1] + "D"), ("code-wide", "BTM-" + "-".join(["MWMW"] * 5))):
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


def png_rgb(path):
    """The rows of an 8-bit RGB PNG without interlacing, as the play-test writes its shots (no Pillow needed)."""
    import struct
    import zlib
    d = open(path, "rb").read()
    w, h, depth, kind, _, _, lace = struct.unpack(">IIBBBBB", d[16:29])
    if (depth, kind, lace) != (8, 2, 0):
        raise OSError("not an 8-bit RGB PNG without interlacing")
    idat, p = b"", 8
    while p < len(d):
        n, t = struct.unpack(">I4s", d[p:p + 8])
        if t == b"IDAT":
            idat += d[p + 8:p + 8 + n]
        p += 12 + n
    raw, stride, rows, prev = zlib.decompress(idat), w * 3, [], bytearray(w * 3)
    for y in range(h):
        f, row = raw[y * (stride + 1)], bytearray(raw[y * (stride + 1) + 1:(y + 1) * (stride + 1)])
        for i in range(stride):
            a = row[i - 3] if i >= 3 else 0
            b = prev[i]
            c = prev[i - 3] if i >= 3 else 0
            if f == 1:
                row[i] = (row[i] + a) & 255
            elif f == 2:
                row[i] = (row[i] + b) & 255
            elif f == 3:
                row[i] = (row[i] + (a + b) // 2) & 255
            elif f == 4:
                pa, pb, pc = abs(b - c), abs(a - c), abs(a + b - 2 * c)
                row[i] = (row[i] + (a if pa <= pb and pa <= pc else b if pb <= pc else c)) & 255
        rows.append(row)
        prev = row
    return w, h, rows


def box_text_lit(path):
    """Whether a screenshot has text in the middle of the screen, where a message box's lines are: bright pixels between Select
    Connection's list and the bottom, left of a message box's buttons."""
    try:
        _, _, rows = png_rgb(path)
    except OSError as e:
        return False, str(e)
    lit = sum(1 for y in range(150, 330) for x in range(140, 410) if min(rows[y][x * 3:x * 3 + 3]) > 180)
    return lit >= 40, "%d bright pixels" % lit


def named_case(a):
    """The name set first by Your Name, then the code: the wait box opens straight from the code box. The host is gone, so the box
    stays (the reply code comes after 5 seconds); its shot is a second after Enter."""
    c = Case(a, "named")
    env = {"BTM_NET_TEST_ADVERTISE": LOOP}
    c.start("host", host_session(60, "Alice") + "2000 shot\n", 2100, env)
    code = c.wait_code()
    c.procs["host"].kill()
    c.procs["host"].wait()
    del c.procs["host"]
    st = FakeStun()
    st.start()
    g = click(60, MULTI) + click(100, YOUR_NAME) + typed(120, "Bob") + enter(130)
    g += click(150, ROWS[2]) + click(160, SELECT) + paste(180) + enter(190) + "220 shot\n"
    c.start("guest", g, 240, dict(env, BTM_NET_STUN="%s:%d" % (LOOP, st.port)))
    codes = c.finish()
    st.stop = True
    ok, detail = box_text_lit(os.path.join(c.dir, "guest", "shots", "frame-00220.png"))
    return [("a guest with a name joins straight from the code box", code is not None and codes["guest"] == 0, "exit %s" % codes["guest"]),
            ("and its wait box has its text", ok, detail)]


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


def exit_match(a, who, item):
    """`who` leaves a match the menus started by the options menu's Exit, then `item` ("menu" or "game") and Yes."""
    c = Case(a, "exit%s-%s" % (item, who))
    env = {"BTM_NET_TEST_ADVERTISE": LOOP, "BTM_NET_TEST_SCENARIO": os.path.join(SCEN, "decided.txt")}
    other = "guest" if who == "host" else "host"
    s = {"host": "55 shot\n" + host_session(60, "Alice") + "170 wait seats 2\n175 wait ms 1500\n" + click(210, START) + "230 wait started\n",
         "guest": "55 shot\n" + guest_session(60, "Bob") + "180 wait phase 2\n185 wait ms 500\n230 wait started\n"}
    # F2 opens the options menu, which pauses the match
    s[who] += "500 key down 113\n502 key up 113\n" + click(510, EXIT) + click(520, EXIT_TO_MENU if item == "menu" else EXIT_GAME) + click(532, EXIT_YES) + "700 shot\n"
    s[other] += "700 shot\n"
    c.start("host", s["host"], 720, env)
    c.wait_code()
    c.start("guest", s["guest"], 720, env)
    codes = c.finish()
    mine, theirs = c.log(who), c.log(other)
    left = codes[who] == 0 and "lockstep: the player left the match" in mine and "menu: failed" not in mine
    if item == "menu":
        def shot(f):
            try:
                return png_rgb(os.path.join(c.dir, who, "shots", "frame-%05d.png" % f))
            except OSError:
                return None
        res = [("%s: Exit to Menu leaves the match for the main menu" % who, left and shot(700) is not None and shot(700) == shot(55), "exit %s" % codes[who])]
    else:
        res = [("%s: Exit Game leaves the match and ends the program" % who, left and not c.shot(who, 700), "exit %s" % codes[who])]
    if who == "host":
        told = [l for l in theirs.splitlines() if l.startswith("menu: failed: ")]
        res.append(("and the guest is told", told == ["menu: failed: The host ended the match."], " / ".join(told)))
    else:
        # nobody else is left, so the match goes on just to its end
        res.append(("and the pause ends with it: the host wins", "the player who paused it is gone" in theirs and "lockstep: the match is over after tick" in theirs, ""))
    return res


def hostexit_case(a):
    return exit_match(a, "host", "menu") + exit_match(a, "host", "game")


def guestexit_case(a):
    return exit_match(a, "guest", "menu") + exit_match(a, "guest", "game")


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
    return ("%d sync hashes equal to the record's" % n) in line and r.returncode == 0 and n > 0, "exit %d, %s" % (r.returncode, line)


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


class FakeNatPmp(threading.Thread):
    """A NAT-PMP gateway (RFC 6886) on loopback: its outside address is 127.0.0.1, and it maps a port to the same port (or refuses,
    result 2, when `refuse`). It keeps what it was asked: (internal port, external port, lifetime) of each mapping request."""

    def __init__(self, refuse=False):
        super().__init__(daemon=True)
        self.sock = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
        self.sock.bind((LOOP, 0))
        self.sock.settimeout(0.05)
        self.port = self.sock.getsockname()[1]
        self.refuse, self.stop, self.maps, self.addr_asked = refuse, False, [], 0

    def run(self):
        while not self.stop:
            try:
                d, src = self.sock.recvfrom(64)
            except (socket.timeout, ConnectionResetError):
                continue
            code = (2 if self.refuse else 0).to_bytes(2, "big")
            epoch = (1000).to_bytes(4, "big")
            if d == b"\x00\x00":
                self.addr_asked += 1
                self.sock.sendto(b"\x00\x80" + code + epoch + socket.inet_aton(LOOP), src)
            elif len(d) == 12 and d[:2] == b"\x00\x01":
                internal, external, life = int.from_bytes(d[4:6], "big"), int.from_bytes(d[6:8], "big"), int.from_bytes(d[8:12], "big")
                self.maps.append((internal, external, life))
                given = internal if life else 0
                self.sock.sendto(b"\x00\x81" + code + epoch + d[4:6] + given.to_bytes(2, "big") + life.to_bytes(4, "big"), src)


class FakeUpnp(threading.Thread):
    """A UPnP Internet Gateway Device on loopback: it answers an SSDP search (sent to it, as the test knob says, in the place of the
    multicast address) with the address of its description, serves the description, and takes the SOAP actions GetExternalIPAddress
    (127.0.0.1), AddPortMapping and DeletePortMapping, which it keeps."""

    def __init__(self):
        super().__init__(daemon=True)
        import http.server
        fake = self
        self.actions, self.searches, self.stop = [], 0, False

        class H(http.server.BaseHTTPRequestHandler):
            def log_message(self, *a):
                pass

            def reply(self, code, body):
                b = body.encode()
                self.send_response(code)
                self.send_header("Content-Type", "text/xml")
                self.send_header("Content-Length", str(len(b)))
                self.end_headers()
                self.wfile.write(b)

            def do_GET(self):
                self.reply(200, '<?xml version="1.0"?><root><device><serviceList><service><serviceType>urn:schemas-upnp-org:service:WANIPConnection:1'
                                '</serviceType><controlURL>/ctl</controlURL></service></serviceList></device></root>')

            def do_POST(self):
                n = int(self.headers.get("Content-Length", "0"))
                body = self.rfile.read(n).decode("utf-8", "replace")
                action = self.headers.get("SOAPACTION", "").strip('"').split("#")[-1]
                port = re.search(r"<NewExternalPort>(\d+)<", body)
                fake.actions.append((action, int(port.group(1)) if port else None))
                if action == "GetExternalIPAddress":
                    self.reply(200, "<s:Envelope><s:Body><u:GetExternalIPAddressResponse><NewExternalIPAddress>127.0.0.1</NewExternalIPAddress>"
                                    "</u:GetExternalIPAddressResponse></s:Body></s:Envelope>")
                else:
                    self.reply(200, "<s:Envelope><s:Body><u:%sResponse/></s:Body></s:Envelope>" % action)

        self.http = http.server.ThreadingHTTPServer((LOOP, 0), H)
        self.http_port = self.http.server_address[1]
        threading.Thread(target=self.http.serve_forever, daemon=True).start()
        self.sock = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
        self.sock.bind((LOOP, 0))
        self.sock.settimeout(0.05)
        self.port = self.sock.getsockname()[1]

    def run(self):
        while not self.stop:
            try:
                d, src = self.sock.recvfrom(2048)
            except (socket.timeout, ConnectionResetError):
                continue
            if d.startswith(b"M-SEARCH"):
                self.searches += 1
                self.sock.sendto(("HTTP/1.1 200 OK\r\nST: urn:schemas-upnp-org:device:InternetGatewayDevice:1\r\nLOCATION: http://%s:%d/desc.xml\r\n\r\n" % (LOOP, self.http_port)).encode(), src)

    def close(self):
        self.stop = True
        self.http.shutdown()


def internet_host(f=60):
    """The host's script to its room over the internet: the second line, Select, the name, the notice's OK."""
    return click(f, MULTI) + click(f + 40, ROWS[1]) + click(f + 50, SELECT) + typed(f + 70, "Alice") + enter(f + 80) + enter(f + 110) + "%d wait phase 2\n" % (f + 120)


def portmap_case(a, way="natpmp"):
    """A host over the internet whose router forwards its port (a fake NAT-PMP gateway, or a fake UPnP device, on loopback): the code
    holds the forwarded port and says so, the room says that the code is all a player needs, a guest joins with the code alone and is
    never shown a reply code, and the mapping is given back when the host leaves."""
    c = Case(a, "portmap-" + way)
    st = FakeStun()
    st.start()
    gw = FakeNatPmp() if way == "natpmp" else FakeUpnp()
    gw.start()
    env = {"BTM_NET_STUN": "%s:%d" % (LOOP, st.port), ("BTM_NET_TEST_GATEWAY" if way == "natpmp" else "BTM_NET_TEST_UPNP"): "%s:%d" % (LOOP, gw.port)}
    h = internet_host() + "185 wait seats 2\n190 wait ms 1000\n200 shot\n" + click(220, PREVMENU) + "240 wait ms 500\n250 shot\n"
    c.start("host", h, 270, env)
    code = c.wait_code()
    c.start("guest", guest_session(60, "Bob") + "180 wait phase 2\n200 shot\n", 220, env)
    codes = c.finish()
    st.stop = True
    hl, gl = c.log("host"), c.log("guest")
    if way == "natpmp":
        gw.stop = True
        made = [m for m in gw.maps if m[2] > 0]
        deleted = any(m[2] == 0 for m in gw.maps)
    else:
        gw.close()
        made = [x for x in gw.actions if x[0] == "AddPortMapping"]
        deleted = any(x[0] == "DeletePortMapping" for x in gw.actions)
    name = "NAT-PMP" if way == "natpmp" else "UPnP"
    return [("%s: the router forwards the host's port, and the code says so" % name, code is not None and bool(made) and ("(%s, for" % name) in hl and "the code is all a player needs" in hl, "exit %s" % codes),
            ("%s: the room says the code is all a player needs" % name, "menu: room: Your router opened the port: the code is all a player needs." in hl, ""),
            ("%s: a guest joins with the code alone, and no reply code is made" % name, 'slot 1 joined as "Bob"' in hl and "reply code" not in gl, ""),
            ("%s: the mapping is given back when the host leaves" % name, deleted and "the forwarded port was given back" in hl, "")]


def portmap_natpmp_case(a):
    return portmap_case(a, "natpmp")


def portmap_upnp_case(a):
    return portmap_case(a, "upnp")


def portmap_refused_case(a):
    """The router refuses to forward the port: the room says so, and the old way stays: a guest whose hellos get no answer is given a
    reply code (its host is ended, as in the case nohost)."""
    c = Case(a, "portmap-refused")
    st = FakeStun()
    st.start()
    gw = FakeNatPmp(refuse=True)
    gw.start()
    env = {"BTM_NET_STUN": "%s:%d" % (LOOP, st.port), "BTM_NET_TEST_GATEWAY": "%s:%d" % (LOOP, gw.port)}
    c.start("host", internet_host() + "200 wait ms 1500\n210 shot\n2000 shot\n", 2100, env)
    code = c.wait_code()
    time.sleep(3)
    c.procs["host"].kill()
    c.procs["host"].wait()
    del c.procs["host"]
    c.start("guest", guest_session(60, "Bob") + "400 shot\n", 420, env)
    codes = c.finish()
    st.stop = gw.stop = True
    hl, gl = c.log("host"), c.log("guest")
    return [("a router that refuses: the room says the port is not open", code is not None and "menu: room: Your router did not open the port." in hl and "the gateway refused (result 2)" in hl, ""),
            ("and a guest that gets no answer is given a reply code, as before", "the reply code, for the host to paste" in gl, "exit %s" % codes)]


def portmap_gone_case(a):
    """A host whose router forwards its port, gone before the guest joins: the guest keeps trying and says the host does not answer;
    it asks no server and shows no reply code."""
    c = Case(a, "portmap-gone")
    st = FakeStun()
    st.start()
    gw = FakeNatPmp()
    gw.start()
    env = {"BTM_NET_STUN": "%s:%d" % (LOOP, st.port), "BTM_NET_TEST_GATEWAY": "%s:%d" % (LOOP, gw.port)}
    c.start("host", internet_host() + "2000 shot\n", 2100, env)
    code = c.wait_code()
    time.sleep(2)
    c.procs["host"].kill()
    c.procs["host"].wait()
    del c.procs["host"]
    asked = st.asked
    c.start("guest", guest_session(60, "Bob") + "1300 shot\n", 1320, env)
    codes = c.finish()
    st.stop = gw.stop = True
    gl = c.log("guest")
    return [("a guest of a host whose router forwards the port is never given a reply code", code is not None and "reply code" not in gl and st.asked == asked and "menu: failed: The host does not answer." in gl, "exit %s" % codes)]


def view_drawn(path, size):
    """Whether a screenshot is `size` and the middle of its battle view is drawn (most of a 40 by 40 square not black)."""
    try:
        from PIL import Image
        im = Image.open(path).convert("RGB")
    except (ImportError, OSError) as e:
        return False, str(e)
    if im.size != tuple(size):
        return False, "%dx%d" % im.size
    w, h = size
    cx, cy = 128 + (w - 128) // 2, 32 + (h - 64) // 2
    px = [im.getpixel((x, y)) for x in range(cx - 20, cx + 20) for y in range(cy - 20, cy + 20)]
    lit = sum(1 for p in px if sum(p) > 30)
    return lit > len(px) // 2, "%dx%d, %d of %d pixels at the middle drawn" % (w, h, lit, len(px))


def size_case(a):
    """A match from the menus at two sizes: the host at --size 1280x960, the guest at 800x600. Each draws the match at its size with
    the commander in the middle of the battle view; the menus are at 640 by 480 before and after; the records are equal."""
    c = Case(a, "size")
    env = {"BTM_NET_TEST_ADVERTISE": LOOP, "BTM_NET_TEST_TICKS": "300"}
    sizes = {"host": (1280, 960), "guest": (800, 600)}
    h = host_session(60, "Alice") + "170 wait seats 2\n175 wait ms 1500\n" + click(190, START) + "200 wait started\n420 shot\n"
    g = guest_session(60, "Bob") + "180 wait phase 2\n190 shot\n200 wait started\n420 shot\n"
    c.start("host", h, 440, env, extra=["--size", "1280x960"])
    c.wait_code()
    c.start("guest", g, 440, env, extra=["--size", "800x600"])
    codes = c.finish()
    res = [("both end without an error", codes == {"host": 0, "guest": 0}, str(codes))]
    for k in ("host", "guest"):
        ok, detail = view_drawn(os.path.join(c.dir, k, "shots", "frame-00420.png"), sizes[k])
        res.append(("the %s's match from the menus is drawn at its --size %dx%d" % ((k,) + sizes[k]), ok, detail))
    try:
        from PIL import Image
        menu = Image.open(os.path.join(c.dir, "guest", "shots", "frame-00190.png")).size
    except (ImportError, OSError):
        menu = None
    res.append(("the room before it is at 640 by 480", menu == (640, 480), str(menu)))
    hr, gr = c.records("host"), c.records("guest")
    if hr and gr:
        a1, b1 = rec_lines(hr[0]), rec_lines(gr[0])
        n = min(len(a1), len(b1))
        res.append(("players at two sizes stay in step: equal records", n > 0 and a1[:n] == b1[:n] and reached(hr[0], 150) and reached(gr[0], 150), "%d and %d lines" % (len(a1), len(b1))))
    else:
        res.append(("players at two sizes stay in step: equal records", False, "no records"))
    return res


REAL_DISCOVER_PORT = 40917


def knob_port():
    """A free loopback port for the test knob `BTM_NET_TEST_DISCOVER`, never the real port of the discovery."""
    while True:
        p = free_port()
        if p != REAL_DISCOVER_PORT:
            return p


def found_case(a):
    """A host on the local network is found by a second process on Select Connection (by the test knob, on loopback); the guest
    selects it, its name box follows, a code pasted into the name box is refused there, and the guest joins with a name; a match of
    the two plays with equal records."""
    c = Case(a, "found")
    port = knob_port()
    knob = "%s:%d" % (LOOP, port)
    env = {"BTM_NET_TEST_ADVERTISE": LOOP, "BTM_NET_TEST_TICKS": "450", "BTM_NET_TEST_DISCOVER": knob}
    h = host_session(60, "Alice") + "160 shot\n170 wait seats 2\n175 wait ms 1500\n180 shot\n" + click(190, START) + "200 wait started\n700 shot\n"
    # the guest: MULTI, the list has the game (its fourth row), Select; the name box: the code from the clipboard is refused, the
    # box is emptied by it and the name typed
    g = click(60, MULTI) + "100 wait found 1\n105 wait ms 300\n110 shot\n" + click(115, ROWS[3]) + "125 shot\n" + click(130, SELECT)
    g += "145 shot\n" + paste(150) + enter(160) + "170 shot\n" + enter(180)
    g += typed(200, "Bob") + enter(215) + "270 wait phase 2\n275 wait ms 500\n280 shot\n300 wait started\n700 shot\n"
    c.start("host", h, 720, env)
    c.wait_code()
    c.start("guest", g, 720, env)
    codes = c.finish()
    hl, gl = c.log("host"), c.log("guest")
    res = [("both end without an error", codes == {"host": 0, "guest": 0}, str(codes)),
           ("a LAN host answers on the knob's address, not the real port", ("on UDP %s" % knob) in hl, ""),
           ("the guest's Select Connection lists Alice's game with the map and the seats", "menu: found Alice's game (Painted Desert, 1/4)" in gl, ""),
           ("a code pasted into the name box is refused there", "menu: a code in the name box is refused" in gl, ""),
           ("selecting the game joins it, with the name typed after", "menu: joining a game of the list" in gl and 'slot 1 joined as "Bob"' in hl, "")]
    hr, gr = c.records("host"), c.records("guest")
    if hr and gr:
        a1, b1 = rec_lines(hr[0]), rec_lines(gr[0])
        n = min(len(a1), len(b1))
        res.append(("the match of the two plays, with equal records", reached(hr[0], 450) and reached(gr[0], 450) and a1[:n] == b1[:n] and n > 0, "%d and %d lines" % (len(a1), len(b1))))
    else:
        res.append(("the match of the two plays, with equal records", False, "host %d, guest %d records" % (len(hr), len(gr))))
    return res


def unfound_case(a):
    """A host over the internet does not answer: a second process looking on the same knob address finds nothing."""
    c = Case(a, "unfound")
    st = FakeStun()
    st.start()
    knob = "%s:%d" % (LOOP, knob_port())
    env = {"BTM_NET_STUN": "%s:%d" % (LOOP, st.port), "BTM_NET_TEST_DISCOVER": knob}
    h = click(60, MULTI) + click(100, ROWS[1]) + click(110, SELECT) + typed(130, "Alice") + enter(140) + enter(170) + "180 wait phase 2\n400 shot\n"
    c.start("host", h, 420, env)
    code = c.wait_code()
    c.start("guest", click(60, MULTI) + "100 wait ms 5000\n110 shot\n", 130, env)
    codes = c.finish()
    st.stop = True
    hl, gl = c.log("host"), c.log("guest")
    return [("a host over the internet does not listen for queries", code is not None and "answering queries" not in hl, "exit %s" % codes),
            ("and a guest looking for 5 seconds finds nothing", "menu: found" not in gl and codes.get("guest") == 0, "")]


def gone_case(a):
    """A host that leaves its room is off the guest's list at once (it tells those who asked lately)."""
    c = Case(a, "gone")
    knob = "%s:%d" % (LOOP, knob_port())
    env = {"BTM_NET_TEST_ADVERTISE": LOOP, "BTM_NET_TEST_DISCOVER": knob}
    h = host_session(60, "Alice") + "170 wait ms 6000\n" + click(180, PREVMENU) + "200 shot\n"
    g = click(60, MULTI) + "100 wait found 1\n105 shot\n110 wait found 0\n115 wait ms 300\n120 shot\n"
    left = ("host", "menu: left the session")
    off = ("guest", "is off the list")
    w = Watch(c, [left, off])
    w.start()
    c.start("host", h, 220, env)
    c.wait_code()
    c.start("guest", g, 140, env)
    codes = c.finish()
    w.stop = True
    dt = w.between(left, off)
    gl = c.log("guest")
    return [("a host that left is off the list within 2 seconds", "menu: found Alice's game" in gl and dt is not None and dt < 2,
             "%s s, exit %s" % ("%.2f" % dt if dt is not None else "never", codes))]


def full_case(a):
    """A game whose seats are all taken is off the list, back when a seat opens, and off when it starts; a game no longer on the
    list cannot be joined through it, with a plain message."""
    c = Case(a, "full")
    knob = "%s:%d" % (LOOP, knob_port())
    env = {"BTM_NET_TEST_ADVERTISE": LOOP, "BTM_NET_TEST_DISCOVER": knob, "BTM_NET_TEST_TICKS": "150"}
    h = host_session(60, "Alice") + "170 wait ms 3000\n" + click(180, seat_xy(1, 0)) + "185 wait computers 1\n" + click(190, seat_xy(2, 0)) + "195 wait computers 2\n"
    h += click(200, seat_xy(3, 0)) + "205 wait computers 3\n210 wait ms 3000\n" + click(215, seat_xy(3, 0)) + "225 wait ms 3000\n" + click(230, START) + "240 wait started\n400 shot\n"
    g = click(60, MULTI) + "100 wait found 1\n110 wait found 0\n120 wait found 1\n130 wait found 0\n140 act 19 1 0\n150 wait ms 500\n160 shot\n"
    c.start("host", h, 420, env)
    c.wait_code()
    c.start("guest", g, 180, env)
    codes = c.finish()
    gl = c.log("guest")
    return [("a full game is off the list, and back when a seat opens", "(Painted Desert, 3/4)" in gl and gl.count("it is full, has begun or was closed") >= 1 and gl.count("menu: found Alice's game") >= 2, "exit %s" % codes),
            ("a game that began is off the list", gl.count("it is full, has begun or was closed") >= 2, ""),
            ("a game gone from the list is refused with a plain message", "menu: the game of the list is gone: That game is no longer on the network." in gl and "act: 19 1 0: refused" in gl, "")]


def two_case(a):
    """Two hosts on the local network are both listed, in the order they were found."""
    c = Case(a, "two")
    p1, p2 = knob_port(), knob_port()
    while p2 == p1:
        p2 = knob_port()
    k1, k2 = "%s:%d" % (LOOP, p1), "%s:%d" % (LOOP, p2)
    base = {"BTM_NET_TEST_ADVERTISE": LOOP}
    c.start("host", host_session(60, "Alice") + "500 shot\n", 520, dict(base, BTM_NET_TEST_DISCOVER=k1))
    c.wait_code()
    c.start("host2", host_session(60, "Carol") + "500 shot\n", 520, dict(base, BTM_NET_TEST_DISCOVER=k2))
    time.sleep(3)
    c.start("guest", click(60, MULTI) + "100 wait found 2\n105 wait ms 2500\n110 shot\n", 130, dict(base, BTM_NET_TEST_DISCOVER=k1 + "," + k2))
    codes = c.finish()
    gl = c.log("guest")
    return [("two hosts are both listed", "menu: found Alice's game" in gl and "menu: found Carol's game" in gl and "wait: gave up" not in gl, "exit %s" % codes)]


CASES = {"main": main_case, "room": room_case, "code": code_case, "named": named_case, "nohost": nohost_case, "kick": kick_case, "hostexit": hostexit_case, "guestexit": guestexit_case, "build": build_case, "internet": internet_case,
         "hostleave": hostleave_case, "guestleave": guestleave_case, "computer": computer_case, "seats": seats_case,
         "found": found_case, "unfound": unfound_case, "gone": gone_case, "full": full_case, "two": two_case, "size": size_case,
         "portmap": portmap_natpmp_case, "upnp": portmap_upnp_case, "portmap-refused": portmap_refused_case, "portmap-gone": portmap_gone_case}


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
