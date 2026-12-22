import sys as _s, os as _o; _s.path.insert(0, _o.path.dirname(_o.path.abspath(__file__)))
"""learn_game.py -- what the 14 stored display lists and their recordings say of the game's data (The Pass).

Writes tools/fake/learned.json:
  types    {unit type: {"def": unitDefIndex, "model": 3DO name, "pieces": [piece names in the item's order], "cob": COB piece count}}
  defs     {unitDefIndex (string): unit type or null}  every index a stored view uses
  heights  {"cx,cz": height byte}  cells where a unit of a stored view stands (its whole `y`)
  features [[cellX, cellZ, featureIndex]]  the first view's feature rows (the map's own features)
  starts   {owner: [x, z]}  where each player's commander stands in the first view (whole pixels)
  radar    {"w": 126, "h": 53, "hex": ...}  the RADAR PICTURE the lists give
  gafs     {file: {entry: highest frame seen}}  every GAF picture the lists name (entry names unescaped)
  models   {model: [piece names]}  the pieces debris and projectile items name
  sea      the view's seaLevel
Needs python3 -I and the kit in /data.
"""
import sys, os, glob, lzma, json, re, struct, collections
sys.path.insert(0, '/data/tools')
import presentationrec as pr
import viewblock as vb
from pathlib import Path

HERE = os.path.dirname(os.path.abspath(__file__))
PL = vb.layouts()['ViewPlayer'].size
HS = vb.header_size()


def unesc(s):
    return re.sub(r'%([0-9A-Fa-f]{2})', lambda m: chr(int(m[1], 16)), s)


def main():
    types = {}
    defs = {}
    heights = collections.defaultdict(collections.Counter)
    features = {}
    starts = {}
    radar = None
    gafs = collections.defaultdict(lambda: collections.defaultdict(int))
    models = collections.defaultdict(set)
    sea = 0
    for path in __import__('lists').pass_lists():
        scen = os.path.basename(path)[:-7]
        data = pr.load(Path(f'/data/reference/presentation/{scen}/presentation.bin.xz'))
        head = pr.header(data)
        views = {}
        first = True
        for f in pr.frames(data):
            if f.view is None:
                continue
            v = f.view
            views[f.number] = v
            n = struct.unpack_from('<I', v, 52)[0]
            if first:
                first = False
                sea = struct.unpack_from('<i', v, 36)[0]
                for t, at, nn, sz in vb.runs(v):
                    if t == 'features':
                        for i in range(nn):
                            cx, cz, fi = struct.unpack_from('<HHH', v, at + i * sz)
                            features[(cx, cz)] = fi
            for i in range(n):
                b = HS + 10 * PL + i * 84
                uid, d = struct.unpack_from('<HH', v, b)
                owner, rel, grp, ground = struct.unpack_from('<BBBB', v, b + 4)
                x, y, z = struct.unpack_from('<iii', v, b + 20)
                defs.setdefault(d, None)
                if ground:
                    heights[((x >> 16) >> 4, (z >> 16) >> 4)][round(y / 65536)] += 1
                if first is False and f.number <= 4 and d in (34, 167) and owner not in starts:
                    starts[owner] = [x >> 16, z >> 16]
        frame = None

        for l in lzma.open(path, 'rt', encoding='latin-1'):
            if l.startswith('frame '):
                frame = int(l.split()[1])
                continue
            if l.startswith('picture @RADAR%20PICTURE:') and radar is None:
                p = l.rstrip('\n').split(' ')
                m = re.match(r'@RADAR%20PICTURE:(\d+)x(\d+):', p[1])
                radar = {'w': int(m[1]), 'h': int(m[2]), 'hex': p[5]}
                continue
            p = l.rstrip('\n').split(' ')
            k = p[0]
            if k in ('model', 'cargo'):
                typ, model, key = p[6], p[7], p[20]
                if key.startswith('f') or frame not in views:
                    continue
                v = views[frame]
                n = struct.unpack_from('<I', v, 52)[0]
                for i in range(n):
                    b = HS + 10 * PL + i * 84
                    uid, d = struct.unpack_from('<HH', v, b)
                    if uid == int(key):
                        pc = struct.unpack_from('<I', v, b + 52)[0]
                        t = types.setdefault(typ, {'def': d, 'model': model, 'pieces': [q.split(',')[0] for q in p[23:]], 'cob': pc})
                        defs[d] = typ
                        break
            elif k in ('debris', 'projectile'):
                m, _, pc = unesc(p[6]).partition(':')
                models[m].add(pc)
            names = []
            if k.startswith('sprite') or k in ('lens', 'quad', 'shard'):
                names = [p[6]]
            elif k == 'cursor':
                names = [p[1]]
            for nme in names:
                m = re.match(r'^(.*?\.gaf):(.*?)(?::(\d+))?(?::(-?\d+),(-?\d+))?$', nme)
                if m and not nme.startswith(('@', 'target:', '#')):
                    e = unesc(m[2])
                    fr = int(m[3]) if m[3] is not None else 0
                    gafs[m[1]][e] = max(gafs[m[1]][e], fr)
    h = {}
    for (cx, cz), c in heights.items():
        h[f'{cx},{cz}'] = c.most_common(1)[0][0]
    out = {
        'types': types,
        'defs': {str(k): v for k, v in sorted(defs.items())},
        'heights': h,
        'features': sorted([cx, cz, fi] for (cx, cz), fi in features.items()),
        'starts': {str(k): v for k, v in sorted(starts.items())},
        'radar': radar,
        'gafs': {f: dict(e) for f, e in gafs.items()},
        'models': {m: sorted(p) for m, p in models.items()},
        'sea': sea,
    }
    json.dump(out, open(os.path.join(HERE, 'fake', 'learned.json'), 'w'), indent=0, sort_keys=True)
    print(f'{len(types)} unit types, {len(defs)} definition indices, {len(h)} heights, {len(features)} features, starts {starts}')


if __name__ == '__main__':
    main()
