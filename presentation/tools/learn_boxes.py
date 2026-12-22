import sys as _s, os as _o; _s.path.insert(0, _o.path.dirname(_o.path.abspath(__file__)))
"""learn_boxes.py -- the selection boxes of the 14 stored lists, turned back into the root piece's extent of each unit type.

4.A.5: the four lines of a selection box (colour 233) come right before the `model` item of the unit; the corners are
(lo.x, lo.z), (hi.x, lo.z), (hi.x, hi.z), (lo.x, hi.z) of the root piece, turned by (bank, heading, pitch) and put on the screen
by `xx = (x + unit.x - (scrollX << 16)) >> 16`, `zz = ((unit.z - (scrollY << 16)) - z) >> 16`, `yy = unit.y >> 16`, point =
(xx + 128, zz - (yy >> 1) + 32). The extent of each type is first read back from the points (a real-valued inverse), then moved
by steps of 1/64 pixel until the module's own arithmetic gives every observed point.

Writes tools/fake/boxes.json: {type: {"lo": [x, z], "hi": [x, z] (16.16 integers), "n": observations, "exact": points reproduced / points}}
Needs python3 -I and the kit in /data.
"""
import sys, os, glob, lzma, json, math, collections, struct
sys.path.insert(0, '/data/tools')
import presentationrec as pr
import viewblock as vb
from pathlib import Path

HERE = os.path.dirname(os.path.abspath(__file__))
K = 2 * math.pi / 65536.0


def turn2(a, x, y):
    a = ((a + 32768) & 65535) - 32768
    if a == 0:
        return x, y
    th = a * 9.587379924285e-05
    s, c = math.sin(th), math.cos(th)
    return round(x * c - y * s), round(y * c + x * s)    # python's round is to even, as the module's rint


def s16(v):
    return ((v + 32768) & 65535) - 32768


def point(c, o):
    (cx, cz), (ux, uy, uz), (bank, head, pitch), (sx, sy) = c, o['u'], o['ang'], o['scroll']
    x1, y1 = turn2(bank, cx, 0)
    y2, z2 = turn2(pitch, y1, cz)
    x3, z3 = turn2(head, x1, z2)
    xx = s16((x3 + (ux - (sx << 16))) >> 16)
    yy = s16((y2 + uy) >> 16)
    zz = s16(((uz - (sy << 16)) - z3) >> 16)
    return xx + 128, zz - (yy >> 1) + 32


def score(box, obs):
    lx, hx, lz, hz = box
    corners = [(lx, lz), (hx, lz), (hx, hz), (lx, hz)]
    n = 0
    for o in obs:
        for c, p in zip(corners, o['pts']):
            if point(c, o) == p:
                n += 1
    return n


def main():
    obs = collections.defaultdict(list)
    for path in __import__('lists').pass_lists():
        sx = sy = 0
        pend = []
        fr = 0
        mine = []
        for l in lzma.open(path, 'rt', encoding='latin-1'):
            p = l.rstrip('\n').split(' ')
            k = p[0]
            if k == 'frame':
                pend = []
                fr = int(p[1])
            elif k == 'terrain' and p[1] == 'screen':
                sx, sy = int(p[-2]), int(p[-1])
                pend = []
            elif k == 'line' and p[1] == 'screen' and p[-1] == '233':
                pend.append((int(p[6]), int(p[7]), int(p[8]), int(p[9])))
                pend = pend[-4:]
            elif k in ('model', 'cargo'):
                if len(pend) == 4 and all(pend[i][2:] == pend[(i + 1) % 4][:2] for i in range(4)):
                    o = {'pts': [q[:2] for q in pend], 'u': (int(p[10]), int(p[11]), int(p[12])),
                         'ang': (int(p[13]), int(p[14]), int(p[15])), 'scroll': (sx, sy), 'f': fr, 'id': int(p[20])}
                    obs[p[6]].append(o)
                    mine.append(o)
                pend = []
        # the box turns by the view's angles (4.A.5), which are not the pose angles of the model item
        want = collections.defaultdict(list)
        for o in mine:
            want[o['f']].append(o)
        PL = vb.layouts()['ViewPlayer'].size
        HS = vb.header_size()
        data = pr.load(Path(f'/data/reference/presentation/{os.path.basename(path)[:-7]}/presentation.bin.xz'))
        for f in pr.frames(data):
            if f.number in want and f.view is not None:
                v = f.view
                n = struct.unpack_from('<I', v, 52)[0]
                for i in range(n):
                    b = HS + 10 * PL + i * 84
                    uid = struct.unpack_from('<H', v, b)[0]
                    for o in want[f.number]:
                        if o['id'] == uid:
                            o['ang'] = (struct.unpack_from('<h', v, b + 82)[0], struct.unpack_from('<h', v, b + 32)[0], struct.unpack_from('<h', v, b + 34)[0])
    out = {}
    for typ, lst in obs.items():
        lst = lst[:300]
        # the real-valued inverse of each observation (bank and pitch 0)
        est = [[], [], [], []]
        for o in lst:
            if o['ang'][0] or o['ang'][2]:
                continue
            th = o['ang'][1] * K
            c, s = math.cos(th), math.sin(th)
            pts = []
            for (x0, y0) in o['pts']:
                xx = x0 - 128
                zz = y0 - 32 + ((o['u'][1] >> 16) >> 1)
                x3 = xx - (o['u'][0] / 65536.0 - o['scroll'][0])
                z3 = (o['u'][2] / 65536.0 - o['scroll'][1]) - zz
                pts.append((x3 * c + z3 * s, z3 * c - x3 * s))
            est[0] += [pts[0][0], pts[3][0]]
            est[1] += [pts[1][0], pts[2][0]]
            est[2] += [pts[0][1], pts[1][1]]
            est[3] += [pts[2][1], pts[3][1]]
        med = lambda a: sorted(a)[len(a) // 2]
        box = [round(med(e) * 65536) for e in est]
        best = score(box, lst)
        step = 1 << 15
        while step >= 64:
            improved = True
            while improved:
                improved = False
                for i in range(4):
                    for d in (step, -step):
                        t = list(box)
                        t[i] += d
                        sc = score(t, lst)
                        if sc > best:
                            best, box, improved = sc, t, True
            step //= 2
        for i in range(4):   # a whole number of pixels when that reproduces as many points
            t = list(box)
            t[i] = round(t[i] / 65536) * 65536
            if score(t, lst) >= best:
                box = t
        best = score(box, lst)
        out[typ] = {'lo': [box[0], box[2]], 'hi': [box[1], box[3]], 'n': len(lst), 'exact': '%d/%d' % (best, 4 * len(lst))}
    json.dump(out, open(os.path.join(HERE, 'fake', 'boxes.json'), 'w'), indent=1, sort_keys=True)
    for t, r in sorted(out.items()):
        print(t, r)


if __name__ == '__main__':
    main()
