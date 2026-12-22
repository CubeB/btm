"""learn_sizes2.py -- adds to tools/fake/picsizes.json the picture sizes that the stored lists show on layer targets (learn_sizes.py reads
`screen` only): for a sprite item whose left and top edges are inside its target (x0 and y0 above 0) the area is the picture's rectangle
unless the item is clipped on the right or below, so the most voted width and height win. Never overrides a size already learned.
Run with python3 -I."""
import glob, json, lzma, collections, os
SPR = {'sprite', 'sprite_opaque', 'sprite_blend', 'sprite_gray', 'sprite_shadow', 'sprite_lit', 'sprite_erase', 'lens'}
HERE = os.path.dirname(os.path.abspath(__file__))
V = collections.defaultdict(lambda: [collections.Counter() for _ in range(4)])
for path in sorted(glob.glob('/data/reference/displaylists/*.txt.xz')):
    for l in lzma.open(path, 'rt', encoding='latin-1'):
        if not l.startswith('sprite'):
            continue
        p = l.rstrip('\n').split(' ')
        if p[0] not in SPR or len(p) < 9:
            continue
        try:
            x0, y0, x1, y1 = map(int, p[2:6]); x, y = int(p[7]), int(p[8])
        except ValueError:
            continue
        if x0 <= 0 or y0 <= 0:
            continue
        v = V[p[6]]
        v[0][x1 - x0] += 1; v[1][y1 - y0] += 1; v[2][x - x0] += 1; v[3][y - y0] += 1
f = os.path.join(HERE, 'fake', 'picsizes.json')
cur = json.load(open(f))
add = 0
for pic, v in V.items():
    if pic in cur:
        continue
    cur[pic] = [v[0].most_common(1)[0][0], v[1].most_common(1)[0][0], v[2].most_common(1)[0][0], v[3].most_common(1)[0][0]]
    add += 1
json.dump(cur, open(f, 'w'), sort_keys=True)
print(add, 'added;', len(cur), 'sizes')
