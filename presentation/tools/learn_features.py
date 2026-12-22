import sys as _s, os as _o; _s.path.insert(0, _o.path.dirname(_o.path.abspath(__file__)))
"""learn_features.py -- what the 14 stored display lists say of the feature definitions of The Pass.

For frames of the 14 recordings (every STEP-th frame with a view and a terrain item) each drawn row of the view's `features`
is matched with the stored sprite items by the rule of 4.B.4: x = fx * 8 + (cx + 8) * 16 - scrollX, and y = fz * 8 - shade +
(cz + 2) * 16 - scrollY with shade in 0..127 (fz is taken equal to fx). The (feature index, group of items at that origin)
pair that most rows agree on is the feature's picture: a group of two items is shadow then picture.

Writes tools/fake/features.json:
  defs   {featureIndex: {file, seq, shad, shadtrans, animtrans, fx, votes, rows}}   (names as the lists spell them)
  shades [[cx, cz, shade]]  one entry for each (anchor cell, observed shade): the 2x2 height sums the lists imply
Needs python3 -I and the kit in /data.
"""
import sys, os, glob, lzma, json, re, struct, collections
sys.path.insert(0, '/data/tools')
import presentationrec as pr
import viewblock as vb
from pathlib import Path

HERE = os.path.dirname(os.path.abspath(__file__))
STEP = int(os.environ.get('STEP', '7'))
FOG = ('anims/fog.gaf',)


def unesc(s):
    return re.sub(r'%([0-9A-Fa-f]{2})', lambda m: chr(int(m[1], 16)), s)


def frames_of(path):
    cur = None
    out = {}
    for l in lzma.open(path, 'rt', encoding='latin-1'):
        l = l.rstrip('\n')
        if l.startswith('frame '):
            cur = {'items': [], 'terrain': None}
            out[int(l.split()[1])] = cur
        elif cur is not None:
            p = l.split(' ')
            if p[0] == 'terrain' and p[1] == 'screen':
                cur['terrain'] = (int(p[-2]), int(p[-1]))
            elif p[0] in ('sprite', 'sprite_blend') and p[1] == 'screen' and not p[6].startswith(('anims/fog.gaf', '@', 'target:')):
                m = re.match(r'^(.*?\.gaf):(.*?):(\d+)$', p[6])
                if m:
                    cur['items'].append((p[0], m[1], unesc(m[2]), int(m[3]), int(p[7]), int(p[8])))
    return out


def main():
    votes = collections.defaultdict(collections.Counter)   # idx -> {(fx, group): n}
    rowsn = collections.Counter()
    shades = collections.defaultdict(collections.Counter)
    obs = []
    for path in __import__('lists').pass_lists():
        scen = os.path.basename(path)[:-7]
        lists = frames_of(path)
        data = pr.load(Path(f'/data/reference/presentation/{scen}/presentation.bin.xz'))
        k = 0
        for f in pr.frames(data):
            v = f.view
            if v is None or f.number not in lists or lists[f.number]['terrain'] is None:
                continue
            k += 1
            if k % STEP:
                continue
            sx, sy = lists[f.number]['terrain']
            items = lists[f.number]['items']
            by = collections.defaultdict(list)
            for it in items:
                by[(it[4], it[5])].append(it)
            for t, at, nn, sz in vb.runs(v):
                if t != 'features':
                    continue
                for i in range(nn):
                    cx, cz, fi, fr, sfr, model, drawn, x, y, z, rx, ry, rz, spot = struct.unpack_from('<HHHHHBBiiihhhH', v, at + i * sz)
                    if not drawn or spot or model:
                        continue
                    if not (sx // 16 - 10 <= cx < sx // 16 + 34 and sy // 16 - 16 <= cz < sy // 16 + 42):
                        continue
                    rowsn[fi] += 1
                    for fx in range(0, 9):
                        ox = fx * 8 + (cx + 8) * 16 - sx
                        for (ix, iy), grp in by.items():
                            if ix != ox:
                                continue
                            dy = iy + sy - (cz + 2) * 16
                            shade = fx * 8 - dy
                            if 0 <= shade < 128:
                                key = (fx, tuple((g[0], g[1], g[2], g[3]) for g in grp))
                                votes[fi][key] += 1
                                obs.append((fi, cx, cz, fx, shade, key))
    defs = {}
    for fi, c in sorted(votes.items()):
        (fx, grp), n = c.most_common(1)[0]
        shad = None
        pic = grp[-1]
        if len(grp) == 2:
            shad = grp[0]
        d = {'file': re.sub(r'^anims/|\.gaf$', '', pic[1]), 'seq': pic[2], 'animtrans': int(pic[0] == 'sprite_blend'), 'fx': fx,
             'votes': n, 'rows': rowsn[fi], 'frames': sorted({g[3] for k in c for g in k[1]})}
        if shad:
            d['shad'] = shad[2]
            d['shadtrans'] = int(shad[0] == 'sprite_blend')
        defs[fi] = d
    # second pass: the cells' shades, from the rows and items that pair off one to one (a row has a single candidate item of its
    # picture at the right x and in the range of the shade, and that item has a single candidate row)
    shades = collections.defaultdict(collections.Counter)
    bounds = {}
    picsizes = json.load(open(os.path.join(HERE, 'fake', 'picsizes.json')))
    for path in __import__('lists').pass_lists():
        scen = os.path.basename(path)[:-7]
        lists = frames_of(path)
        data = pr.load(Path(f'/data/reference/presentation/{scen}/presentation.bin.xz'))
        k = 0
        for f in pr.frames(data):
            v = f.view
            if v is None or f.number not in lists or lists[f.number]['terrain'] is None:
                continue
            sx, sy = lists[f.number]['terrain']
            groups = []
            last = None
            for it in lists[f.number]['items']:
                if last is not None and (last[4], last[5]) == (it[4], it[5]) and 'shad' in last[2].lower() and 'shad' not in it[2].lower():
                    groups[-1] = it
                else:
                    groups.append(it)
                last = it
            rows = []
            for t, at, nn, sz in vb.runs(v):
                if t != 'features':
                    continue
                for i in range(nn):
                    cx, cz, fi, fr, sfr, model, drawn, x, y, z, rx, ry, rz, spot = struct.unpack_from('<HHHHHBBiiihhhH', v, at + i * sz)
                    if drawn and not spot and not model and fi in defs and sx // 16 - 10 <= cx < sx // 16 + 34 and sy // 16 - 16 <= cz < sy // 16 + 42:
                        rows.append((cx, cz, fi))
            # the list's order: the pass-1 rows (rocks, scorch marks), then the pass-2 rows (4.B.3), each by cell row then column
            rows.sort(key=lambda r: (0 if defs[r[2]]['file'] == 'rocks' or defs[r[2]]['seq'].startswith('smudge') else 1, r[1], r[0]))
            n, m = len(rows), len(groups)

            def shade_of(r, g):
                d = defs[r[2]]
                if g[4] != d['fx'] * 8 + (r[0] + 8) * 16 - sx or g[2] not in (d['seq'], d.get('shad')):
                    return None
                sh = d['fx'] * 8 - (g[5] + sy - (r[1] + 2) * 16)
                return sh if 0 <= sh < 128 else None

            best = [[0] * (m + 1) for _ in range(n + 1)]
            for i in range(n - 1, -1, -1):
                for j in range(m - 1, -1, -1):
                    b_ = max(best[i + 1][j], best[i][j + 1])
                    if shade_of(rows[i], groups[j]) is not None:
                        b_ = max(b_, best[i + 1][j + 1] + 1)
                    best[i][j] = b_
            if os.environ.get('DBG') == f'{scen}:{f.number}':
                print('rows', n, 'groups', m, 'matched', best[0][0]); print(rows); print(groups)
            i = j = 0
            matched = set()
            while i < n and j < m:
                if shade_of(rows[i], groups[j]) is not None and best[i][j] == best[i + 1][j + 1] + 1:
                    shades[rows[i][:2]][shade_of(rows[i], groups[j])] += 1
                    matched.add(i)
                    i += 1
                    j += 1
                elif best[i][j] == best[i + 1][j]:
                    i += 1
                else:
                    j += 1
            # a row without an item is invisible: its picture (the larger one) has an empty area at its shade
            for i, r in enumerate(rows):
                if i in matched or defs[r[2]]['file'] == 'rocks':
                    continue
                d = defs[r[2]]
                sz = picsizes.get('anims/%s.gaf:%s:0' % (d['file'], d['seq']))
                if not sz:
                    continue
                w_, h_, xo, yo = sz
                ox = d['fx'] * 8 + (r[0] + 8) * 16 - sx
                if ox - xo + w_ <= 128 or ox - xo >= 640:
                    continue   # outside to the left or the right (the clip is 128 to 640)
                base = d['fx'] * 8 + (r[1] + 2) * 16 - sy
                lo_ = hi_ = None
                if base - yo >= 448:
                    hi_ = base - yo - 448
                else:
                    lo_ = base - yo + h_ - 32
                b = bounds.setdefault(r[:2], [0, 127])
                if lo_ is not None:
                    b[0] = max(b[0], lo_)
                if hi_ is not None:
                    b[1] = min(b[1], hi_)
    out = {'defs': defs, 'shades': [[cx, cz, c.most_common(1)[0][0], sum(c.values()), dict(c)] for (cx, cz), c in sorted(shades.items())],
           'bounds': [[cx, cz, b[0], b[1]] for (cx, cz), b in sorted(bounds.items()) if b[0] > 0 or b[1] < 127],
           'rows': dict(rowsn)}
    json.dump(out, open(os.path.join(HERE, 'fake', 'features.json'), 'w'), indent=0, sort_keys=True)
    for fi, d in sorted(defs.items()):
        print(fi, d)


if __name__ == '__main__':
    main()
