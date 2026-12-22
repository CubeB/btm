"""hbcheck2.py SCENARIO A-B -- for each frame, the `io` digest the gate would compute from mine (interface items by the local scope letters, the unknown
areas taken from the stored list by (kind, target, fields, n-th occurrence)), against the stored scopes.txt `io`."""
import lzma, sys, struct, collections
sc = sys.argv[1]; a, b = map(int, sys.argv[2].split('-'))
M = (1 << 64) - 1; P = 0x100000001b3
def HB(bs):
    h = 0xcbf29ce484222325
    n = len(bs) - len(bs) % 8
    for i in range(0, n, 8):
        h = ((h ^ struct.unpack_from('<Q', bs, i)[0]) * P) & M
    for i in range(n, len(bs)):
        h = ((h ^ bs[i]) * P) & M
    return '%016x' % h
def rd(it):
    d = {}; cur = None
    for l in it:
        l = l.rstrip('\n'); p = l.split(' ')
        if p[0] == 'frame': cur = int(p[1]); d[cur] = {'frame': l, 'items': [], 'cursor': None}
        elif p[0] == 'cursor': d[cur]['cursor'] = l
        elif p[0] in ('picture', 'bt-display'): pass
        elif cur is not None: d[cur]['items'].append(l)
    return d
st = rd(lzma.open('/data/reference/displaylists/%s.txt.xz' % sc, 'rt', encoding='latin-1'))
mi = rd(open('/tmp/work/out/%s.display.txt' % sc, encoding='latin-1'))
letters = {}
for l in open('/tmp/work/out/%s.scope.txt' % sc):
    p = l.split(); letters[int(p[0])] = p[1] if len(p) > 1 else ''
stored = {}
for l in lzma.open('/data/reference/presentation/%s/scopes.txt.xz' % sc, 'rt'):
    p = l.split()
    if p and p[0].isdigit(): stored[int(p[0])] = p
ok = bad = 0
for f in range(a, b + 1):
    if f not in st or f not in mi or f not in letters: continue
    pool = collections.defaultdict(list)
    for x in st[f]['items']:
        p = x.split(' ')
        pool[(p[0], p[1], ' '.join(p[6:]))].append(p[2:6])
    used = collections.Counter()
    lines = [mi[f]['frame']]
    L = letters[f]
    for i, x in enumerate(mi[f]['items']):
        p = x.split(' ')
        if '?' in p[2:6]:
            key = (p[0], p[1], ' '.join(p[6:]))
            k = used[key]; used[key] += 1
            if k < len(pool[key]): p[2:6] = pool[key][k]
        if i < len(L) and L[i] == 'i': lines.append(' '.join(p))
    lines.append(mi[f]['cursor'])
    h = HB(''.join(l + '\n' for l in lines).encode('latin-1'))
    s = stored[f]
    if h == s[6]: ok += 1
    else:
        bad += 1
        if bad <= 8: print('frame', f, 'items', len(lines) - 2, 'stored ic', s[5], 'io', s[6], 'mine', h)
print('equal', ok, 'differing', bad)
