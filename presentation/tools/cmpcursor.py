"""cmpcursor.py SCENARIO -- frames whose cursor line differs from the stored list."""
import lzma, sys
sc = sys.argv[1]
def rd(it):
    fr = {}; cur = None
    for l in it:
        p = l.split(' ')
        if p[0] == 'frame': cur = int(p[1])
        elif cur is not None and p[0] == 'cursor': fr[cur] = l.strip()
    return fr
s = rd(lzma.open('/data/reference/displaylists/%s.txt.xz' % sc, 'rt', encoding='latin-1'))
m = rd(open('/tmp/work/out/%s.display.txt' % sc, encoding='latin-1'))
n = 0
for f in sorted(s):
    if f in m and s[f] != m[f]:
        print(sc, f, 'S', s[f], 'M', m[f]); n += 1
        if n > 3: break
