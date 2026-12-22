"""cmplayer.py SCENARIO A-B -- compare, per frame, the items on targets other than `screen` plus the `blit`s (in order) of the stored list and mine; print the first difference."""
import lzma, sys
sc = sys.argv[1]; a, b = map(int, sys.argv[2].split('-'))
def rd(it):
    fr = {}; cur = None
    for l in it:
        p = l.split(' ')
        if p[0] == 'frame': cur = int(p[1]); fr[cur] = []
        elif cur is not None and p[0] != 'picture': fr[cur].append(l.rstrip('\n'))
    return fr
def keep(x):
    p = x.split(' ')
    if p[0] == 'cursor': return False
    if len(p) > 1 and p[1] != 'screen': return True
    return p[0] in ('blit', 'quad', 'fade', 'outline_lit', 'line', 'text', 'pixels', 'clear') or (p[0] in ('sprite', 'sprite_lit') and ('hattfont' in x or 'PANEL' in x or 'igtitles' in x))
st = rd(lzma.open('/data/reference/displaylists/%s.txt.xz' % sc, 'rt', encoding='latin-1'))
mi = rd(open('/tmp/work/out/%s.display.txt' % sc, encoding='latin-1'))
def drop_mine(x):
    p = x.split(' ')
    if p[0].startswith('sprite') and p[2] == '?':
        try:
            return int(p[-2]) >= 640 or int(p[-1]) >= 480
        except ValueError:
            return False
    return False
bad = 0
for f in range(a, b + 1):
    s = [x for x in st.get(f, []) if keep(x)]; m = [x for x in mi.get(f, []) if keep(x) and not drop_mine(x)]
    n = min(len(s), len(m)); d = None
    for i in range(n):
        if s[i] != m[i]:
            # areas may be '?' in mine
            ps, pm = s[i].split(' '), m[i].split(' ')
            if ps[0] == 'pixels' and pm[0] == 'pixels' and ps[1] == pm[1]: continue
            if len(ps) == len(pm) and all(u == v or v == '?' for u, v in zip(ps, pm)): continue
            d = i; break
    if d is None and len(s) != len(m): d = n
    if d is not None:
        print('frame', f, 'stored', len(s), 'mine', len(m), 'first diff at', d)
        print('  S', s[d][:170] if d < len(s) else None)
        print('  M', m[d][:170] if d < len(m) else None)
        bad += 1
        if bad >= int(sys.argv[3] if len(sys.argv) > 3 else 3): break
if not bad: print('layer items equal')
