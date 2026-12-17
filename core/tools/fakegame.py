#!/usr/bin/env python3
"""A small synthetic, format-correct Total Annihilation 3.1c game directory for the core's `play`.

    python3 tools/fakegame.py OUTDIR [--loose] [--all-maps] [--scenarios DIR]

builds OUTDIR (must be empty or new).  By default everything goes into one archive, OUTDIR/fake.hpi (the way the
retail game ships); with --loose every file except the weapon files (which the weapons module reads from archives
only) is written loose.  By default only the map `The Pass` is made; --all-maps makes a map of every name the
scenarios in --scenarios (default /data/reference/scenarios) use, sized to hold every position the scenarios
use on it.  Standard library only; the archive writer is /data/tools/filesfixtures.py.

The data is not the retail data: names and stats are made up (plausible; the unit names are the retail names the
reference scenarios spawn); it is only meant to make every module's load succeed and the match run.
See /work/core/FAKEGAME-NOTES.md for what each module needed.
"""
import glob
import importlib.util
import math
import os
import re
import struct
import sys

FF_PATH = "/data/tools/filesfixtures.py"
spec = importlib.util.spec_from_file_location("filesfixtures", FF_PATH)
ff = importlib.util.module_from_spec(spec)
sys.modules["filesfixtures"] = ff
spec.loader.exec_module(ff)

FILES = {}  # path (with '/') -> bytes


def put(path, data):
    if isinstance(data, str):
        data = data.encode("latin-1")
    FILES[path] = data


# ---------------------------------------------------------------------------------------------------------------
# TDF text
def tdf(sections):
    """sections: list of (name, [(key, value) | (name, [...]) ...]) -> text"""
    out = []

    def sec(name, body, ind):
        out.append("%s[%s]\n%s{\n" % ("\t" * ind, name, "\t" * ind))
        for item in body:
            if isinstance(item[1], list):
                sec(item[0], item[1], ind + 1)
            else:
                out.append("%s%s=%s;\n" % ("\t" * (ind + 1), item[0], item[1]))
        out.append("%s}\n" % ("\t" * ind))

    for name, body in sections:
        sec(name, body, 0)
    return "".join(out)


# ---------------------------------------------------------------------------------------------------------------
# COB assembler: only the opcodes the scripts below need (the opcode table is scripts.md, "RunScripts")
PUSH, STORE, RET, SLEEP, SETV = 0x10021001, 0x10023002, 0x10065000, 0x10013000, 0x10082000


def c_push(v):
    return [PUSH, v]


def c_store(i):
    return [STORE, i]


def c_ret():
    return [RET]


def c_setv(which, value):
    return c_push(which) + c_push(value) + [SETV]


def c_answer(v, slot=0):
    """leave v in stack[slot] (the answer of a query) and return"""
    return c_push(v) + c_store(slot) + c_ret()


PIECES = ["base", "turret", "barrel", "flare", "pad"]
INBUILDSTANCE, YARD_OPEN, BUGGER_OFF = 5, 18, 19


def cob_for(kind):
    """kind: set of words: factory, builder, armed, air, transport"""
    fns = [("Create", c_ret()), ("StartMoving", c_ret()), ("StopMoving", c_ret()), ("SweetSpot", c_answer(0)),
           ("Killed", c_push(1) + c_store(1) + c_ret()), ("QueryNanoPiece", c_answer(3)), ("SetMaxReloadTime", c_ret())]
    if "builder" in kind or "factory" in kind:
        fns.append(("StartBuilding", c_setv(INBUILDSTANCE, 1) + c_ret()))
        fns.append(("StopBuilding", c_setv(INBUILDSTANCE, 0) + c_ret()))
    if "factory" in kind:
        fns.append(("QueryBuildInfo", c_answer(4)))
        # retail factories open the yard and take the build stance in Activate
        fns.append(("Activate", c_setv(YARD_OPEN, 1) + c_setv(BUGGER_OFF, 1) + c_setv(INBUILDSTANCE, 1) + c_ret()))
        fns.append(("Deactivate", c_setv(INBUILDSTANCE, 0) + c_setv(YARD_OPEN, 0) + c_ret()))
    else:
        fns.append(("Activate", c_ret()))
        fns.append(("Deactivate", c_ret()))
    if "armed" in kind:
        for w in ("Primary", "Secondary", "Tertiary"):
            fns.append(("Query" + w, c_answer(3)))
            fns.append(("AimFrom" + w, c_answer(1)))
            fns.append(("Aim" + w, c_push(1) + c_ret()))
            fns.append(("Fire" + w, c_ret()))
    if "air" in kind:
        fns.append(("QueryLandingPad", c_answer(0)))
    if "transport" in kind:
        fns.append(("QueryTransport", c_answer(1)))
        fns.append(("BeginTransport", c_ret()))
        fns.append(("EndTransport", c_ret()))
    code, scripts = [], []
    for name, body in fns:
        scripts.append((name, len(code)))
        code += body
    return ff.cob(scripts, PIECES, 0, [], code)


# ---------------------------------------------------------------------------------------------------------------
# 3DO
def model_for(half, height):
    """base box with a turret, a barrel, a flare point and a pad point (where a factory puts what it builds);
    half = half width in pixels"""
    h = half * 65536
    ht = height * 65536
    box = [(-h, 0, -h), (h, 0, -h), (h, 0, h), (-h, 0, h), (-h, ht, -h), (h, ht, -h), (h, ht, h), (-h, ht, h)]
    faces = [(10, [0, 1, 2, 3], None), (11, [4, 5, 6, 7], None), (12, [0, 1, 5, 4], None), (13, [1, 2, 6, 5], None),
             (14, [2, 3, 7, 6], None), (15, [3, 0, 4, 7], None)]
    q = max(h // 3, 65536)
    tur = [(-q, 0, -q), (q, 0, -q), (q, 0, q), (-q, 0, q), (-q, q, -q), (q, q, -q), (q, q, q), (-q, q, q)]
    tfaces = [(20, [0, 1, 2, 3], None), (21, [4, 5, 6, 7], None), (22, [0, 1, 5, 4], None), (23, [2, 3, 7, 6], None)]
    barrel = [(0, 0, 0), (65536, 0, 0), (65536, 0, 3 * 65536), (0, 0, 3 * 65536)]
    bfaces = [(30, [0, 1, 2, 3], None)]
    flare = ff.Piece("flare", (0, 0, 3 * 65536), [(0, 0, 0)], [(1, [0], None)])
    barrel_p = ff.Piece("barrel", (0, q, q), barrel, bfaces, children=[flare])
    turret_p = ff.Piece("turret", (0, ht, 0), tur, tfaces, children=[barrel_p])
    padp = ff.Piece("pad", (0, 0, (half + 48) * 65536), [(0, 0, 0)], [(1, [0], None)])
    base = ff.Piece("base", (0, 0, 0), box, faces, selection=0, children=[turret_p, padp])  # face 0: the footprint on the ground (Align)
    return ff.model([base])


# ---------------------------------------------------------------------------------------------------------------
# GAF
def frame(w, h, seed, x=None, y=None):
    rows = [[(seed + i * 3 + j) % 200 + 16 for j in range(w)] for i in range(h)]
    return ff.Frame(w, h, w // 2 if x is None else x, h // 2 if y is None else y, 0, rows=rows)


def gaf_of(names, w=16, h=16, nframes=3):
    return ff.gaf([(n, 0, [(frame(w, h, k * 7 + f), 3) for f in range(nframes)]) for k, n in enumerate(names)])


# ---------------------------------------------------------------------------------------------------------------
# what the reference scenarios use (so the maps hold their positions); optional
SCEN_DIR = "/data/reference/scenarios"
WATER_UNITS = {"SY", "ASY", "TSHIP", "SUB", "SUBK", "MSHIP", "ROY", "CARRY", "FDRAG", "SONAR", "PT", "PLAT", "CS", "CSA"}


def scan_scenarios(d):
    """-> {map: {"max": (x, z), "land": [(x, z)], "water": [(x, z)]}}"""
    res = {}
    for f in sorted(glob.glob(os.path.join(d, "*.txt"))):
        try:
            lines = open(f, encoding="latin-1").read().splitlines()
        except OSError:
            continue
        m = None
        for ln in lines:
            if ln.startswith("map "):
                m = ln[4:].strip()
                break
        if not m:
            continue
        r = res.setdefault(m, {"max": (0, 0), "land": [], "water": [], "starts": {}, "reclaim": []})
        for ln in lines:
            if ln.startswith("#"):
                continue
            # a commander's first orders show where its player starts
            sm = re.match(r"order\s+(\d+)\s+(\d+):(?:ARM|COR)COM:1\s+(?:build|move|reclaim)\s+(?:\w+\s+)?(\d{3,5})\s+(\d{3,5})\s*$", ln)
            if sm and int(sm.group(1)) <= 30:
                r["starts"].setdefault(int(sm.group(2)), (int(sm.group(3)), int(sm.group(4))))
            rm = re.match(r"order\s+\d+\s+\d+:\w+:\d+\s+reclaim\s+(\d{3,5})\s+(\d{3,5})\s*$", ln)
            if rm:
                r["reclaim"].append((int(rm.group(1)), int(rm.group(2))))
            mm = re.match(r"(spawn|order)\s+\d+\s+(.*)", ln)
            if not mm:
                continue
            nums = re.findall(r"(?<![\w:])(\d{3,5})\s+(\d{3,5})\s*$", mm.group(2))
            if not nums:
                continue
            x, z = int(nums[0][0]), int(nums[0][1])
            r["max"] = (max(r["max"][0], x), max(r["max"][1], z))
            names = re.findall(r"\b(?:ARM|COR)([A-Z0-9]+)\b", mm.group(2).upper())
            (r["water"] if any(n in WATER_UNITS for n in names) else r["land"]).append((x, z))
    return res


# ---------------------------------------------------------------------------------------------------------------
# TNT (canonical 0x2000) and OTA
SEA = 50
FEATURE_NAMES = ["Tree1", "Rock1", "MetalSpot", "SlateVent02", "Bush1"]

# the maps the reference scenarios name: (name, players the map is made for, style)
#   style: "land" (hills), "water" (a sea band), "lava" (land, lavaworld 1)
MAPS = [("The Pass", 4, "land")] + [(n, p, st) for n, p, st in [
    ("Hundred Isles", 6, "water"), ("Sub Hunting", 2, "water"), ("Slated Fate", 2, "land"), ("Shore to Shore", 2, "water"),
    ("Mounds of Mars", 2, "land"), ("Metal Heck", 4, "land"), ("Greenhaven", 8, "land"), ("Great Divide", 2, "land"),
    ("Flooded Glaciers", 2, "water"), ("Com Pattern Five", 2, "land"), ("Yerrot Mountains", 6, "land"),
    ("Two Continents", 4, "water"), ("Ring Atoll", 10, "water"), ("Raid on Vetes", 2, "land"), ("Pincushion", 8, "land"),
    ("Painted Desert", 6, "land"), ("Lava Run", 10, "lava"), ("Lava Highground", 4, "lava"), ("King of the Hill", 4, "land"),
    ("Kaki Island Assault", 2, "water"), ("Icy Bergs", 2, "water"), ("Ice Base Baryn", 2, "land"), ("Gasplant Plain", 6, "land"),
    ("Full Moon", 8, "land"), ("Fox Holes", 4, "land"), ("Force the Strait", 2, "water"), ("Etorrep Glacier", 3, "land"),
    ("Dark Side", 3, "land"), ("Cutoff in Sector 6895", 2, "land"), ("Coast To Coast", 2, "water"), ("Cavedog Links CC", 2, "land"),
    ("Brawler Buildup", 2, "land"), ("Between Two Lakes", 2, "land"), ("Battle of Ansapp Sea", 2, "water"),
    ("Anteer Strait", 3, "water"), ("Lightning Recon", 2, "land")]]


def toward(p, cx, cz, d=110):
    """a position d units from p toward the map centre: the commander stands a little away from where the scenarios build"""
    return (p[0] + (d if p[0] < cx else -d), p[1] + (d if p[1] < cz else -d))


def layout(nplayers, name, need, known=None):
    """(W, H, starts): the map size in cells and the start positions (world units); `known` are the positions the
    scenarios' first commander orders reveal, by player number"""
    known = known or {}
    if name == "The Pass":
        st = [(560, 300), (3200, 1330), (1792, 420), (1792, 1220)]
        known = {i: toward(p, 224 * 8, 102 * 8) for i, p in known.items()}
        for i, p in known.items():
            if i < len(st):
                st[i] = p
        return 224, 102, st
    side = 160 if nplayers <= 4 else 256
    w = max(side, (need[0] + 400) // 16 + 2)
    h = max(side, (need[1] + 400) // 16 + 2)
    w, h = w & ~1, h & ~1
    cx, cz = w * 8, h * 8
    n = max([nplayers] + [i + 1 for i in known])
    if n <= 2:
        st = [(w * 2, cz), (w * 16 - w * 2, cz)]
    else:
        rx, rz = w * 16 * 0.36, h * 16 * 0.36
        st = [(int(cx + rx * math.cos(2 * math.pi * i / n + 0.3)), int(cz + rz * math.sin(2 * math.pi * i / n + 0.3))) for i in range(n)]
    for i, p in known.items():
        st[i] = toward(p, cx, cz)
    return w, h, st


def tnt_map(W, H, heights, features_at, minimap_seed=0):
    feats = [0xFFFF] * (W * H)
    for (x, y), f in features_at.items():
        feats[y * W + x] = f
    tiles = (W // 2) * (H // 2)
    gfx = bytes(((i * 7 + (i >> 5) * 3) % 40) + 100 for i in range(1024))
    names = FEATURE_NAMES
    mw, mh = min(W // 2, 252), min(H // 2, 252)
    mini = bytes(((x + y + minimap_seed) % 40) + 100 for y in range(mh) for x in range(mw))
    map_data = 0x40
    map_attr = map_data + 2 * tiles
    tile_gfx = map_attr + 4 * W * H
    tile_anims = tile_gfx + len(gfx)
    mini_at = tile_anims + 132 * len(names)
    out = bytearray(mini_at + 8 + len(mini))

    def p32(at, v):
        struct.pack_into("<I", out, at, v)

    p32(0, 0x2000)
    p32(4, W)
    p32(8, H)
    p32(0x0C, map_data)
    p32(0x10, map_attr)
    p32(0x14, tile_gfx)
    p32(0x18, 1)
    p32(0x1C, len(names))
    p32(0x20, tile_anims)
    p32(0x24, SEA)
    p32(0x28, mini_at)
    p32(0x2C, 1)
    for i in range(W * H):
        out[map_attr + 4 * i] = heights[i]
        struct.pack_into("<H", out, map_attr + 4 * i + 1, feats[i])
    out[tile_gfx:tile_gfx + len(gfx)] = gfx
    for i, n in enumerate(names):
        at = tile_anims + 132 * i
        p32(at, i)
        out[at + 4:at + 4 + len(n)] = n.encode()
    p32(mini_at, mw)
    p32(mini_at + 4, mh)
    out[mini_at + 8:] = mini
    return bytes(out)


def make_map(name, nplayers, style, info):
    need = info.get("max", (0, 0)) if info else (0, 0)
    for p in (info or {}).get("starts", {}).values():
        need = (max(need[0], p[0]), max(need[1], p[1]))
    W, H, starts = layout(nplayers, name, need, (info or {}).get("starts"))
    cellstarts = [(sx // 16, sz // 16) for sx, sz in starts]
    land_pts = [(x // 16, z // 16) for x, z in (info or {}).get("land", [])]
    water_pts = [(x // 16, z // 16) for x, z in (info or {}).get("water", [])]
    heights = []
    for y in range(H):
        for x in range(W):
            h = 100 + int(3 * math.sin(x / 9.0) * math.cos(y / 7.0))
            if name == "The Pass":
                dx, dy = (x - W / 2) / 14.0, (y - H / 2) / 12.0
                d = math.hypot(dx, dy)
                if d < 1.0:
                    h = 20
                elif d < 1.8:
                    h = int(20 + (h - 20) * (d - 1.0) / 0.8)
            elif style == "water":
                # a sea band across the middle of the map; the start areas and what the scenarios place on land stay dry
                if abs(x - W / 2) < W / 10:
                    h = 20
            heights.append(max(0, min(255, h)))

    def carve(pts, r, value):
        for cx, cy in pts:
            for y in range(max(0, cy - r), min(H, cy + r + 1)):
                for x in range(max(0, cx - r), min(W, cx + r + 1)):
                    if math.hypot(x - cx, y - cy) <= r:
                        heights[y * W + x] = value

    carve(water_pts, 14, 20)
    carve(cellstarts, 12, 100)
    carve(land_pts, 4, 100)
    feats = {}
    keep_clear = [(x, y, 6) for x, y in land_pts + water_pts] + [(x, y, 12) for x, y in cellstarts]

    def clear(x, y, extra=0):
        return all(abs(x - cx) > r + extra or abs(y - cy) > r + extra for cx, cy, r in keep_clear)

    for i in range((W * H) // 600):
        x, y = 12 + (i * 37) % (W - 24), 10 + (i * 13 + i // 7) % (H - 20)
        if heights[y * W + x] > SEA + 20 and clear(x, y):
            feats[(x, y)] = 0 if i % 3 else 1
    if name == "Cavedog Links CC":  # the forest a scenario burns: 1411 trees
        k = 0
        for y in range(40, min(H - 20, 120)):
            for x in range(60, min(W - 20, 300)):
                if (x + y) % 4 == 0 and k < 1411 and clear(x, y):
                    feats[(x, y)] = 0
                    k += 1
    for x, z in (info or {}).get("reclaim", []):  # what the scenarios reclaim: a small feature that does not block building
        feats[(x // 16, z // 16)] = 4
    if name in ("Etorrep Glacier", "Slated Fate"):
        feats[(W // 2 + 7, H // 2 + 7)] = 3
    for sx, sz in starts:
        for k in [k for k in feats if abs(k[0] * 16 - sx) < 160 and abs(k[1] * 16 - sz) < 160]:
            del feats[k]
        for k in range(10):  # metal deposits around the start position: the computer players build extractors on them
            a = k * 0.628 + sx * 0.001
            r = 160 + 25 * (k % 4)
            cx, cy = int((sx + r * math.cos(a)) // 16), int((sz + r * math.sin(a)) // 16)
            if 3 <= cx < W - 4 and 3 <= cy < H - 5 and clear(cx, cy):
                for dx in range(-2, 3):
                    for dy in range(-2, 3):
                        feats.pop((cx + dx, cy + dy), None)
                feats[(cx, cy)] = 2
    put("maps/%s.tnt" % name, tnt_map(W, H, heights, feats, len(name)))
    sched = []
    for net, n in (("Network 1", 2), ("Network 2", 4), ("Network 3", 8), ("Network 4", 10)):
        cnt = min(n, len(starts))
        specials = [("special%d" % i, [("specialwhat", "StartPos%d" % (i + 1)), ("XPos", starts[i][0]), ("ZPos", starts[i][1])])
                    for i in range(cnt)]
        sched.append(("Schema %d" % len(sched), [
            ("Type", net), ("aiprofile", "default"), ("SurfaceMetal", 2), ("HumanMetal", 1000), ("HumanEnergy", 1000),
            ("ComputerMetal", 1000), ("ComputerEnergy", 1000), ("MeteorWeapon", ""), ("MeteorRadius", 0),
            ("MeteorDensity", 0), ("MeteorDuration", 0), ("MeteorInterval", 0),
            ("specials", specials),
            ("features", [("feature0", [("Featurename", "Rock1"), ("XPos", starts[0][0] + 700), ("ZPos", starts[0][1] + 300)])]),
        ]))
    hdr = [("missionname", name), ("missiondescription", "A synthetic test map"), ("planet", "Green Planet"),
           ("numplayers", "2, %d" % nplayers), ("size", "%d x %d" % (W // 16, H // 16)), ("memory", "64"),
           ("minwindspeed", 5), ("maxwindspeed", 20), ("gravity", 112), ("tidalstrength", 20),
           ("SolarStrength", 20), ("lavaworld", 1 if style == "lava" else 0), ("killmul", 50), ("timemul", 0),
           ("nosealeveltrigger", 0)] + sched
    put("maps/%s.ota" % name, tdf([("GlobalHeader", hdr)]))


# ---------------------------------------------------------------------------------------------------------------
# weapons: one set for both sides, by role
WEAPONS = {}  # role -> (id, fields, damage)


def weapon(role, wid, damage, **kw):
    f = dict(range=300, reloadtime=1.0, weaponvelocity=400, areaofeffect=16, edgeeffectiveness=0.5,
             explosiongaf="fx", explosionart="explode1", waterexplosiongaf="fx", waterexplosionart="water1",
             lavaexplosiongaf="fx", lavaexplosionart="explode2", soundstart="laser1", soundhit="boom1",
             rendertype=0, turret=1, lineofsight=1, tolerance=3000, accuracy=0)
    f.update(kw)
    f["name"] = role
    WEAPONS[role] = (wid, f, damage)


def make_weapons():
    weapon("LASER", 1, 12, range=280, color=1)
    weapon("CANNON", 2, 30, range=360, reloadtime=1.5, weaponvelocity=450, ballistic=1, lineofsight=0, rendertype=1)
    weapon("DGUN", 3, 5000, range=250, reloadtime=0.9, weaponvelocity=300, areaofeffect=36, commandfire=1, noexplode=1,
           explosionart="explode3", firestarter=100)
    weapon("AIRGUN", 4, 8, range=260, reloadtime=0.4, toairweapon=1, turret=0)
    weapon("NAVAL", 5, 40, range=420, reloadtime=2, ballistic=1, lineofsight=0, rendertype=1)
    weapon("LLTLASER", 6, 25, range=330, reloadtime=1.2, color=2)
    weapon("BOMB", 7, 80, range=600, reloadtime=2, dropped=1, turret=0, lineofsight=0, ballistic=1, areaofeffect=48,
           explosionart="explode2")
    weapon("MISSILE", 8, 45, range=450, reloadtime=2, weaponvelocity=250, weaponacceleration=3, startvelocity=100, turnrate=30000,
           tracks=1, guidance=1, smoketrail=1, smokedelay=0.1, flighttime=8, lineofsight=0, rendertype=2, vlaunch=1, turret=0)
    weapon("ROCKET", 9, 30, range=500, reloadtime=1.5, weaponvelocity=300, ballistic=1, lineofsight=0, rendertype=2,
           smoketrail=1, sprayangle=800)
    weapon("TORPEDO", 10, 100, range=400, reloadtime=3, weaponvelocity=150, waterweapon=1, lineofsight=0, ballistic=1,
           rendertype=4, tracks=1, guidance=1, turnrate=20000, flighttime=15, startvelocity=60, weaponacceleration=2)
    weapon("FLAK", 11, 20, range=550, reloadtime=0.6, toairweapon=1, areaofeffect=96, weaponvelocity=900, ballistic=1,
           lineofsight=0, explosionart="explode2", edgeeffectiveness=0.2)
    weapon("NUKE", 12, 5000, range=40000, reloadtime=60, weaponvelocity=300, areaofeffect=1000, edgeeffectiveness=0.2,
           stockpile=1, commandfire=1, noautorange=1, vlaunch=1, cruise=1, tracks=1, guidance=1, flighttime=100,
           weaponacceleration=4, startvelocity=60, turnrate=2000, lineofsight=0, rendertype=2, turret=0, targetable=1,
           explosionart="explode3", smoketrail=1, energypershot=2000, metalpershot=500, firestarter=100)
    weapon("ANTINUKE", 13, 0, range=6000, reloadtime=2, weaponvelocity=600, areaofeffect=200, stockpile=1, interceptor=1,
           coverage=1500, vlaunch=1, tracks=1, guidance=1, flighttime=40, weaponacceleration=15, startvelocity=60,
           turnrate=40000, lineofsight=0, rendertype=2, turret=0, noautorange=1, energypershot=500, metalpershot=100)
    weapon("EMP", 14, 10, range=350, reloadtime=2, paralyzer=1, duration=5, weaponvelocity=500, beamweapon=1,
           lineofsight=1, rendertype=7, areaofeffect=16)
    weapon("ARTILLERY", 15, 60, range=900, reloadtime=3, weaponvelocity=350, ballistic=1, lineofsight=0, rendertype=1,
           areaofeffect=60, accuracy=200, turret=1)
    weapon("FLAME", 16, 8, range=120, reloadtime=0.3, firestarter=80, lineofsight=1, rendertype=0, areaofeffect=20)
    weapon("LIGHTNING", 17, 40, range=300, reloadtime=1.5, beamweapon=1, lineofsight=1, rendertype=7, paralyzer=0)
    weapon("PLASMA", 18, 120, range=700, reloadtime=4, weaponvelocity=300, ballistic=1, lineofsight=0, rendertype=1,
           areaofeffect=80, explosionart="explode3")
    weapon("AAMISSILE", 19, 40, range=700, reloadtime=1.5, toairweapon=1, weaponvelocity=500, tracks=1, guidance=1,
           flighttime=6, turnrate=30000, weaponacceleration=10, startvelocity=100, smoketrail=1, lineofsight=0, rendertype=2)
    weapon("FLAMETHROWER", 40, 8, range=160, reloadtime=1.2, weaponvelocity=188, weapontimer=1.0, burst=17, burstrate=0.0333333, sprayangle=1024,
           randomdecay=0.3, minbarrelangle=-45, ballistic=1, lineofsight=0, turret=1, groundbounce=1, endsmoke=1, tolerance=200,
           areaofeffect=32, rendertype=5, firestarter=100)
    weapon("KAMIKAZE", 31, 300, range=1, areaofeffect=96, turret=0, lineofsight=0, explosionart="explode3")
    for wid, n, sz in ((20, "SMALL_UNITEX", 16), (21, "MEDIUM_UNITEX", 32), (22, "BIG_UNITEX", 64), (23, "COMMANDER_BLAST", 200)):
        weapon(n, wid, 40 * (wid - 19), range=1, areaofeffect=sz, turret=0, lineofsight=0, explosionart="explode2" if wid < 23 else "explode3")
        weapon(n.replace("UNITEX", "UNIT").replace("COMMANDER_BLAST", "COMMANDER_SELFD"), wid + 4, 40 * (wid - 19), range=1,
               areaofeffect=sz, turret=0, lineofsight=0, explosionart="explode2" if wid < 23 else "explode3")
    weapon("METEOR", 30, 300, range=1, areaofeffect=64, meteor=1, turret=0, lineofsight=0, ballistic=1, weaponvelocity=900,
           explosionart="explode3")
    secs = []
    for role, (wid, f, dmg) in sorted(WEAPONS.items(), key=lambda kv: kv[1][0]):
        body = [("ID", wid)] + [(k, v) for k, v in f.items()]
        body.append(("DAMAGE", [("default", dmg), ("ARMCOM", dmg * 2), ("CORCOM", dmg * 2)]))
        secs.append((role, body))
    put("weapons/WEAPONS.TDF", tdf(secs))
    put("gamedata/allsound.tdf", tdf([("LASER1", [("sound", "laser1")]), ("BOOM1", [("sound", "boom1")]),
                                      ("BUILD1", [("sound", "build1")])]))
    put("gamedata/meteor.tdf", tdf([("Default", [("MeteorWeapon", "METEOR"), ("MeteorRadius", 64), ("MeteorDensity", 0.01),
                                                 ("MeteorDuration", 20), ("MeteorInterval", 10)])]))
    # the weapons' explosion art and the sequences the core's tables (Game.explode2 ...) name
    put("anims/fx.gaf", ff.gaf([(n, 0, [(frame(s, s, k + f), 2) for f in range(4)])
                                for k, (n, s) in enumerate([("explode1", 24), ("explode2", 48), ("explode3", 96), ("water1", 32),
                                                            ("H2oBoom2", 40), ("lavasplash", 40), ("flamestream", 16),
                                                            ("Explosion", 48), ("Explode2", 48), ("Explode3", 64), ("Explode4", 80),
                                                            ("Explode5", 96), ("Nuke1", 128)])]))
    # the sight masks (los_radar): ten circles, mask i for a sight distance of 32 * (i + 5) (19 x 19 for i = 4)
    masks = []
    for i in range(10):
        r = i + 5
        wd = 2 * r + 1
        rows = [[1 if math.hypot(x - r, y - r) <= r + 0.5 else 0 for x in range(wd)] for y in range(wd)]
        masks.append((ff.Frame(wd, wd, r, r, 0, rows=rows), 1))
    put("anims/vismasks.gaf", ff.gaf([("vismasks", 0, masks)]))


# ---------------------------------------------------------------------------------------------------------------
# units (retail names, made-up stats).  kind -> defaults; per unit: dict of overrides
#   k: kind, fp: footprint, w: weapon roles (up to 3), m: movement class, b: builds, x: extra FBI keys
KINDS = {
    "commander": dict(hp=3000, metal=2500, energy=25000, time=75000, v=1.5, mh=16, sw="builder armed", mobile=1, m="KBOT2"),
    "bot": dict(hp=300, metal=45, energy=500, time=1500, v=2.4, mh=12, sw="armed", mobile=1, m="KBOT2"),
    "tank": dict(hp=550, metal=70, energy=800, time=2500, v=2.8, mh=9, sw="armed", mobile=1, m="TANK2"),
    "builder": dict(hp=600, metal=120, energy=1200, time=4000, v=1.2, mh=12, sw="builder", mobile=1, m="KBOT2"),
    "air": dict(hp=120, metal=40, energy=500, time=1000, v=7.0, mh=6, sw="armed air", mobile=1, m=None),
    "airbuilder": dict(hp=150, metal=100, energy=800, time=2500, v=6.0, mh=6, sw="builder air", mobile=1, m=None),
    "transport": dict(hp=300, metal=100, energy=1000, time=2500, v=6.0, mh=8, sw="air transport", mobile=1, m=None),
    "ship": dict(hp=500, metal=80, energy=700, time=2500, v=2.4, mh=12, sw="armed", mobile=1, m="BOAT3"),
    "shipbuilder": dict(hp=600, metal=120, energy=1200, time=4000, v=2.0, mh=12, sw="builder", mobile=1, m="BOAT3"),
    "sub": dict(hp=400, metal=90, energy=800, time=2500, v=2.0, mh=8, sw="armed", mobile=1, m="SUB3"),
    "hover": dict(hp=400, metal=90, energy=900, time=2500, v=3.0, mh=8, sw="armed", mobile=1, m="HOVER3"),
    "building": dict(hp=300, metal=60, energy=300, time=1500, v=0, mh=20, sw="", mobile=0),
    "turret": dict(hp=600, metal=90, energy=600, time=3000, v=0, mh=16, sw="armed", mobile=0),
    "factory": dict(hp=1500, metal=500, energy=1000, time=6000, v=0, mh=24, sw="factory", mobile=0),
}
FLYERS = ("air", "airbuilder", "transport")

ROSTER = {}  # name -> dict


def U(name, kind, **kw):
    d = dict(KINDS[kind])
    d.update(k=kind, fp=2, w=[], b=None, x={}, cat="")
    d.update(kw)
    d["name"] = name
    d["side"] = "ARM" if name.startswith("ARM") else "CORE"
    ROSTER[name] = d


def make_roster():
    for P in ("ARM", "COR"):
        U(P + "COM", "commander", w=["LASER", "DGUN"], fp=2, hp=3000,
          x=dict(energymake=300, metalmake=10, energystorage=5000, metalstorage=3000, candgun=1, cancapture=1, canreclamate=1,
                 cloakcost=100, cloakcostmoving=200, mincloakdistance=40, radardistance=700, sonardistance=300,
                 showplayername=1, commander=1, workertime=300, builddistance=200),
          explode="COMMANDER_BLAST", selfd="COMMANDER_SELFD", cat="COMMANDER KBOT MOBILE WEAPON NOTAIR NOTSUB")
        U(P + "SOLAR", "building", fp=3, hp=300, metal=0, energy=0, x=dict(energymake=20, energystorage=50, onoffable=1))
        U(P + "WIN", "building", hp=200, metal=40, energy=500, x=dict(windgenerator=1))
        U(P + "MEX", "building", hp=250, metal=50, energy=500, x=dict(extractsmetal=0.001, energyuse=3, metalstorage=50, onoffable=1))
        U(P + "MOHO", "building", fp=3, hp=800, metal=240, energy=2500, x=dict(extractsmetal=0.004, energyuse=25, onoffable=1))
        U(P + "MAKR", "building", hp=200, metal=1, energy=1200, x=dict(makesmetal=1, energyuse=60, onoffable=1))
        U(P + "FUS", "building", fp=4, hp=1500, metal=500, energy=5000, x=dict(energymake=1000, energystorage=200))
        U(P + "GEO", "building", fp=3, hp=1200, metal=300, energy=3000, x=dict(energymake=300, needgeo=1))
        U(P + "RAD", "building", hp=150, metal=30, energy=300, x=dict(radardistance=1500, energyuse=5, onoffable=1))
        U(P + "SONAR", "building", hp=150, metal=30, energy=300, water=1, x=dict(sonardistance=1500, energyuse=5, onoffable=1))
        U(P + "GATE", "building", fp=3, hp=2000, metal=500, energy=5000, x=dict(energyuse=50, onoffable=1))
        U(P + "DRAG", "building", fp=1, hp=3000, metal=10, energy=0, cat="BUILDING NOWEAPON WALL NOTAIR")
        U(P + "FDRAG", "building", fp=1, hp=3000, metal=10, energy=0, water=1, cat="BUILDING NOWEAPON WALL NOTAIR")
        U(P + "LLT", "turret", w=["LLTLASER"], x=dict(sightdistance=350))
        U(P + "HLT", "turret", w=["LLTLASER", "LASER"], hp=1000, fp=3, metal=250, energy=2500)
        U(P + "ASP", "building", fp=3, hp=500, metal=100, energy=1000, x=dict(isairbase=1), cat="BUILDING NOWEAPON PAD NOTAIR")
        U(P + "SILO", "turret", w=["NUKE"], fp=4, hp=2500, metal=1500, energy=15000, x=dict(sightdistance=300))
        # factories
        fx = dict(workertime=100, builddistance=200)
        fx2 = dict(workertime=200, builddistance=250)
        U(P + "LAB", "factory", fp=5, x=dict(fx), b=[])
        U(P + "ALAB", "factory", fp=6, hp=2500, metal=800, energy=4000, x=dict(fx2), b=[])
        U(P + "VP", "factory", fp=5, x=dict(fx), b=[])
        U(P + "AVP", "factory", fp=6, hp=2500, metal=800, energy=4000, x=dict(fx2), b=[])
        U(P + "AP", "factory", fp=5, x=dict(fx), b=[])
        U(P + "AAP", "factory", fp=6, hp=2500, metal=800, energy=4000, x=dict(fx2), b=[])
        U(P + "SY", "factory", fp=6, water=1, x=dict(fx), b=[])
        U(P + "ASY", "factory", fp=7, water=1, hp=2500, metal=800, energy=4000, x=dict(fx2), b=[])
        U(P + "HP", "factory", fp=5, x=dict(fx), b=[])
        U(P + "PLAT", "factory", fp=5, water=1, x=dict(fx), b=[])
        # builders
        bx = dict(workertime=80, builddistance=120, canreclamate=1, canassist=1, canrepair=1)
        U(P + "CK", "builder", b=[], x=dict(bx))
        U(P + "ACK", "builder", hp=900, metal=300, energy=3000, b=[], x=dict(bx, workertime=200, builddistance=140, cancapture=1),
          cat="KBOT MOBILE NOWEAPON NOTAIR LEVEL2")
        U(P + "CV", "builder", m="TANK2", v=1.4, hp=800, b=[], x=dict(bx))
        U(P + "CA", "airbuilder", b=[], x=dict(bx, cruisealt=100))
        U(P + "CSA", "airbuilder", b=[], x=dict(bx, cruisealt=100, waterline=1))
        U(P + "CH", "builder", m="HOVER3", v=2.5, b=[], x=dict(bx))
        U(P + "CS", "shipbuilder", b=[], x=dict(bx))
        U(P + "NECRO", "builder", b=[], x=dict(bx, canresurrect=1), explode="MEDIUM_UNITEX")
        # combat units
        U(P + "PW", "bot", w=["LASER"])
        U(P + "FLEA", "bot", w=["LASER"], hp=50, metal=15, v=4.0, fp=1)
        U(P + "AK", "bot", w=["LASER"])
        U(P + "ZEUS", "bot", w=["LIGHTNING"], hp=700, metal=200, energy=2000)
        U(P + "WAR", "bot", w=["LASER", "CANNON"], hp=900, metal=150, energy=1500)
        U(P + "FAST", "bot", w=["LASER"], v=3.5)
        U(P + "BRTHA", "bot", w=["ARTILLERY"], hp=400, metal=300, energy=3000, v=1.5)
        U(P + "ROCK", "bot", w=["ROCKET"], metal=60)
        U(P + "SPID", "bot", w=["EMP"], m="SPID3", v=2.4, hp=250)
        U(P + "PYRO", "bot", w=["FLAMETHROWER"], hp=700, metal=120, v=2.2)
        U(P + "STORM", "bot", w=["ROCKET"], hp=500, metal=100)
        U(P + "SPEC", "bot", w=["LASER"], x=dict(cloakcost=5, cloakcostmoving=15, mincloakdistance=30), hp=400)
        U(P + "KROG", "bot", w=["LASER", "PLASMA"], hp=9000, metal=2000, energy=20000, fp=4, v=1.2, m="KBOT3")
        U(P + "VADER", "bot", w=["KAMIKAZE"], hp=100, metal=40, x=dict(kamikaze=1, kamikazedistance=60), selfd="BIG_UNIT")
        U(P + "ROACH", "bot", w=["KAMIKAZE"], hp=100, metal=40, x=dict(kamikaze=1, kamikazedistance=60), selfd="BIG_UNIT")
        U(P + "FLASH", "tank", w=["CANNON"])
        U(P + "GATOR", "tank", w=["CANNON"])
        U(P + "STUMP", "tank", w=["CANNON"], hp=450)
        U(P + "BULL", "tank", w=["CANNON", "CANNON"], hp=1200, metal=200, energy=2000, fp=3, m="TANK3")
        U(P + "LATNK", "tank", w=["LASER"], hp=500)
        U(P + "FAV", "tank", w=["LASER"], hp=200, v=4.0)
        U(P + "YORK", "tank", w=["AAMISSILE"], hp=400)
        U(P + "SCRAM", "tank", w=["LASER"], hp=400, x=dict(radardistancejam=300, onoffable=1, energyuse=10))
        U(P + "ROCKO", "tank", w=["ROCKET"], hp=400)
        U(P + "THUND", "air", w=["BOMB"], hp=300, metal=90, x=dict(cruisealt=120))
        U(P + "PEEP", "air", w=["AIRGUN"], x=dict(cruisealt=100))
        U(P + "FINK", "air", w=["AIRGUN"], x=dict(cruisealt=100))
        U(P + "FIG", "air", w=["AIRGUN", "AAMISSILE"], hp=200, v=9.0, x=dict(cruisealt=100))
        U(P + "VENG", "air", w=["AIRGUN", "AAMISSILE"], hp=200, v=9.0, x=dict(cruisealt=100))
        U(P + "BRAWL", "air", w=["LASER", "ROCKET"], hp=500, v=5.0, x=dict(cruisealt=100, hoverattack=1))
        U(P + "ATLAS", "transport", x=dict(transportsize=3, transportcapacity=8, cruisealt=100))
        U(P + "VALK", "transport", x=dict(transportsize=3, transportcapacity=8, cruisealt=100))
        U(P + "THOVR", "hover", hp=500, x=dict(transportsize=3, transportcapacity=8), sw="transport armed")
        U(P + "TSHIP", "ship", hp=600, x=dict(transportsize=3, transportcapacity=8), sw="transport armed")
        U(P + "SUB", "sub", w=["TORPEDO"])
        U(P + "SUBK", "sub", w=["TORPEDO"], hp=700)
        U(P + "ROY", "ship", w=["NAVAL", "TORPEDO"], hp=1200, metal=250, energy=3000, fp=3, m="BOAT4")
        U(P + "MSHIP", "ship", w=["MISSILE"], hp=800, metal=200, energy=2500, fp=3, m="BOAT4")
        U(P + "CARRY", "ship", w=["ANTINUKE"], hp=3000, metal=1000, energy=8000, fp=4, m="BOAT4", x=dict(isairbase=1))
        U(P + "PT", "ship", w=["NAVAL"])
        U(P + "FMD", "turret", w=["ANTINUKE"], fp=3, hp=1500, metal=400, energy=4000, x=dict(antiweapons=1))
        U(P + "AMD", "turret", w=["ANTINUKE"], fp=3, hp=1500, metal=400, energy=4000, x=dict(antiweapons=1))
        U(P + "TOAST", "turret", w=["CANNON"], fp=3, hp=1500, metal=300, energy=3000)
        U(P + "INT", "turret", w=["ARTILLERY"], fp=4, hp=3000, metal=2500, energy=20000)
        U(P + "RL", "turret", w=["MISSILE"], fp=2, hp=500)
        U(P + "FLAK", "turret", w=["FLAK"], fp=3, hp=700, metal=200, energy=2000)
        U(P + "MINE1", "building", fp=1, hp=30, metal=10, energy=10, x=dict(stealth=1, kamikaze=1, kamikazedistance=40),
          selfd="SMALL_UNIT", cat="BUILDING NOWEAPON MINE NOTAIR")
    # who builds what (names that do not exist on a side are dropped)
    t1 = ["SOLAR", "WIN", "MEX", "MAKR", "RAD", "LLT", "DRAG", "LAB", "VP", "AP", "SY", "FMD", "AMD", "FLAK", "ASP", "SONAR", "HLT", "GEO"]
    t2 = ["MOHO", "FUS", "ALAB", "AVP", "AAP", "ASY", "HP", "PLAT", "GATE", "SILO", "TOAST", "INT", "RL", "FDRAG", "MINE1", "HLT"]
    builds = {
        "COM": t1[:14], "CK": t1 + ["ALAB"], "CV": t1, "CA": t1[:10], "CH": ["SOLAR", "WIN", "MEX", "HP", "LLT", "SY"],
        "CS": ["SY", "SONAR", "LLT", "FDRAG"], "CSA": ["PLAT", "SOLAR"], "ACK": t2 + t1[:6], "NECRO": ["SOLAR", "LLT"],
        "LAB": ["CK", "PW", "AK", "FLEA", "ROCK", "NECRO"],
        "ALAB": ["ACK", "ZEUS", "WAR", "FAST", "BRTHA", "SPID", "PYRO", "STORM", "SPEC", "KROG", "VADER", "ROACH", "NECRO"],
        "VP": ["CV", "FLASH", "GATOR", "STUMP", "FAV", "LATNK", "YORK", "ROCKO"], "AVP": ["CV", "BULL", "SCRAM", "LATNK", "YORK"],
        "AP": ["CA", "PEEP", "FINK", "FIG", "THUND", "ATLAS", "VALK"], "AAP": ["CA", "FIG", "VENG", "BRAWL", "ATLAS", "VALK", "THUND"],
        "SY": ["CS", "PT", "SUB", "TSHIP", "MSHIP"], "ASY": ["CS", "ROY", "SUBK", "CARRY", "MSHIP", "TSHIP"],
        "HP": ["CH", "THOVR"], "PLAT": ["CSA"],
    }
    for P in ("ARM", "COR"):
        for suffix, lst in builds.items():
            n = P + suffix
            if n in ROSTER:
                ROSTER[n]["b"] = [P + s for s in lst if P + s in ROSTER]


def fbi(u):
    n, k = u["name"], u["k"]
    mobile = u["mobile"]
    fly = k in FLYERS
    p3 = u["side"][:3]
    if u["cat"]:
        cat = u["cat"] if p3 in u["cat"].split() else p3 + " " + u["cat"]
    else:
        cat = " ".join([p3, "LEVEL1", "MOBILE" if mobile else "BUILDING", "WEAPON" if u["w"] else "NOWEAPON",
                        "VTOL" if fly else "NOTAIR", "NOTSUB"])
    f = [("UnitName", n), ("Version", 1), ("Side", u["side"]), ("Name", n.title()), ("Description", "Synthetic " + n),
         ("Category", cat), ("ObjectName", n), ("FootprintX", u["fp"]), ("FootprintZ", u["fp"]),
         ("BuildCostMetal", u["metal"]), ("BuildCostEnergy", u["energy"]), ("BuildTime", u["time"]), ("MaxDamage", u["hp"]),
         ("SightDistance", u["x"].get("sightdistance", 450 if k == "commander" else 260)), ("Corpse", n + "_DEAD"), ("SoundCategory", "%s_%s" % (u["side"], k.upper())),
         ("ExplodeAs", u.get("explode", "MEDIUM_UNITEX")), ("SelfDestructAs", u.get("selfd", "MEDIUM_UNIT")),
         ("DamageModifier", 1), ("IconType", "default"), ("HealTime", 20)]
    if mobile:
        f += [("MaxVelocity", u["v"]), ("Acceleration", 0.1), ("BrakeRate", 0.2), ("TurnRate", 600), ("bmcode", 1),
              ("CanMove", 1), ("CanStop", 1), ("CanAttack", 1 if u["w"] else 0), ("CanGuard", 1), ("CanPatrol", 1),
              ("MobileStandOrders", 1), ("StandingMoveOrder", 1), ("StandingFireOrder", 2), ("DefaultMissionType", "Standby")]
        if fly:
            f += [("CanFly", 1), ("CruiseAlt", 100), ("MaxSlope", 255), ("AttackRunLength", 100), ("ManeuverLeashLength", 640)]
        else:
            f += [("MovementClass", u["m"])]
        if k in ("ship", "shipbuilder", "sub"):
            f += [("WaterLine", 4)]
        if k == "hover":
            f += [("CanHover", 1)]
    else:
        f += [("YardMap", " ".join(["o" * u["fp"]] * u["fp"]))]
        if k == "factory":
            f += [("YardMap", " ".join(["c" * u["fp"]] * u["fp"]))]
        f += [("ActivateWhenBuilt", 1), ("CanAttack", 1 if u["w"] else 0)]
        if u.get("water"):
            f += [("MinWaterDepth", 12)]
    if u["b"] is not None:
        f += [("Builder", 1)]
        if "workertime" not in u["x"]:
            f += [("WorkerTime", 100)]
    for i, w in enumerate(u["w"][:3]):
        f += [("Weapon%d" % (i + 1), w)]
        bad = "NOTAIR" if w in ("AIRGUN", "AAMISSILE", "FLAK") else "VTOL"
        f += [(["wpri", "wsec", "wspe"][i] + "_badTargetCategory", bad)]
    if "NUKE" in u["w"] or "ANTINUKE" in u["w"]:
        f += [("CanStockpile", 1)]
    f += [kv for kv in u["x"].items() if kv[0] != "sightdistance"]
    return tdf([("UNITINFO", f)])


def make_units():
    sidedata = [
        ("SIDE0", [("name", "ARM"), ("nameprefix", "ARM"), ("commander", "ARMCOM"), ("font", "console"), ("fontselected", "console"),
                   ("metalcolor", 10), ("energycolor", 12)]),
        ("SIDE1", [("name", "CORE"), ("nameprefix", "COR"), ("commander", "CORCOM"), ("font", "console"), ("fontselected", "console"),
                   ("metalcolor", 10), ("energycolor", 12)]),
    ]
    canbuild, snd = [], set()
    for n, u in ROSTER.items():
        put("units/%s.FBI" % n, fbi(u))
        half = u["fp"] * 8 if u["k"] not in FLYERS else 8
        put("objects3d/%s.3DO" % n, model_for(half, u["mh"]))
        put("scripts/%s.COB" % n, cob_for(u["sw"] + (" builder" if u["b"] else "")))
        if u["b"]:
            canbuild.append((n, [("canbuild%d" % (i + 1), c) for i, c in enumerate(u["b"])]))
        snd.add("%s_%s" % (u["side"], u["k"].upper()))
    # the sides first, the CANBUILD section last (the core reads every root section as a side, up to five)
    put("gamedata/sidedata.tdf", tdf(sidedata + [("CANBUILD", canbuild)]))
    put("gamedata/sound.tdf", tdf([(n, [("select1", "select1"), ("ok1", "ok1"), ("arrived1", "arrived1"), ("cant1", "cant1")])
                                   for n in sorted(snd)]))
    # name, footprint, min water depth, max slope, max water slope
    cl = [("TANK2", 2, 0, 22, 10), ("KBOT2", 2, 0, 30, 15), ("TANK3", 3, 0, 20, 10), ("KBOT3", 4, 0, 30, 15),
          ("BOAT3", 3, 15, 255, 255), ("BOAT4", 4, 15, 255, 255), ("SUB3", 3, 40, 255, 255), ("HOVER3", 3, -10, 12, 255),
          ("SPID3", 3, 0, 255, 255)]
    secs = []
    for i, (nm, fp, mn, sl, wsl) in enumerate(cl):
        body = [("Name", nm), ("FootprintX", fp), ("FootprintZ", fp), ("MaxSlope", sl), ("MaxWaterSlope", wsl)]
        if nm.startswith(("BOAT", "SUB", "HOVER")):
            body += [("MinWaterDepth", mn), ("MaxWaterDepth", 255)]
        else:
            body += [("MaxWaterDepth", 25)]
        secs.append(("CLASS%d" % i, body))
    put("gamedata/moveinfo.tdf", tdf(secs))


# ---------------------------------------------------------------------------------------------------------------
# features
def make_features():
    corp = {"ARM": [], "COR": []}
    heaps = []
    for n, u in ROSTER.items():
        body = [("world", "All Worlds"), ("description", "Wreckage of " + n), ("category", "corpses"),
                ("object", "wreck"), ("footprintx", u["fp"]), ("footprintz", u["fp"]), ("height", 8), ("damage", 400),
                ("metal", int(u["metal"] * 0.5)), ("energy", 0), ("reclaimable", 1), ("autoreclaimable", 1), ("blocking", 1),
                ("featuredead", n + "_HEAP"), ("featurereclamate", "smudge01"), ("sparktime", 5),
                ("flamable", 1), ("hitdensity", 5)]
        corp[n[:3]].append((n + "_DEAD", body))
        heaps.append((n + "_HEAP", [("world", "All Worlds"), ("description", "Heap"), ("category", "heaps"), ("object", "heap"),
                                    ("footprintx", u["fp"]), ("footprintz", u["fp"]), ("height", 4), ("damage", 200),
                                    ("metal", int(u["metal"] * 0.25)), ("reclaimable", 1), ("autoreclaimable", 1),
                                    ("blocking", 0)]))
    put("features/Corpses/arm_corpses.tdf", tdf(corp["ARM"]))
    put("features/Corpses/core_corpses.tdf", tdf(corp["COR"]))
    put("features/Corpses/heaps.tdf", tdf(heaps))
    put("features/All Worlds/misc.tdf", tdf([
        ("smudge01", [("world", "All Worlds"), ("description", "Scorch mark"), ("category", "misc"), ("filename", "rocks"),
                      ("seqname", "rock1"), ("footprintx", 1), ("footprintz", 1), ("height", 1), ("animating", 0),
                      ("autoreclaimable", 0), ("nodisplayinfo", 1)]),
        ("SlateVent02", [("world", "Slate"), ("description", "Geothermal vent"), ("category", "vents"), ("filename", "rocks"),
                         ("seqname", "rock1"), ("footprintx", 3), ("footprintz", 3), ("height", 1), ("geothermal", 1),
                         ("indestructible", 1), ("energy", 0), ("metal", 0), ("nodisplayinfo", 1), ("autoreclaimable", 0)]),
        ("MetalSpot", [("world", "All Worlds"), ("description", "Metal deposit"), ("category", "metal"), ("filename", "rocks"),
                       ("seqname", "rock1"), ("footprintx", 2), ("footprintz", 2), ("height", 1), ("damage", 100000),
                       ("metal", 80), ("energy", 0), ("indestructible", 1), ("reclaimable", 0), ("blocking", 0),
                       ("autoreclaimable", 0), ("nodisplayinfo", 1)]),
    ]))
    put("features/Green/bush.tdf", tdf([
        ("Bush1", [("world", "Green"), ("description", "Bush"), ("category", "bushes"), ("filename", "trees"),
                   ("seqname", "tree1s"), ("footprintx", 1), ("footprintz", 1), ("height", 8), ("damage", 10), ("metal", 8),
                   ("energy", 4), ("reclaimable", 1), ("autoreclaimable", 1), ("blocking", 0), ("flamable", 1), ("sparktime", 3)])]))
    put("features/Green/trees.tdf", tdf([
        ("Tree1", [("world", "Green"), ("description", "Tree"), ("category", "trees"), ("filename", "trees"),
                   ("seqname", "tree1"), ("seqnameshad", "tree1s"), ("seqnameburn", "tree1b"), ("seqnamedie", "tree1d"),
                   ("animating", 0), ("footprintx", 1), ("footprintz", 1), ("height", 24), ("damage", 50), ("metal", 0),
                   ("energy", 25), ("reclaimable", 1), ("autoreclaimable", 1), ("flamable", 1), ("blocking", 1),
                   ("sparktime", 6), ("featuredead", "Tree1_burnt"), ("hitdensity", 5)]),
        ("Tree1_burnt", [("world", "Green"), ("description", "Burnt tree"), ("category", "trees"), ("filename", "trees"),
                         ("seqname", "tree1b"), ("footprintx", 1), ("footprintz", 1), ("height", 12), ("damage", 20),
                         ("reclaimable", 1)]),
        ("Rock1", [("world", "Green"), ("description", "Rock"), ("category", "rocks"), ("filename", "rocks"),
                   ("seqname", "rock1"), ("footprintx", 2), ("footprintz", 2), ("height", 20), ("damage", 500), ("metal", 20),
                   ("energy", 0), ("reclaimable", 1), ("blocking", 1), ("indestructible", 0), ("autoreclaimable", 1),
                   ("hitdensity", 90)]),
    ]))
    put("anims/trees.gaf", gaf_of(["tree1", "tree1s", "tree1b", "tree1d"], 24, 40, 1))
    put("anims/rocks.gaf", gaf_of(["rock1"], 32, 24, 1))
    put("objects3d/wreck.3DO", model_for(10, 4))
    put("objects3d/heap.3DO", model_for(10, 2))


# ---------------------------------------------------------------------------------------------------------------
def make_misc():
    # the line of sight tables (los_radar.md, "The line of sight tables"): table t (from 1) is used by sights of 32 * (t + 1)
    # units and holds rays that cover a disc of radius t cells of the 32-unit height grid.  The four modes of a line are the line
    # turned by 0, 90, 180 and 270 degrees, so the lines cover a quarter turn: one ray to each cell of the edge of a square.
    nt = 36
    secs = [("TABLEINFO", [("numtables", nt)])]
    for t in range(1, nt + 1):
        lines = []
        for e in range(0, t + 1):  # to (t, e): steps (j, round(j * e / t))
            pts = [(j, (2 * j * e + t) // (2 * t)) for j in range(1, t + 1)]
            lines.append(pts)
        for e in range(0, t):  # to (e, t)
            pts = [((2 * j * e + t) // (2 * t), j) for j in range(1, t + 1)]
            lines.append(pts)
        body = [("numlines", len(lines))]
        for i, pts in enumerate(lines):
            body.append(("line%d" % (i + 1), "%d, %s" % (len(pts), ", ".join("%d, %d" % p for p in pts))))
        secs.append(("TABLE%d" % t, body))
    put("gamedata/los.tdf", tdf(secs))
    put("ai/default.txt", "// synthetic ai profile\nplan any hard\n"
        "weight ARMSOLAR 1.5\nweight CORSOLAR 1.5\nweight ARMMEX 2\nweight CORMEX 2\nweight ARMLAB 1.2\nweight CORLAB 1.2\n"
        "limit ARMLAB 2\nlimit CORLAB 2\nlimit ARMRAD 1\nlimit CORRAD 1\n")
    pal = bytearray()
    for i in range(256):
        pal += bytes([i, (i * 3) & 255, (255 - i) & 255, 0])
    put("palettes/palette.pal", bytes(pal))
    put("palettes/pal1.pal", bytes(pal))
    put("palettes/guipal.pal", bytes(pal))
    # a bitmap font: height 8, codes 32 to 255, every glyph a 6 x 8 box; and a PCX picture for the load screen
    first, gh, gw = 32, 8, 6
    gbits = bytes([0xFC, 0x86, 0x61, 0xA8, 0x1A, 0x86])  # 6 x 8 bits
    glyph = bytes([gw]) + gbits
    table = b"".join(struct.pack("<H", 4 + 2 * (256 - first) + (c - first) * len(glyph)) for c in range(first, 256))
    put("fonts/console.fnt", bytes([gh, 0, 6, first]) + table + glyph * (256 - first))
    put("fonts/small.fnt", bytes([gh, 0, 6, first]) + table + glyph * (256 - first))
    w, hgt = 64, 48
    body = bytearray()
    for y in range(hgt):
        row = bytes((x + y) % 200 + 16 for x in range(w))
        for b in row:  # the RLE of PCX: a byte 0xC0 or above is a count, so those values are escaped
            body += bytes([0xC1, b]) if b >= 0xC0 else bytes([b])
    hdr = struct.pack("<BBBBHHHHHH48sBBHHHH54s", 10, 5, 1, 8, 0, 0, w - 1, hgt - 1, 72, 72, b"\0" * 48, 0, 1, w, 1, 0, 0, b"\0" * 54)
    put("bitmaps/loadgame2bg.PCX", bytes(hdr) + bytes(body) + b"\x0c" + b"".join(bytes([i, (i * 3) & 255, 255 - i]) for i in range(256)))


def build(out, loose=False, all_maps=False, scen=SCEN_DIR):
    info = scan_scenarios(scen) if os.path.isdir(scen) else {}
    maps = MAPS if all_maps else MAPS[:1]
    for name, n, style in maps:
        make_map(name, n, style, info.get(name))
    make_weapons()
    make_roster()
    make_units()
    make_features()
    make_misc()
    os.makedirs(out, exist_ok=True)
    if os.listdir(out):
        sys.exit("%s is not empty" % out)
    tree, hpi_files = {}, {}
    for path, data in FILES.items():
        if (not loose) or path.startswith("weapons/"):
            hpi_files[path] = data
        else:
            dst = os.path.join(out, path)
            os.makedirs(os.path.dirname(dst), exist_ok=True)
            with open(dst, "wb") as fh:
                fh.write(data)

    def mk(d, parts, data):
        if len(parts) == 1:
            d[parts[0]] = ff.File(parts[0], data)
        else:
            mk(d.setdefault(parts[0], {}), parts[1:], data)

    for path, data in sorted(hpi_files.items()):
        mk(tree, path.split("/"), data)

    def conv(d):
        return [ff.Dir(name, conv(v)) if isinstance(v, dict) else v for name, v in d.items()]

    with open(os.path.join(out, "fake.hpi"), "wb") as fh:
        fh.write(ff.archive(conv(tree)))
    print("wrote %d files (%d in fake.hpi), %d unit types, %d maps to %s" % (len(FILES), len(hpi_files), len(ROSTER), len(maps), out))


if __name__ == "__main__":
    args = sys.argv[1:]
    scen = SCEN_DIR
    if "--scenarios" in args:
        i = args.index("--scenarios")
        scen = args[i + 1]
        del args[i:i + 2]
    flags = [a for a in args if a.startswith("--")]
    args = [a for a in args if not a.startswith("--")]
    if len(args) != 1:
        sys.exit(__doc__)
    build(args[0], "--loose" in flags, "--all-maps" in flags, scen)
