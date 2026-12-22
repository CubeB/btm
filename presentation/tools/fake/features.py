"""features: the feature definitions of The Pass (4.B.2, 4.B.4) and what the stored lists say of the map's heights.

`features/trees.tdf`, `rocks.tdf` and `smudges.tdf` define the features whose pictures the 14 stored lists show (tools/learn_features.py
wrote fake/features.json: the picture group of each feature index, found by the rule of 4.B.4 from the views' rows and the lists'
items). The indices of the table (4.B.2) are those of the views: the map's seven names are 0 to 6, and the unit types'
`Corpse` keys fill the table from 7 up, one name for each unit type in the order of the unit type table; the names that the
lists need at 231 (`Smudge01`), 233, 235 and at the targets of the trees' `featuredead` are put at their indices by the
corpse of the unit type with the number `index - 6`.

Heights: the 2x2 sums under every feature the lists show give its shade (`sum >> 3`, 4.B.4), so the map's height grid is solved
to agree with them where a unit of the stored views stands (those cells are kept).
"""
import json
from pathlib import Path

HERE = Path(__file__).parent

# map feature index -> (name, footprint, height, pictures, the dying sequence)
TREES = {1: 'Tree1', 2: 'Tree2', 3: 'Tree3', 4: 'Tree4', 5: 'Tree6', 6: 'Tree5'}
DIE = {'Tree1': 'treeboom', 'Tree2': 'treeboom', 'Tree3': 'treeboom', 'Tree4': 'treeboom', 'Tree6': 'Conifboom', 'Tree5': 'Conifboom'}
# table index of the features that are not the map's own, and the definition each has
EXTRA = {231: 'Smudge01', 233: 'Smudge02', 235: 'Smudge03'}
# a feature drawn as a model (4.B.8): the Corak's corpse of `view-overlays` (index 321 in its views)
MODELS = {321: ('corak_heap', '2x2c')}


def defs_json():
    return json.load(open(HERE / 'features.json'))


def build(ctx):
    d = defs_json()['defs']
    trees, rocks = [], []
    for idx, name in TREES.items():
        e = d[str(idx)]
        trees.append((name, [('filename', 'trees'), ('seqname', e['seq']), ('seqnameshad', e['shad']), ('seqnamedie', DIE[name]),
                             ('footprintx', 1), ('footprintz', 1), ('height', 40), ('shadtrans', e['shadtrans']), ('animtrans', e['animtrans']),
                             ('animating', 0)]))
    ctx.write('features/trees.tdf', ctx.tdf(trees))
    e = d['0']
    ctx.write('features/rocks.tdf', ctx.tdf([('RockMetal3', [('filename', 'rocks'), ('seqname', e['seq']), ('footprintx', 3),
                                                               ('footprintz', 3), ('height', 4), ('indestructible', 1), ('metal', 223)])]))
    sm = []
    for idx, name in EXTRA.items():
        e = d[str(idx)]
        sm.append((name, [('filename', 'trees'), ('seqname', e['seq']), ('footprintx', 1), ('footprintz', 1), ('height', 0),
                          ('animtrans', e['animtrans'])]))
    ctx.write('features/smudges.tdf', ctx.tdf(sm))
    ctx.write('features/corpses.tdf', ctx.tdf([(name, [('object', obj), ('footprintx', 2), ('footprintz', 2), ('height', 4)])
                                                for name, obj in MODELS.values()]))
    for name, obj in MODELS.values():
        ctx.model3do(obj, ['base'], 16 * 65536, 4 * 65536)


def finish(ctx):
    # the table: corpse names so that the indices of 4.B.2 step 3 are those of the views
    n = max(ctx.units)
    for j in range(1, n + 1):
        idx = j + 6
        name = EXTRA.get(idx) or (MODELS[idx][0] if idx in MODELS else 'Feat%03d' % idx)
        ctx.units[j].fbi['Corpse'] = name
    solve_heights(ctx)


def solve_heights(ctx):
    m = ctx.maps['The Pass']
    W, H = m.width, m.height
    sh = defs_json()['shades']
    fixed = set()  # the units' own heights are not the cells' (the ground is interpolated): they only give the start
    g = m.heights
    cons = []
    for cx, cz, shade, n, _all in sh:
        cells = [(cx, cz), (cx + 1, cz), (cx, cz + 1), (cx + 1, cz + 1)]
        cons.append((cells, shade * 8, shade * 8 + 7))
    seen = {(c[0], c[1]) for c in sh}
    for cx, cz, lo, hi in defs_json().get('bounds', []):
        if (cx, cz) not in seen:   # a feature the list does not show: its shade keeps it off the view (a bound, not a value)
            cons.append(([(cx, cz), (cx + 1, cz), (cx, cz + 1), (cx + 1, cz + 1)], lo * 8, hi * 8 + 7))
    # real-valued relaxation to the middle of each sum's interval, then rounding and a repair by whole steps
    f = {}
    for cells, lo, hi in cons:
        for c in cells:
            f.setdefault(c, float(g[c[1]][c[0]]))
    for _ in range(3000):
        for cells, lo, hi in cons:
            s = sum(f[c] for c in cells)
            mid = (lo + hi) / 2.0
            if abs(s - mid) > 3.0:
                d = (mid - s) / 4.0
                for c in cells:
                    f[c] = max(0.0, min(255.0, f[c] + d))
    for (x, z), v in f.items():
        g[z][x] = int(round(v))
    for _ in range(2000):
        bad = 0
        for cells, lo, hi in cons:
            s = sum(g[z][x] for x, z in cells)
            if lo <= s <= hi:
                continue
            bad += 1
            tgt = lo if s < lo else hi
            delta = tgt - s
            step = 1 if delta > 0 else -1
            for x, z in cells:
                if delta == 0:
                    break
                if 0 <= g[z][x] + step <= 255:
                    g[z][x] += step
                    delta -= step
        if not bad:
            break
    ctx.heights_unsolved = bad
    print("heights: constraints", len(cons), "unsolved", bad)
