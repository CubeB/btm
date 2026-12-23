#!/usr/bin/env python3
"""The windowed loop of a match between people (docs/multiplayer-implementation.md, 3.3), run with no window.

Two processes of btm-playtest on 127.0.0.1, one `--host`, one `--join` with the host's invite code, each `--headless` with the
presentation module loaded and a script of mouse input: each player selects its commander and orders it to move. Checked:

  * both run their frames and end without an error;
  * each player's order travelled: the host's record holds a command of each slot;
  * the guest presses the pause key twice: the host says the match is paused, and then that it goes on; both windows are told to
    show "paused by a player" (with no window it is a line `status: ...` on the standard output), and the second press clears it;
  * while the guest has the match paused, both screens have the pause picture, and no longer once either player lets it go on;
  * the two records (every delivered command, every sync hash) are equal as far as both go (a peer stops when its frames are done,
    so one record is a little longer);
  * the host's record replays in the headless core, with no presentation module, as the other player, with every sync hash equal.
    So the windowed loop computes the match the headless loop computes.
  * the scenario `decided`: both end at the same tick, when the countdown after the decision is over, and the match both played
    names the players (`--name Alice` on the host, `--name Bob` on the guest). That the two names are in the score table of the
    end's screen was looked at by hand, in the screenshot each writes (`end/host/shots/frame-00900.png`,
    `end/guest/shots/frame-00900.png`); this check holds that the names are in the match's text both machines used.
  * a host that lost and closes its window, or is killed, during that countdown: the guest's match ends as won, not as one the
    host closed;
  * a match decided shortly before the scenario's last tick ends at that tick.
  * two sizes: the host at `--size 1280x960`, the guest at `800x600`. Each screenshot has its own size and the middle of the battle
    view is drawn (a match between people once ignored the size: drawn at 640 by 480 with the camera placed for the size asked), and
    the two records are equal (the size is no part of what the machines must agree on).

The host is given `--auto-start`: it starts the match when the guest has joined, with nobody at its terminal.

Every socket is on the loopback address.

    playtest_check.py --playtest btm-playtest.exe --netplay btm-netplay.exe --game TA_DIR --out DIR

Exit status 0 when every check passes.
"""
import argparse
import os
import re
import socket
import subprocess
import sys
import time

HERE = os.path.dirname(os.path.abspath(__file__))
SCEN = os.path.join(HERE, "..", "scenarios")

# the commander starts at the middle of the view: select it, then order it to a place (a right click, then a left click, so that
# either setting of the interface gives an order)
SCRIPT = """900 mouse move 385 232
902 mouse left down 385 232
904 mouse left up 385 232
940 mouse move 300 330
942 mouse right down 300 330
944 mouse right up 300 330
1000 mouse move 385 232
1002 mouse left down 385 232
1004 mouse left up 385 232
1020 mouse move 480 300
1022 mouse left down 480 300
1024 mouse left up 480 300
1400 shot
"""


def end_case(a, out):
    """The scenario `decided`: every unit of player 1 is destroyed at tick 900. Both windows must end the match at
    tick 1050, after the countdown, and stay up with the end's screen; the winner's record must hold the same last hash as the
    loser's. The frames are paced as in a window: unpaced, a fast machine runs out of them before the match is decided."""
    out = os.path.join(out, "end")
    os.makedirs(out, exist_ok=True)
    script = os.path.join(out, "script.txt")
    with open(script, "w", newline="\n") as f:
        f.write("900 shot\n")
    s = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
    s.bind(("127.0.0.1", 0))
    port = s.getsockname()[1]
    s.close()
    common = [os.path.abspath(a.playtest), "--game", a.game, "--headless", "--realtime", "--frames", "930", "--tick-ms", "5", "--script", script]
    dirs = {k: os.path.join(out, k) for k in ("host", "guest")}
    for d in dirs.values():
        os.makedirs(d, exist_ok=True)
    logs = {k: open(os.path.join(dirs[k], "log.txt"), "w") for k in dirs}
    host = subprocess.Popen(common + ["--shots", os.path.join(dirs["host"], "shots"), "--net-out", dirs["host"], "--host", "--scenario", os.path.join(SCEN, "decided.txt"),
                                      "--advertise", "127.0.0.1", "--port", str(port), "--auto-start", "--name", "Alice"], stdout=logs["host"], stderr=subprocess.STDOUT, cwd=out)
    code = None
    for _ in range(200):
        try:
            code = open(os.path.join(dirs["host"], "invite.txt")).read().strip()
            if code:
                break
        except OSError:
            pass
        time.sleep(0.05)
    guest = subprocess.Popen(common + ["--shots", os.path.join(dirs["guest"], "shots"), "--net-out", dirs["guest"], "--join", code or "none", "--name", "Bob"], stdout=logs["guest"], stderr=subprocess.STDOUT, cwd=out)
    codes = {}
    for k, p in (("host", host), ("guest", guest)):
        try:
            codes[k] = p.wait(timeout=600)
        except subprocess.TimeoutExpired:
            p.kill()
            codes[k] = "timeout"
    res = []
    want = "lockstep: the match is over after tick 1050; still in: slot 0"
    last = {}
    for k in dirs:
        lines = [l.strip() for l in open(os.path.join(dirs[k], "log.txt")) if l.startswith("lockstep")]
        last[k] = lines[-1] if lines else "(no line)"
    res.append(("a decided match ends on both at the same tick, after the countdown", all(codes[k] == 0 and last[k].startswith(want) for k in dirs), "%s / %s" % (last["host"], last["guest"])))
    shots = [os.path.exists(os.path.join(dirs[k], "shots", "frame-00900.png")) for k in dirs]
    res.append(("and each window stays up after it, with the end's screen", all(shots), ""))
    ends = []
    for k in dirs:
        try:
            ends.append([l for l in open(open(os.path.join(dirs[k], "record.txt")).read().strip()) if l.startswith("h ")][-1].strip())
        except (OSError, IndexError):
            ends.append(None)
    res.append(("with the same last hash, of that tick", ends[0] is not None and ends[0] == ends[1] and ends[0].startswith("h 1050 "), str(ends[0])))
    texts = [scenario_of(dirs[k]) for k in dirs]
    res.append(("both played a match that names the players Alice and Bob", texts[0] == texts[1] and "player0.name Alice" in texts[0] and "player1.name Bob" in texts[0], ""))
    return res


def view_centre_drawn(path, size):
    """Whether a screenshot is `size` (w, h) and the middle of its battle view (what the side panel, 128 wide, and the two bars, 32
    high, leave) is drawn: most pixels of a 40 by 40 square there are not black."""
    try:
        from PIL import Image
    except ImportError:
        return None, "no PIL"
    try:
        im = Image.open(path).convert("RGB")
    except OSError:
        return False, "no screenshot"
    if im.size != tuple(size):
        return False, "%dx%d" % im.size
    w, h = size
    cx, cy = 128 + (w - 128) // 2, 32 + (h - 64) // 2
    px = [im.getpixel((x, y)) for x in range(cx - 20, cx + 20) for y in range(cy - 20, cy + 20)]
    lit = sum(1 for p in px if sum(p) > 30)
    return lit > len(px) // 2, "%dx%d, %d of %d pixels at the middle drawn" % (w, h, lit, len(px))


def size_case(a, out):
    """The host and the guest at different sizes (--size 1280x960 and 800x600): each draws the match at its own size, with the
    terrain in the middle of the battle view (the commander starts there), and the two stay in step: their records are equal."""
    out = os.path.join(out, "size")
    os.makedirs(out, exist_ok=True)
    script = os.path.join(out, "script.txt")
    with open(script, "w", newline="\n") as f:
        f.write("700 shot\n")
    s = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
    s.bind(("127.0.0.1", 0))
    port = s.getsockname()[1]
    s.close()
    sizes = {"host": (1280, 960), "guest": (800, 600)}
    common = [os.path.abspath(a.playtest), "--game", a.game, "--headless", "--frames", "8000", "--tick-ms", "10", "--script", script]
    dirs = {k: os.path.join(out, k) for k in ("host", "guest")}
    for d in dirs.values():
        os.makedirs(d, exist_ok=True)
    logs = {k: open(os.path.join(dirs[k], "log.txt"), "w") for k in dirs}
    sz = lambda k: ["--size", "%dx%d" % sizes[k]]
    host = subprocess.Popen(common + sz("host") + ["--shots", os.path.join(dirs["host"], "shots"), "--net-out", dirs["host"], "--host", "--scenario", os.path.join(SCEN, "ai.txt"),
                                                    "--advertise", "127.0.0.1", "--port", str(port), "--auto-start"], stdout=logs["host"], stderr=subprocess.STDOUT, cwd=out)
    code = None
    for _ in range(200):
        try:
            code = open(os.path.join(dirs["host"], "invite.txt")).read().strip()
            if code:
                break
        except OSError:
            pass
        time.sleep(0.05)
    guest = subprocess.Popen(common + sz("guest") + ["--shots", os.path.join(dirs["guest"], "shots"), "--net-out", dirs["guest"], "--join", code or "none"], stdout=logs["guest"], stderr=subprocess.STDOUT, cwd=out)
    codes = {}
    for k, p in (("host", host), ("guest", guest)):
        try:
            codes[k] = p.wait(timeout=600)
        except subprocess.TimeoutExpired:
            p.kill()
            codes[k] = "timeout"
    res = []
    for k in dirs:
        ok, detail = view_centre_drawn(os.path.join(dirs[k], "shots", "frame-00700.png"), sizes[k])
        res.append(("at --size %dx%d the %s draws its match at that size" % (sizes[k] + (k,)), bool(ok) and codes[k] == 0, "%s, exit %s" % (detail, codes[k])))
    recs = {}
    for k in dirs:
        try:
            recs[k] = [l for l in open(open(os.path.join(dirs[k], "record.txt")).read().strip()) if l[:2] in ("c ", "h ")]
        except OSError:
            recs[k] = []
    n = min(len(recs["host"]), len(recs["guest"]))
    hashes = sum(1 for l in recs["host"][:n] if l[0] == "h")
    res.append(("players at two sizes stay in step: equal records", n > 0 and recs["host"][:n] == recs["guest"][:n] and hashes >= 5, "%d lines, %d sync hashes" % (n, hashes)))
    return res


def quick_pair(a, out, name, ticks, console, tick_ms, frames):
    """Starts a host and a guest, each a btm-playtest whose frames are paced as in a window, on `decided` with another last tick and
    another console line. `frames` is by "host" and "guest". Returns the directories and the processes."""
    out = os.path.join(out, name)
    dirs = {k: os.path.join(out, k) for k in ("host", "guest")}
    for d in dirs.values():
        os.makedirs(d, exist_ok=True)
    scenario = os.path.join(out, "scenario.txt")
    with open(os.path.join(SCEN, "decided.txt")) as f:
        text = f.read()
    with open(scenario, "w", newline="\n") as f:
        f.write(text.replace("ticks 3000", "ticks %d" % ticks).replace("console 900 +kill 1", console))
    s = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
    s.bind(("127.0.0.1", 0))
    port = s.getsockname()[1]
    s.close()
    how = {"host": ["--host", "--scenario", scenario, "--advertise", "127.0.0.1", "--port", str(port), "--auto-start"], "guest": ["--join", "127.0.0.1:%d" % port]}
    procs = {}
    for k in ("host", "guest"):
        cmd = [os.path.abspath(a.playtest), "--game", a.game, "--headless", "--realtime", "--frames", str(frames[k]), "--tick-ms", str(tick_ms), "--net-out", dirs[k], "--secret", "0123456789"]
        with open(os.path.join(dirs[k], "log.txt"), "w") as log:
            procs[k] = subprocess.Popen(cmd + how[k], stdout=log, stderr=subprocess.STDOUT, stdin=subprocess.DEVNULL, cwd=out)
        time.sleep(0.5)
    return dirs, procs


def finish(p):
    try:
        return p.wait(timeout=300)
    except subprocess.TimeoutExpired:
        p.kill()
        return "timeout"


def lines_of(d, start):
    with open(os.path.join(d, "log.txt")) as f:
        return [l.strip() for l in f if l.startswith(start)] or ["(no line)"]


def hashed(d):
    """The ticks a peer's record holds a sync hash of."""
    try:
        with open(os.path.join(d, "record.txt")) as f:
            path = f.read().strip()
        with open(path) as f:
            return [int(l.split()[1]) for l in f if l.startswith("h ")]
    except (OSError, IndexError):
        return []


def loser_goes_case(a, out):
    """The host's units are all destroyed at tick 30, so the match would end at tick 180, and the host goes before that: it closes its
    window, or its process is killed. The guest has won: its match ends at the last tick it played with that result, which is
    hashed, nothing is left of "waiting for the host" in its title, and it exits 0. A tick is 100 ms, so the host has 15 s to go in."""
    res = []
    for how in ("closes", "is killed"):
        killed = how == "is killed"
        dirs, procs = quick_pair(a, out, "loser-" + how.split()[-1], 3000, "console 30 +kill 0", 100, {"host": 9000 if killed else 330, "guest": 1300 if killed else 900})
        if killed:
            until = time.time() + 120
            while time.time() < until and 90 not in hashed(dirs["host"]):
                time.sleep(0.1)
            procs["host"].kill()
        codes = {k: finish(p) for k, p in procs.items()}
        last = lines_of(dirs["guest"], "lockstep")[-1]
        m = re.match(r"lockstep: the match is over after tick (\d+); still in: slot 1;", last)
        tick = int(m.group(1)) if m else 0
        status = lines_of(dirs["guest"], "status:")[-1]
        res.append(("a beaten host that %s before the end leaves the guest the win" % how, codes["guest"] == 0 and 30 <= tick < 180, "exit %s, %s" % (codes["guest"], last)))
        res.append(("with its last tick hashed, and no wait left in the title", tick > 0 and hashed(dirs["guest"])[-1:] == [tick] and status in ("(no line)", "status: (none)"), "%s, %s" % (hashed(dirs["guest"])[-1:], status)))
    return res


def last_tick_case(a, out):
    """`decided` with 1000 ticks: no tick comes after the last one, so the match decided at tick 900 ends there, on both."""
    dirs, procs = quick_pair(a, out, "last-tick", 1000, "console 900 +kill 1", 5, {"host": 700, "guest": 700})
    codes = {k: finish(p) for k, p in procs.items()}
    last = {k: lines_of(dirs[k], "lockstep")[-1] for k in dirs}
    want = "lockstep: the match is over after tick 1000; still in: slot 0"
    return [("a decided match ends at the scenario's last tick", all(codes[k] == 0 and last[k].startswith(want) for k in dirs), "%s / %s" % (last["host"], last["guest"]))]


def scenario_of(d):
    """The match's text a peer played, as its record holds it."""
    try:
        for l in open(open(os.path.join(d, "record.txt")).read().strip()):
            if l.startswith("scenario "):
                return bytes.fromhex(l.split()[1]).decode()
    except (OSError, ValueError):
        pass
    return ""


def pause_shown_case(a, out, resumes="guest"):
    """The guest pauses the match, and `resumes` lets it go on: each player's screen has the pause picture while the match stands and only
    then, whoever pressed the key. Frames are paced as in a window, so that both are in the pause at frame 400."""
    out = os.path.join(out, "pause-shown-" + resumes)
    dirs = {k: os.path.join(out, k) for k in ("host", "guest")}
    scripts = {k: "400 shot\n540 shot\n" for k in dirs}
    scripts["guest"] += "300 key down 19\n302 key up 19\n"
    scripts[resumes] += "460 key down 19\n462 key up 19\n"
    s = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
    s.bind(("127.0.0.1", 0))
    port = s.getsockname()[1]
    s.close()
    how = {"host": ["--host", "--scenario", os.path.join(SCEN, "decided.txt"), "--advertise", "127.0.0.1", "--port", str(port), "--auto-start"], "guest": ["--join", "127.0.0.1:%d" % port]}
    procs = {}
    for k in ("host", "guest"):
        os.makedirs(dirs[k], exist_ok=True)
        script = os.path.join(dirs[k], "script.txt")
        with open(script, "w", newline="\n") as f:
            f.write(scripts[k])
        with open(os.path.join(dirs[k], "log.txt"), "w") as log:
            procs[k] = subprocess.Popen([os.path.abspath(a.playtest), "--game", a.game, "--headless", "--realtime", "--frames", "560", "--script", script, "--shots", os.path.join(dirs[k], "shots"),
                                         "--net-out", dirs[k], "--secret", "0123456789"] + how[k], stdout=log, stderr=subprocess.STDOUT, stdin=subprocess.DEVNULL, cwd=out)
        time.sleep(0.5)
    codes = {}
    for k, p in procs.items():
        try:
            codes[k] = p.wait(timeout=300)
        except subprocess.TimeoutExpired:
            p.kill()
            codes[k] = "timeout"
    try:
        from PIL import Image, ImageChops
    except ImportError:
        return [("the pause picture", False, "no PIL")]
    res = []
    for k in dirs:
        what = "the guest pauses, the %s lets it go on: the %s's screen shows it" % (resumes, k)
        try:
            # the pause picture's place in a 640 by 480 frame, and a place of the same size below it where nothing changes
            paused, on = [Image.open(os.path.join(dirs[k], "shots", "frame-%05d.png" % n)).convert("RGB") for n in (400, 540)]
        except OSError:
            res.append((what, False, "no screenshot, exits %s" % codes))
            continue
        changed = [sum(n for n, c in ImageChops.difference(paused.crop(box), on.crop(box)).getcolors(1 << 24) if c != (0, 0, 0)) for box in ((324, 224, 444, 258), (324, 324, 444, 358))]
        res.append((what, codes == {"host": 0, "guest": 0} and changed[0] > 1000 and changed[1] < 100, "%d pixels changed there, %d below, exits %s" % (changed[0], changed[1], codes)))
    return res


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--playtest", required=True)
    ap.add_argument("--netplay", required=True)
    ap.add_argument("--game", required=True)
    ap.add_argument("--out", required=True)
    ap.add_argument("--scenario", default="ai")
    # the frames are not paced: a fast machine needs many for the ticks of five sync hashes
    ap.add_argument("--frames", type=int, default=8000)
    a = ap.parse_args()
    out = os.path.abspath(a.out)
    os.makedirs(out, exist_ok=True)
    script = os.path.join(out, "script.txt")
    with open(script, "w", newline="\n") as f:
        f.write(SCRIPT)
    # the guest also pauses the match and lets it go on (key 19 is the pause key)
    guest_script = os.path.join(out, "guest-script.txt")
    with open(guest_script, "w", newline="\n") as f:
        f.write(SCRIPT + "1500 key down 19\n1502 key up 19\n1800 key down 19\n1802 key up 19\n")
    s = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
    s.bind(("127.0.0.1", 0))
    port = s.getsockname()[1]
    s.close()
    common = [os.path.abspath(a.playtest), "--game", a.game, "--headless", "--frames", str(a.frames), "--tick-ms", "10"]
    dirs = {k: os.path.join(out, k) for k in ("host", "guest")}
    for d in dirs.values():
        os.makedirs(d, exist_ok=True)
    logs = {k: open(os.path.join(dirs[k], "log.txt"), "w") for k in dirs}
    host = subprocess.Popen(common + ["--script", script, "--shots", os.path.join(dirs["host"], "shots"), "--net-out", dirs["host"], "--host", "--scenario", os.path.join(SCEN, a.scenario + ".txt"),
                                      "--advertise", "127.0.0.1", "--port", str(port), "--auto-start"], stdout=logs["host"], stderr=subprocess.STDOUT, cwd=out)
    code = None
    for _ in range(200):
        try:
            code = open(os.path.join(dirs["host"], "invite.txt")).read().strip()
            if code:
                break
        except OSError:
            pass
        time.sleep(0.05)
    guest = subprocess.Popen(common + ["--script", guest_script, "--shots", os.path.join(dirs["guest"], "shots"), "--net-out", dirs["guest"], "--join", code or "none"], stdout=logs["guest"], stderr=subprocess.STDOUT, cwd=out)
    codes = {}
    for k, p in (("host", host), ("guest", guest)):
        try:
            codes[k] = p.wait(timeout=600)
        except subprocess.TimeoutExpired:
            p.kill()
            codes[k] = "timeout"
    res = []
    last = {}
    for k in dirs:
        lines = [l.strip() for l in open(os.path.join(dirs[k], "log.txt")) if l.startswith(("lockstep", "btm-playtest"))]
        last[k] = lines[-1] if lines else "(no line)"
        res.append(("the %s runs its frames" % k, codes[k] == 0 and last[k].startswith("lockstep: the player closed the match"), "exit %s, %s" % (codes[k], last[k])))
    recs, paths = {}, {}
    for k in dirs:
        try:
            paths[k] = open(os.path.join(dirs[k], "record.txt")).read().strip()
            recs[k] = [l for l in open(paths[k]) if l[:2] in ("c ", "h ")]
        except OSError:
            paths[k], recs[k] = None, []
    n = min(len(recs["host"]), len(recs["guest"]))
    hashes = sum(1 for l in recs["host"][:n] if l[0] == "h")
    res.append(("the records are equal as far as both go", n > 0 and recs["host"][:n] == recs["guest"][:n] and hashes >= 5, "%d lines, %d sync hashes" % (n, hashes)))
    slots = sorted(set(l.split()[2] for l in recs["host"] if l[0] == "c"))
    res.append(("each player's order travelled", slots == ["0", "1"], "commands of slots %s" % (", ".join(slots) or "none")))
    hlog = open(os.path.join(dirs["host"], "log.txt")).read()
    res.append(("the guest's pause key pauses the host's clock, and again lets it go on", 0 <= hlog.find("the match is paused") < hlog.find("the match goes on"), ""))
    # what each window is told to show of it (its title; with no window, a line on the standard output)
    for k in dirs:
        st = [l.strip() for l in open(os.path.join(dirs[k], "log.txt")) if l.startswith("status: ")]
        at = st.index("status: paused by a player") if "status: paused by a player" in st else -1
        res.append(("the %s shows the pause, and the second press clears it" % k, at >= 0 and any(l != "status: paused by a player" for l in st[at + 1:]), " / ".join(st[max(0, at - 1):at + 3])))
    shots = [os.path.exists(os.path.join(dirs[k], "shots", "frame-01400.png")) for k in dirs]
    res.append(("each drew its match", all(shots), ""))
    if paths["host"]:
        rd = os.path.join(out, "replay")
        r = subprocess.run([os.path.abspath(a.netplay), "--game", a.game, "--out", rd, "--replay", paths["host"], "--slot", "1"], capture_output=True, text=True)
        line = ([l for l in r.stderr.splitlines() if l.startswith("lockstep")] or ["(no line)"])[-1]
        all_h = sum(1 for l in recs["host"] if l[0] == "h")
        res.append(("the host's record replays headless as the other player", ("%d sync hashes equal to the record's" % all_h) in line and r.returncode == 0, "exit %d, %s" % (r.returncode, line)))
    res += end_case(a, out)
    res += loser_goes_case(a, out)
    res += last_tick_case(a, out)
    res += size_case(a, out)
    res += pause_shown_case(a, out)
    res += pause_shown_case(a, out, "host")
    bad = 0
    for what, ok, detail in res:
        print("%s %-52s %s" % ("pass" if ok else "FAIL", what, detail), flush=True)
        bad += not ok
    print("%d checks, %d failed" % (len(res), bad))
    sys.exit(1 if bad else 0)


if __name__ == "__main__":
    main()
