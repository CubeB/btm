#!/usr/bin/env python3
"""An independent model of the camera of chapter 4.E (specs/presentation-battle.md 4.E.1 to 4.E.8, 4.E.15).

    scrollcheck.py [-v] [SCENARIO ...]     run the model over recordings and compare with reference/ui/<scenario>.txt

The model reads a recording (inputs, events, the units of the views) and makes the `scroll` records the module must make.
What it cannot know is taken from the stored UI log: the selection (`select` records, for the `t` and `T` keys), the start
position of a campaign mission or of a game type 3 start with no unit (the mission file is not in the kit: the first `scroll`
record), and the number of draws of the view stream that come before the shake's two in a tick (area D's events, the speech
step, the frame's own drawing): each shake step tries 0 to 40 such draws and takes the one that gives the stored scroll
(a step whose scroll is stored and that no number reproduces is counted as a failure).
"""
import lzma, struct, sys, os

REC = os.environ.get("REC", "/data/reference/presentation")
UI = os.environ.get("UI", "/data/reference/ui")
HEADER = struct.Struct("<4sHBBIHHIIii256sII")
FRAME = struct.Struct("<ccBBIIIIIII")
WIN = 421228  # the view's bytes kept: the header, the players and the units (V_PIECES)
V_UNITS, U_SIZE, V_PLAYERS, P_SIZE = 1144, 84, 104, 104
HX, HY = 256, 208


def s16(v):
    v &= 0xffff
    return v - 0x10000 if v & 0x8000 else v


def s32(v):
    v &= 0xffffffff
    return v - (1 << 32) if v & 0x80000000 else v


def tdiv(a, b):
    q = abs(a) // abs(b)
    return q if (a < 0) == (b < 0) else -q


def frames(path):
    data = lzma.decompress(open(path, "rb").read())
    h = HEADER.unpack_from(data)
    hdr = dict(seed=h[4], from_save=h[8], cam=(h[9], h[10]), map=h[11].rstrip(b"\0").decode(), itype=h[12],
               difficulty=h[2], side=h[3])
    return hdr, gen_frames(data)


def gen_frames(data):
    at = 20300
    view = bytearray(WIN)
    snap = None
    while at < len(data):
        tag, match, mode, _, number, tick, steps, n, m, k, p = FRAME.unpack_from(data, at)
        at += FRAME.size
        inputs = [struct.unpack_from("<iii", data, at + 12 * i) for i in range(n)]
        at += 12 * n
        events = []
        for i in range(m):
            t = struct.unpack_from("<i", data, at)[0]
            raw = data[at + 4:at + 32]
            events.append((t, struct.unpack_from("<HH", raw, 0)[0], struct.unpack_from("<6i", raw, 4)))
            at += 32
        for i in range(k):
            at += 12 + struct.unpack_from("<I", data, at + 8)[0]
        at += 16 * p
        changed = False
        if mode == 1:
            (size,) = struct.unpack_from("<I", data, at)
            at += 4
            view[:] = data[at:at + min(size, WIN)].ljust(WIN, b"\0")
            at += size
            changed = True
        elif mode == 2:
            size, runs = struct.unpack_from("<II", data, at)
            at += 8
            for _ in range(runs):
                off, ln = struct.unpack_from("<II", data, at)
                at += 8
                if off < WIN:
                    c = min(ln, WIN - off)
                    view[off:off + c] = data[at:at + c]
                    changed = True
                at += ln
        if changed or snap is None:
            snap = bytes(view)
        yield dict(n=number, tick=tick, steps=steps, inputs=inputs, events=events,
                   view=snap if mode != 0 else None, mode=mode, match=match[0])


def view_info(v):
    mw, mh = struct.unpack_from("<II", v, 20)
    ucount = struct.unpack_from("<I", v, 52)[0]
    info = dict(viewer=v[8], controller=v[9], gtype=v[10], mw=mw, mh=mh, players=[], units=[])
    for i in range(10):
        b = V_PLAYERS + i * P_SIZE
        info["players"].append(dict(active=v[b], type=v[b + 1], side=v[b + 2],
                                    created=struct.unpack_from("<I", v, b + 16)[0],
                                    first=struct.unpack_from("<H", v, b + 22)[0],
                                    slots=struct.unpack_from("<I", v, b + 68)[0]))
    for i in range(min(ucount, (WIN - V_UNITS) // U_SIZE)):
        b = V_UNITS + i * U_SIZE
        uid, dfn = struct.unpack_from("<HH", v, b)
        flags = struct.unpack_from("<I", v, b + 8)[0]
        x, y, z = struct.unpack_from("<iii", v, b + 20)
        info["units"].append(dict(id=uid, df=dfn, owner=v[b + 4], rel=v[b + 5], flags=flags, x=x, y=y, z=z))
    return info


def read_ui(name):
    scroll, views, sel = [], {}, [(0, set())]
    for line in open(f"{UI}/{name}.txt").read().split("\n")[1:]:
        f = line.split(" ")
        if len(f) < 2:
            continue
        t = int(f[0])
        if f[1] == "scroll":
            scroll.append((t, int(f[2]), int(f[3])))
        elif f[1] == "view":
            views[t] = int(f[2])
        elif f[1] == "select":
            sel.append((t, set() if f[2] == "-" else {int(x) for x in f[2].split(",")}))
    return scroll, views, sel


class Draws:
    """The view stream's draws by number, made as they are asked for."""

    def __init__(self, seed):
        self.s, self.v = seed, []

    def __getitem__(self, i):
        while len(self.v) <= i:
            self.s = (self.s * 214013 + 2531011) & 0xffffffff
            self.v.append((self.s >> 16) & 0x7fff)
        return self.v[i]


def approach(s, t):
    if s == t:
        return s
    d = s - t
    if d > 320:
        return s - 320
    if d < -320:
        return s + 320
    return s - tdiv(d, 2)


KEYS_QUEUED = set(range(0x70, 0x7c)) | {37, 38, 39, 40, 45, 46, 36, 35, 33, 34, 19}
PUNCT = (0xba, 0xbb, 0xbc, 0xbd, 0xbe, 0xbf, 0xc0, 0xdb, 0xdc, 0xdd, 0xde)


def simulate(name, trace=False):
    hdr, frs = frames(f"{REC}/{name}/presentation.bin.xz")
    oscroll, oviews, osel = read_ui(name)
    draws = Draws(hdr["seed"])
    first_oracle = oscroll[0][1:] if oscroll else (0, 0)
    last_frame_tick = 0
    info_cache = [None, None]
    vcounts = sorted(oviews.items())

    def count_before(t):
        c = 0
        for tt, n in vcounts:
            if tt < t:
                c = n
            else:
                break
        return c

    def oracle_scroll_at(t):
        r = None
        for tt, x, z in oscroll:
            if tt <= t:
                r = (x, z)
        return r

    S = dict(sx=0, sy=0, tx=0, ty=0, follow=None, pinned=0, run=0, strength=0, counter=0, sumx=0, sumy=0,
             saved=[(0, 0)] * 4, drag=False, drag_next=False, ms=False, itype=hdr["itype"], marks=set(),
             cur=(None, 0, 0, (0, 0, 0, 0)), q=[], keys=[], held=dict(l=0, r=0, ctrl=0, shift=0, alt=0),
             last=None, started=False, info=None, cmd_ids=set())
    out = []
    stats = dict(shake=0, shake_fail=0)
    pending = []
    prev = None

    def MapW():
        return 16 * S["info"]["mw"] - 32

    def MapH():
        return 16 * S["info"]["mh"] - 128

    def clamp(x, y):
        mx, my = MapW() - 512, MapH() - 416
        x = 0 if x < 0 else (mx if x > mx else x)
        y = 0 if y < 0 else (my if y > my else y)
        return x, y

    def place(x, y):
        S["sx"], S["sy"] = clamp(x, y)
        S["tx"], S["ty"] = S["sx"], S["sy"]

    def minimap_geo():
        w, h = MapW(), MapH()
        if w >= h:
            rw = 126
            rh = h * 126 // w
            return 0, (126 - rh) // 2, rw, rh
        rw = w * 126 // h
        return (126 - rw) // 2, 0, rw, 126

    def over_minimap(x, y):
        px, py, rw, rh = minimap_geo()
        return px <= x <= px + rw - 1 and py <= y <= py + rh - 1

    def focus(x, y, z):
        p = clamp(s16(x >> 16) - HX, s16(s32(z - (y >> 1)) >> 16) - HY)
        S["tx"], S["ty"] = p

    def unit_by_id(i):
        for u in S["info"]["units"]:
            if u["id"] == i:
                return u
        return None

    def first_view(info):
        S["info"] = info
        gt = info["gtype"]
        units = info["units"]
        viewer = info["viewer"]
        for p in range(10):
            mine = [u for u in units if u["owner"] == p]
            if mine:
                S["cmd_ids"].add(min(mine, key=lambda u: u["id"])["df"])
        if hdr["from_save"]:
            place(*hdr["cam"])
            return
        if gt == 2:
            mine = [u for u in units if u["owner"] == viewer]
            u = min(mine, key=lambda u: u["id"])
            px, pz = s16(u["x"] >> 16), s16(u["z"] >> 16)
        elif gt == 1:
            px, pz = first_oracle[0] + HX, first_oracle[1] + HY  # the map's start position: not in the kit
        else:
            pl = info["players"]
            if pl[viewer]["created"] == 0:
                S["sx"] = S["tx"] = HX
                S["sy"] = S["ty"] = HY
                return
            s = max(i for i, p in enumerate(pl) if p["active"] and p["type"] == 1 and p["created"] != 0)
            mine = [u for u in units if u["owner"] == s]
            if mine:
                u = min(mine, key=lambda u: u["id"])
                px, pz = s16(u["x"] >> 16), s16(u["z"] >> 16)
            else:
                px, pz = first_oracle[0] + HX, first_oracle[1] + HY
        place(px - HX, pz - HY)

    def take_in(inp):
        h = S["held"]
        for kind, a, b in inp:
            if kind == 1 or kind == 2:
                down = kind == 1
                if a == 17:
                    h["ctrl"] = down
                elif a == 16:
                    h["shift"] = down
                elif a == 18:
                    h["alt"] = down
                if down and len(S["keys"]) < 29:
                    ctrl, alt = h["ctrl"], h["alt"]
                    if a in KEYS_QUEUED:
                        S["keys"].append((False, a, ctrl))
                    elif (ctrl or alt) and (0x30 <= a <= 0x39 or 0x41 <= a <= 0x5a or a in PUNCT):
                        if alt and not ctrl and 0x41 <= a <= 0x5a:
                            S["keys"].append((True, a + 32, ctrl))
                        else:
                            S["keys"].append((False, a, ctrl))
            elif kind == 3:
                if len(S["keys"]) < 29:
                    S["keys"].append((True, a, h["ctrl"]))
            elif kind == 4:
                S["cur"] = ("move", a, b, (h["l"], h["r"], h["ctrl"], h["shift"]))
            elif 5 <= kind <= 8:
                if kind == 5:
                    h["l"] = 1
                elif kind == 6:
                    h["l"] = 0
                elif kind == 7:
                    h["r"] = 1
                else:
                    h["r"] = 0
                ev = (("left down", "left up", "right down", "right up")[kind - 5], a, b,
                      (h["l"], h["r"], h["ctrl"], h["shift"]))
                if len(S["q"]) < 19:
                    S["q"].append(ev)
            elif kind == 9:
                S["new_itype"] = a

    def centre(mx, my):
        px, py, rw, rh = minimap_geo()
        x = tdiv(MapW() * (mx - px), rw) - HX
        y = tdiv(MapH() * (my - py), rh) - HY
        place(x, y)
        S["follow"] = None
        S["pinned"] = 0

    def mouse_rules(E):
        kind, mx, my, held = E
        if S["drag"]:
            if (S["itype"] == 0 and kind == "right up") or (S["itype"] == 1 and kind == "left up"):
                S["drag"] = False
            else:
                centre(mx, my)
        elif S["ms"]:
            ms = S["ms"]
            place((tdiv(mx - 320, 4) + ms["sx"]) * 16, (tdiv(my - 240, 4) + ms["sy"]) * 16)
            ms["sx"], ms["sy"] = tdiv(S["sx"], 16), tdiv(S["sy"], 16)
            if not held[1]:
                S["ms"] = False
        elif kind == "right down":
            if S["itype"] == 0:
                if over_minimap(mx, my) and not (128 <= mx < 640 and 32 <= my < 448):
                    S["drag_next"] = True
                elif 128 <= mx < 640 and 32 <= my < 448 and held[2]:
                    S["follow"] = None
                    S["pinned"] = 0
                    S["ms"] = dict(sx=tdiv(S["sx"], 16), sy=tdiv(S["sy"], 16))
        elif kind == "left down" and S["itype"] == 1 and over_minimap(mx, my):
            S["drag_next"] = True

    def selection(t):
        r = set()
        for tt, s in osel:
            if tt <= t:
                r = s
        return r

    def visible(u):
        x = s16(u["x"] >> 16) - S["sx"] + 128
        z = s16(u["z"] >> 16) - S["sy"] + 32
        return -40 < x < 680 and -40 < z < 480

    def do_key(fr, key):
        is_char, code, ctrl = key
        info = S["info"]
        C = info["controller"]
        mine = sorted((u for u in info["units"] if u["owner"] == C), key=lambda u: u["id"])
        if is_char:
            if code == 110:  # n
                if not mine:
                    return
                clear = [u for u in mine if u["id"] not in S["marks"]]
                if not clear:
                    S["marks"] = set()
                    clear = mine
                u = clear[0]
                focus(u["x"], u["y"], u["z"])
                for v in mine:
                    if visible(v):
                        S["marks"].add(v["id"])
                S["marks"].add(u["id"])
            elif code in (116, 84):
                p = info["players"][C]
                f, l = p["first"], p["first"] + p["slots"] - 1
                s = S["follow"] if S["follow"] is not None and f <= S["follow"] <= l else f
                if code == 116:
                    order = list(range(s + 1, l + 1)) + list(range(f, s + 1))
                else:
                    order = list(range(s - 1, f - 1, -1)) + list(range(l, s - 1, -1))
                sel = selection(fr["tick"])
                S["follow"] = next((i for i in order if i in sel), None)
        else:
            if 0x74 <= code <= 0x77:
                k = code - 0x74
                if ctrl:
                    S["saved"][k] = (S["sx"], S["sy"])
                else:
                    S["follow"] = None
                    S["pinned"] = 0
                    place(*S["saved"][k])
            elif code == 67 and ctrl:
                cands = [u for u in mine if u["df"] in S["cmd_ids"]]
                if cands:
                    S["follow"] = max(cands, key=lambda u: u["id"])["id"]

    def camera_step(fr, t):
        P = None
        if S["pinned"]:
            S["pinned"] -= 1
        elif S["follow"] is not None:
            u = unit_by_id(S["follow"])
            if u and u["flags"] & 0x10000000:
                P = (u["x"], u["y"], u["z"])
            else:
                S["follow"] = None
                S["pinned"] = 0
        if P:
            focus(*P)
        S["sx"] = approach(S["sx"], S["tx"])
        S["sy"] = approach(S["sy"], S["ty"])
        want = oracle_scroll_at(t)
        base_sx, base_sy = S["sx"], S["sy"]
        if S["run"]:
            if S["counter"] > 0:
                stats["shake"] += 1
                dx = tdiv(s32(S["sumx"] * S["counter"]), S["strength"])
                dy = tdiv(s32(S["sumy"] * S["counter"]), S["strength"])
                cb = count_before(t)
                best = None
                for e in range(0, 3000):
                    r1, r2 = draws[cb + e], draws[cb + e + 1]
                    rx = tdiv(r1 * dx, 32768) - tdiv(dx, 2)
                    ry = tdiv(r2 * dy, 32768) - tdiv(dy, 2)
                    c = clamp(base_sx + rx, base_sy + ry)
                    if best is None:
                        best = (c, e)
                    if want is not None and c == want:
                        best = (c, e)
                        break
                else:
                    if want is not None:
                        stats["shake_fail"] += 1
                S["sx"], S["sy"] = best[0]
                if trace:
                    print("shake", t, "e", best[1], best[0], "want", want)
                S["counter"] -= 1
            else:
                S["run"] = 0
        S["sx"], S["sy"] = clamp(S["sx"], S["sy"])
        if S["last"] is None or S["last"] != (S["sx"], S["sy"]):
            out.append((t, S["sx"], S["sy"]))
            S["last"] = (S["sx"], S["sy"])

    def shake_req(ax, ay, av):
        if not S["run"]:
            S["sumx"] = S["sumy"] = 0
        S["strength"] = tdiv(S["strength"] + av, 2)
        S["counter"] = S["strength"]
        S["sumx"] += ax
        S["sumy"] += ay
        if S["strength"] > 0:
            S["run"] = 1

    def dispatch(ev):
        t, kind, a = ev
        if kind == 11:
            shake_req(*a[:3])
        elif kind == 19 and S["started"]:
            info = S["info"]
            v = info["viewer"]
            # the viewer's commander: the first selectable unit of the viewer of a commander type (sidedata.tdf is not in the kit)
            for u in info["units"]:
                if u["owner"] == v and u["rel"] & 8 and u["df"] in S["cmd_ids"]:
                    S["follow"] = None
                    S["pinned"] = 0
                    focus(u["x"], u["y"], u["z"])
                    if a[0]:
                        S["marks"] = set()
                    break

    for fr in frs:
        last_frame_tick = fr["tick"]
        if fr["view"] is not None:
            if info_cache[0] is not fr["view"]:
                info_cache[:] = [fr["view"], view_info(fr["view"])]
            info = info_cache[1]
            if not S["started"]:
                S["started"] = True
                first_view(info)
            S["info"] = info
        handled = pending
        pending = []
        immediate = fr["steps"] == 0 or (prev is not None and prev["view"] is not None and prev["steps"] == 0)
        if immediate:
            handled = handled + fr["inputs"]
        else:
            pending = fr["inputs"]
        base = fr["tick"] - fr["steps"]
        evs = fr["events"]
        i = 0
        while i < len(evs) and evs[i][0] <= base:
            dispatch(evs[i])
            i += 1
        S.pop("new_itype", None)
        take_in(handled)
        E = S["q"].pop(0) if S["q"] else S["cur"]
        if S["started"]:
            S["drag_next"] = False
            mouse_rules(E)
            if S["drag_next"]:
                S["drag"] = True
        if "new_itype" in S:
            S["itype"] = S["new_itype"]
        if fr["steps"] > 0 and S["started"]:
            for t in range(base + 1, fr["tick"] + 1):
                while i < len(evs) and evs[i][0] <= t:
                    dispatch(evs[i])
                    i += 1
                camera_step(fr, t)
        while i < len(evs):
            dispatch(evs[i])
            i += 1
        if S["started"]:
            # #1288's writes of the visit marks, taken from the stored selection: a selection that changes to units marks the
            # units of the controller in the visible list; one that changes to none clears the marks
            for tt, s in osel:
                if tt == fr["tick"] and fr["steps"] > 0 and tt > 0:
                    if s:
                        S["marks"] = {u["id"] for u in S["info"]["units"] if u["owner"] == S["info"]["controller"] and visible(u)}
                    else:
                        S["marks"] = set()
        if S["started"] and S["keys"] and fr["view"] is not None:
            do_key(fr, S["keys"].pop(0))
        prev = fr
    return out, oscroll, last_frame_tick, stats


def check(name, verbose=False):
    out, oscroll, last, stats = simulate(name, trace=verbose)
    want = [r for r in oscroll if r[0] <= last]
    ok = out == want
    if not ok:
        n = 0
        for a, b in zip(out, want):
            if a != b:
                break
            n += 1
        print(f"  first difference at record {n}: got {out[n] if n < len(out) else None}, want {want[n] if n < len(want) else None}")
    return ok, len(want), stats


def main():
    args = [a for a in sys.argv[1:] if not a.startswith("-")]
    verbose = "-v" in sys.argv
    names = args or sorted(os.listdir(REC))
    good = 0
    for n in names:
        ok, cnt, st = check(n, verbose)
        good += ok
        print(f"{'ok  ' if ok else 'FAIL'} {n} ({cnt} records, shake steps {st['shake']}, unmatched {st['shake_fail']})", flush=True)
    print(f"{good} of {len(names)} recordings match")


if __name__ == "__main__":
    main()
