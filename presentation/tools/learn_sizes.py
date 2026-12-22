import sys as _s, os as _o; _s.path.insert(0, _o.path.dirname(_o.path.abspath(__file__)))
"""learn_sizes.py -- learn picture sizes and font metrics from the stored display lists.

Writes tools/fake/picsizes.json  {escaped picture name: [w, h, xoff, yoff]}
       tools/fake/fonts.json     {font: {"h": height, "dx": .., "dy": .., "w": {char: width}}}

A sprite item's area is the picture's rectangle cut to the clip (docs/display-log.md). The clip is not in the list, so an
edge of the area counts as exact only when it is not a clip edge the battle view and the panels use (0, 128, 640 for x;
0, 32, 448, 480 for y); then xoff = x - x0, yoff = y - y0, and the far edges give w and h. A value is the most voted one.
Text areas are the string's box (a string not inside its clip is not an item), so the width of a string is the sum of the
widths of its characters; the widths are solved from the strings by peeling, then by elimination.
Run with python3 -I.
"""
import sys, os, glob, lzma, json, re, collections
from fractions import Fraction

HERE = os.path.dirname(os.path.abspath(__file__))
SPRITES = {'sprite', 'sprite_opaque', 'sprite_blend', 'sprite_gray', 'sprite_shadow', 'sprite_lit', 'sprite_erase', 'lens'}
RADAR = {'RADAR%20FINAL', 'RADAR%20MAPPED', 'RADAR%20PICTURE'}


def unesc(s):
    return re.sub(r'%([0-9A-Fa-f]{2})', lambda m: chr(int(m[1], 16)), s)


def lists():
    return __import__('lists').pass_lists()


def learn_pictures():
    xo, yo, rx, by = [collections.defaultdict(collections.Counter) for _ in range(4)]
    for path in lists():
        for l in lzma.open(path, 'rt', encoding='latin-1'):
            if not l.startswith('sprite') and not l.startswith('lens'):
                continue
            p = l.rstrip('\n').split(' ')
            if p[0] not in SPRITES:
                continue
            target = p[1]
            try:
                x0, y0, x1, y1 = map(int, p[2:6])
                x, y = int(p[7]), int(p[8])
            except ValueError:
                continue
            pic = p[6]
            if target == 'screen':
                xs, ys = (0, 128, 640), (0, 32, 448, 480)
                lx, ly = x0 not in (0, 128), y0 not in (0, 32)
                rxe, bye = x1 not in (0, 128, 640), y1 not in (0, 32, 448, 480)
            elif target in RADAR:
                lx, ly, rxe, bye = x0 > 0, y0 > 0, x1 < 126, y1 < 53
            else:
                continue
            if lx:
                xo[pic][x - x0] += 1
            if ly:
                yo[pic][y - y0] += 1
            if rxe:
                rx[pic][x1 - x] += 1
            if bye:
                by[pic][y1 - y] += 1
    out = {}
    for pic in set(xo) & set(yo) & set(rx) & set(by):
        a, b, c, d = (v[pic].most_common(1)[0][0] for v in (xo, yo, rx, by))
        out[pic] = [a + c, b + d, a, b]
    return out


def learn_fonts():
    info = collections.defaultdict(lambda: {'h': collections.Counter(), 'dx': collections.Counter(), 'dy': collections.Counter()})
    eqs = collections.defaultdict(dict)  # font -> {text: width}
    for path in lists():
        for l in lzma.open(path, 'rt', encoding='latin-1'):
            if not l.startswith('text '):
                continue
            p = l.rstrip('\n').split(' ', 12)
            if len(p) < 13:
                continue
            try:
                x0, y0, x1, y1 = map(int, p[2:6])
                x, y = int(p[10]), int(p[11])
            except ValueError:
                continue
            font = p[6]
            i = info[font]
            i['h'][y1 - y0] += 1
            i['dx'][x0 - x] += 1
            i['dy'][y0 - y] += 1
            eqs[font][unesc(p[12])] = x1 - x0
    out = {}
    for font, e in eqs.items():
        w = {}
        # peel: strings with one unknown character
        changed = True
        pend = dict(e)
        while changed:
            changed = False
            for s, tot in list(pend.items()):
                unk = [c for c in s if c not in w]
                if not unk:
                    del pend[s]
                    continue
                if len(set(unk)) == 1:
                    c = unk[0]
                    v = tot - sum(w[ch] for ch in s if ch in w)
                    n = unk.count(c)
                    if v % n == 0 and v >= 0:
                        w[c] = v // n
                        changed = True
                        del pend[s]
        # elimination on what is left (exact rational Gauss-Jordan)
        rows = []
        for s, tot in pend.items():
            r = collections.Counter(c for c in s if c not in w)
            rows.append(({c: Fraction(n) for c, n in r.items()}, Fraction(tot - sum(w[ch] for ch in s if ch in w))))
        solved = True
        while solved and rows:
            solved = False
            rows = [r for r in rows if r[0]]
            for r in rows:
                if len(r[0]) == 1:
                    (c, a), = r[0].items()
                    v = r[1] / a
                    if v.denominator == 1 and c not in w:
                        w[c] = int(v)
                        solved = True
            if solved:
                nr = []
                for coef, rhs in rows:
                    coef = dict(coef)
                    for c in list(coef):
                        if c in w:
                            rhs -= coef.pop(c) * w[c]
                    nr.append((coef, rhs))
                rows = nr
        i = info[font]
        out[font] = {'h': i['h'].most_common(1)[0][0], 'dx': i['dx'].most_common(1)[0][0], 'dy': i['dy'].most_common(1)[0][0], 'w': w}
        # a string with a character no equation fixed makes `Text` print `? ? ? ?`
    return out


def main():
    os.makedirs(os.path.join(HERE, 'fake'), exist_ok=True)
    pics = learn_pictures()
    json.dump(pics, open(os.path.join(HERE, 'fake', 'picsizes.json'), 'w'), indent=0, sort_keys=True)
    fonts = learn_fonts()
    json.dump(fonts, open(os.path.join(HERE, 'fake', 'fonts.json'), 'w'), indent=0, sort_keys=True)
    print(f'{len(pics)} picture sizes, fonts: ' + ', '.join(f'{f} ({len(v["w"])} chars, h {v["h"]})' for f, v in fonts.items()))


if __name__ == '__main__':
    main()
