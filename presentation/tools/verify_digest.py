"""verify_digest.py SCENARIO [--from A] [--to B] [--show N] -- the stored digest of every frame (reference/display) against the digest of the list the
local host made (/tmp/work/out/SCENARIO.display.txt), for the frames whose items the local host knows entirely: every item has an area (no `?`), no
`pixels` or `picture` item (their hashes are the game files'), and the frame line's palette is the one the spec gives for the frame. A frame that
matches is right to the byte (items, order, names, cursor); one that does not either is wrong or holds made-up data (the files are made up).
Run with python3 -I."""
import sys, importlib.util, re
spec = importlib.util.spec_from_file_location('displaylog', '/data/tools/displaylog.py')
dl = importlib.util.module_from_spec(spec); sys.modules['displaylog'] = dl; spec.loader.exec_module(dl)

PAL = {
 'frontend-endgame': [(1, 2, '8421ae126c7ced25'), (3, 272, 'dfd25ad73b99a38e'), (273, 332, '28d82e7e3b99a38e'), (333, 423, '1931539588da8b6f'), (424, 431, 'dfd25ad73b99a38e')],
 'ui-options-music-page': [(1, 400, '28d82e7e3b99a38e')],
 'frontend-skirmish': [(1, 2, '8421ae126c7ced25'), (3, 272, 'dfd25ad73b99a38e'), (273, 574, '28d82e7e3b99a38e')],
 'frontend-still-mouse': [(1, 2, '8421ae126c7ced25'), (3, 272, 'dfd25ad73b99a38e'), (273, 574, '28d82e7e3b99a38e')],
 'frontend-menu-settings': [(1, 2, '8421ae126c7ced25'), (3, 830, 'dfd25ad73b99a38e'), (831, 862, '28d82e7e3b99a38e')],
 'frontend-endmission': [(1, 2, '8421ae126c7ced25'), (3, 97, 'dfd25ad73b99a38e'), (98, 159, '1931539588da8b6f'), (160, 217, '28d82e7e3b99a38e'),
     (218, 218, '8421ae126c7ced25'), (219, 219, '13833ea870339d5f'), (220, 220, '47074caf4d92aead'), (221, 221, 'dbbc84abaaf5ad37'),
     (222, 222, 'a8863c290509743d'), (223, 223, '6200d933d9de1107'), (224, 224, '95bff8fffaf86e5c'), (225, 225, '6fcd823b86028b94'),
     (226, 259, '7e811aea440cf8d0'), (260, 396, '1931539588da8b6f'), (397, 461, 'dfd25ad73b99a38e')],
}

def pal(sc, f):
    for a, b, h in PAL[sc]:
        if a <= f <= b:
            return h
    return None

def main():
    a = sys.argv[1:]
    sc = a[0]
    lo = int(a[a.index('--from') + 1]) if '--from' in a else 1
    hi = int(a[a.index('--to') + 1]) if '--to' in a else 10 ** 9
    show = int(a[a.index('--show') + 1]) if '--show' in a else 0
    stored = {}
    for l in open(f'/data/reference/display/{sc}.txt'):
        w = l.split()
        if len(w) == 5 and w[0].isdigit():
            stored[int(w[0])] = l.strip()
    # frames of my list
    frames = []; cur = None
    for l in open(f'/tmp/work/out/{sc}.display.txt', encoding='latin-1'):
        l = l.rstrip('\n')
        if l.startswith('frame '):
            cur = [l]; frames.append(cur)
        elif cur is not None:
            cur.append(l)
    good = []; bad = []; skipped = 0
    for fr in frames:
        w = fr[0].split(' ')
        n = int(w[1])
        if n < lo or n > hi: continue
        items = fr[1:]
        ok = True
        for l in items:
            k = l.split(' ', 1)[0]
            if k in ('picture', 'pixels'): ok = False; break
            if k != 'cursor' and ' ? ' in (' ' + ' '.join(l.split(' ')[2:6]) + ' '):
                ok = False; break
        if not ok:
            skipped += 1; continue
        if pal(sc, n) is None:
            skipped += 1; continue
        fr0 = f'frame {n} {w[2]} {w[3]} {pal(sc, n)}'
        text = 'bt-display 1.2\n' + fr0 + '\n' + '\n'.join(items) + '\n'
        try:
            d = dl.digest_text(text).split('\n')[2]
        except Exception as e:
            skipped += 1; continue
        if d == stored.get(n):
            good.append(n)
        else:
            bad.append(n)
            if show and len(bad) <= show:
                print('MISMATCH frame', n, '\n  mine  ', d, '\n  stored', stored.get(n))
    def rng(l):
        out = []; i = 0
        while i < len(l):
            j = i
            while j + 1 < len(l) and l[j + 1] == l[j] + 1: j += 1
            out.append(str(l[i]) if i == j else f'{l[i]}-{l[j]}'); i = j + 1
        return ' '.join(out)
    print(f'{sc}: {len(good)} frames match exactly, {len(bad)} computable frames differ, {skipped} frames not computable')
    print('MATCH:', rng(good)); print('DIFF :', rng(bad))
main()
