"""_selfcheck.py GAMEDIR -- reads the fake game directory back the way the spec says the module reads it.

Checks: the unit table (FBI definitions sorted by UnitName: the stored indices), the 3DO walk with the COB's swaps (the
stored piece lists), the root piece box, the TNT header and attribute table, the OTA schema, the palettes and the
GAF entries of the stored lists. Run with python3 -I.
"""
import sys, os, re, json, struct
from pathlib import Path

HERE = Path(__file__).resolve().parent
root = Path(sys.argv[1])
L = json.load(open(HERE / 'learned.json'))
fails = 0


def check(cond, msg):
    global fails
    if not cond:
        fails += 1
        print('FAIL', msg)


def find(path):
    p = root
    for part in path.replace('\\', '/').split('/'):
        hit = [e for e in os.listdir(p) if e.lower() == part.lower()]
        if not hit:
            return None
        p = p / hit[0]
    return p


def tdf_keys(text):
    return {m[1].lower(): m[2] for m in re.finditer(r'(\w+)\s*=\s*([^;]*);', text)}


# unit table
defs = []
for f in sorted(os.listdir(root / 'units')):
    k = tdf_keys((root / 'units' / f).read_text('latin-1'))
    c = k['copyright']
    defs.append((k['unitname'].lower(), k))
    check(c[:10] + '0000' + c[14:] == 'Copyright 0000 Humongous Entertainment. All rights reserved.', f'copyright of {f}')
defs.sort(key=lambda d: d[0])
for name, t in L['types'].items():
    check(defs[t['def'] - 1][0] == name, f'unit {t["def"]} is {defs[t["def"] - 1][0]}, want {name}')


import json as _json
BOXES = _json.load(open(Path(__file__).parent / 'boxes.json')) if (Path(__file__).parent / 'boxes.json').exists() else {}


# 3DO walk
def read_3do(b):
    out = []

    def piece(at):
        w = struct.unpack_from('<13i', b, at)
        name = b[w[7]:b.index(b'\0', w[7])].decode() if w[7] else None
        verts = [struct.unpack_from('<iii', b, w[9] + 12 * i) for i in range(w[1])]
        out.append((name, w[4:7], verts))
        if w[12]:
            piece(w[12])
        if w[11]:
            piece(w[11])
    piece(0)
    return out


for name, t in L['types'].items():
    pcs = read_3do((find(f'objects3d/{t["model"]}.3do')).read_bytes())
    names = [p[0] for p in pcs]
    cobb = find(f'scripts/{name}.cob').read_bytes()
    h = struct.unpack_from('<11i', cobb)
    cobn = [cobb[o:cobb.index(b'\0', o)].decode() for o in struct.unpack_from('<%di' % h[2], cobb, h[8])]
    for i, n in enumerate(cobn):
        j = next((j for j in range(i, len(names)) if (names[j] or '').lower() == n.lower()), None)
        if j is not None:
            names[i], names[j] = names[j], names[i]
    check(names == t['pieces'], f'{name}: pose list {names} want {t["pieces"]}')
    check(len(cobn) == t['cob'], f'{name}: cob pieces {len(cobn)} want {t["cob"]}')
    root_v = pcs[0][2]
    bx = BOXES.get(t['model'])
    if bx:   # the extent learned from the stored selection boxes (the file's z is the negative of the model's)
        want = (bx['lo'][0], bx['hi'][0], -bx['hi'][1], -bx['lo'][1])
        check((min(v[0] for v in root_v), max(v[0] for v in root_v), min(v[2] for v in root_v), max(v[2] for v in root_v)) == want, f'{name}: root box')
    else:
        check(len(root_v) > 2 and min(v[0] for v in root_v) == -1048576 and max(v[2] for v in root_v) == 1048576, f'{name}: root box')

# TNT
b = find('maps/The Pass.tnt').read_bytes()
hd = struct.unpack_from('<16I', b)
check(hd[0] == 0x2000 and hd[1] == 224 and hd[2] == 102, 'tnt header')
attr = hd[4]
check(b[attr + 4 * (1 + 2 * 224)] >= 0, 'attr')
nf = hd[7]
names = [b[hd[8] + 132 * i + 4:b.index(b'\0', hd[8] + 132 * i + 4)].decode() for i in range(nf)]
check(names == ['RockMetal3', 'Tree1', 'Tree2', 'Tree3', 'Tree4', 'Tree6', 'Tree5'], f'tnt names {names}')
cnt = 0
for cx, cz, fi in L['features']:
    o = attr + 4 * (cz * 224 + cx)
    check(b[o + 1] | b[o + 2] << 8 == fi, f'feature at {cx},{cz}')
    cnt += 1
check(hd[11] == 1 and struct.unpack_from('<II', b, hd[10]) == (252, 252), 'minimap block')
# minimap -> radar picture through ALP
alp = find('palettes/palette.alp').read_bytes()
mw = 252
m = b[hd[10] + 8:]
pix = bytes.fromhex(L['radar']['hex'])
ok = True
for r in range(L['radar']['h']):
    for c in range(L['radar']['w']):
        p1 = alp[m[2 * r * mw + 2 * c] << 8 | m[2 * r * mw + 2 * c + 1]]
        p2 = alp[m[(2 * r + 1) * mw + 2 * c] << 8 | m[(2 * r + 1) * mw + 2 * c + 1]]
        if alp[p1 << 8 | p2] != pix[r * L['radar']['w'] + c]:
            ok = False
check(ok, 'RADAR PICTURE from the minimap block')
# OTA
ota = find('maps/The Pass.ota').read_text('latin-1')
check('StartPos1' in ota and 'Network 1' in ota and 'lavaworld=0' in ota, 'ota')
# palettes
pal = find('palettes/palette.pal').read_bytes()
gp = find('palettes/guipal.pal').read_bytes()
ui = []
for n in range(16):
    best = min(range(256), key=lambda i: (sum(abs(gp[4 * n + k] - pal[4 * i + k]) for k in range(3)), i))
    ui.append(best)
check(ui == [0, 4, 2, 6, 213, 5, 203, 85, 90, 9, 233, 32, 211, 253, 194, 255], f'UiColour {ui}')


# GAF entries
def gaf_entries(b):
    n = struct.unpack_from('<I', b, 4)[0] & 0xffff
    out = {}
    for i in range(n):
        at = struct.unpack_from('<I', b, 12 + 4 * i)[0]
        cnt = struct.unpack_from('<H', b, at)[0]
        nm = b[at + 8:b.index(b'\0', at + 8)].decode()
        out.setdefault(nm.lower(), (nm, cnt, b[at + 2]))
    return out


for file, ents in L['gafs'].items():
    p = find(file)
    check(p is not None, f'{file} missing')
    if p is None:
        continue
    g = gaf_entries(p.read_bytes())
    for e, top in ents.items():
        check(e.lower() in g and g[e.lower()][1] > top, f'{file}:{e} frames')
print('selfcheck:', 'ok' if not fails else f'{fails} failures')
sys.exit(1 if fails else 0)
