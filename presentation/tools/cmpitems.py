"""cmpitems.py SCENARIO A-B [grep] -- per frame item counts (stored vs mine) and the items matching grep."""
import lzma, sys
sc = sys.argv[1]; a, b = map(int, sys.argv[2].split('-')); g = sys.argv[3] if len(sys.argv) > 3 else None
def rd(it):
    fr = {}; cur = None
    for l in it:
        p = l.split(' ')
        if p[0] == 'frame': cur = int(p[1]); fr[cur] = []
        elif cur is not None and p[0] != 'picture': fr[cur].append(l.rstrip('\n'))
    return fr
st = rd(lzma.open('/data/reference/displaylists/%s.txt.xz' % sc, 'rt', encoding='latin-1'))
mi = rd(open('/tmp/work/out/%s.display.txt' % sc, encoding='latin-1'))
for f in range(a, b + 1):
    s = st.get(f, []); m = mi.get(f, [])
    print(f, len(s), len(m))
    if g:
        for x in s:
            if g in x: print('   S', x[:150])
        for x in m:
            if g in x: print('   M', x[:150])
