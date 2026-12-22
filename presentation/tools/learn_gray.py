import sys as _s, os as _o; _s.path.insert(0, _o.path.dirname(_o.path.abspath(__file__)))
"""learn_gray.py -- the gray table of 4.E.11, as far as the 14 stored lists show it.

A cell of the mapped surface that is explored but out of sight (value 2) holds `GRAY[picture pixel]`. The stored `picture
@RADAR MAPPED` lines hold the surface's pixels over the rectangle of their `pixels` item, and the list's `RADAR PICTURE` holds
the picture: where the two differ and the surface is not 0, the surface pixel is `GRAY[picture pixel]`.

Writes tools/fake/gray.json: {picture index: gray index}. Needs python3 -I.
"""
import os, glob, lzma, json, collections

HERE = os.path.dirname(os.path.abspath(__file__))


def main():
    pairs = collections.defaultdict(collections.Counter)
    for path in __import__('lists').pass_lists():
        pic = None
        picts = {}
        for l in lzma.open(path, 'rt', encoding='latin-1'):
            p = l.rstrip('\n').split(' ')
            if p[0] == 'picture' and p[1].startswith('@RADAR%20PICTURE') and pic is None:
                pic = bytes.fromhex(p[5]); pw = int(p[1].split(':')[1].split('x')[0])
            elif p[0] == 'picture' and p[1].startswith('@RADAR%20MAPPED'):
                picts[p[1]] = bytes.fromhex(p[5])
            elif p[0] == 'pixels' and p[1] == 'RADAR%20MAPPED' and pic is not None and p[6] in picts:
                x0, y0, x1, y1 = map(int, p[2:6])
                w = x1 - x0
                for i, v in enumerate(picts[p[6]]):
                    if v:
                        u = pic[(y0 + i // w) * pw + x0 + i % w]
                        if v != u:
                            pairs[u][v] += 1
    out = {str(u): c.most_common(1)[0][0] for u, c in sorted(pairs.items())}
    bad = {u: dict(c) for u, c in pairs.items() if len(c) > 1}
    json.dump(out, open(os.path.join(HERE, 'fake', 'gray.json'), 'w'), indent=0, sort_keys=True)
    print(len(out), 'picture indices with a gray value;', len(bad), 'with two (noise of unexplored cells):', bad)


if __name__ == '__main__':
    main()
