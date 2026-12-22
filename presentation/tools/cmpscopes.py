"""cmpscopes.py PREFIX SCENARIO -- first frames where the local counts (bc ic fc sc) differ from the stored scopes.txt."""
import sys, lzma
pre, sc = sys.argv[1], sys.argv[2]
mine = {}
for l in open(pre + '.scopes.txt'):
    p = l.split()
    mine[int(p[0])] = (int(p[4]), int(p[6]))
n = 0
for l in lzma.open('/data/reference/presentation/%s/scopes.txt.xz' % sc, 'rt'):
    p = l.split()
    if not p[0].isdigit():
        continue
    f = int(p[0])
    if f not in mine:
        continue
    st = (int(p[5]), int(p[11]))
    if st != mine[f]:
        print('frame', f, 'tick', p[1], 'stored ic sc', st, 'mine', mine[f])
        n += 1
        if n >= int(sys.argv[3] if len(sys.argv) > 3 else 6):
            break
if n == 0:
    print('counts equal')
