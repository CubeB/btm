"""hbcheck.py SCENARIO FRAME [mine] -- the `io` digest of a frame's interface lines (frame line, the non-battle items, the cursor line) of the stored list (or of mine
with the stored areas filled in where mine has `?`), against the stored scopes.txt `io`."""
import lzma, sys, re, struct
sc, fr = sys.argv[1], int(sys.argv[2]); which = sys.argv[3] if len(sys.argv) > 3 else 'stored'
M = (1 << 64) - 1; P = 0x100000001b3
def HB(b):
    h = 0xcbf29ce484222325
    n = len(b) - len(b) % 8
    for i in range(0, n, 8):
        h = ((h ^ struct.unpack_from('<Q', b, i)[0]) * P) & M
    for i in range(n, len(b)):
        h = ((h ^ b[i]) * P) & M
    return '%016x' % h
def rd(it):
    d = {}; cur = None
    for l in it:
        l = l.rstrip('\n'); p = l.split(' ')
        if p[0] == 'frame': cur = int(p[1]); d[cur] = {'frame': l, 'items': [], 'cursor': None}
        elif p[0] == 'cursor': d[cur]['cursor'] = l
        elif p[0] == 'picture' or p[0] == 'bt-display': pass
        elif cur is not None: d[cur]['items'].append(l)
    return d
BAT = re.compile(r'^(terrain|model|cargo|projectile|debris|shard) |lavastuff|anims/fx\.gaf|anims/fog\.gaf|textures/|ExplosionFrame|^(fill|gray|sprite_gray) screen (12[89]|1[3-9]\d|[2-6]\d\d) ')
def isbat(x):
    # a stored item on screen with an area inside the view is a battle item unless it is a layer blit / interface chrome
    p = x.split(' ')
    if BAT.search(x): return True
    return False
st = rd(lzma.open('/data/reference/displaylists/%s.txt.xz' % sc, 'rt', encoding='latin-1'))
f = st[fr]
items = [x for x in f['items'] if not isbat(x)]
if which == 'mine':
    mi = rd(open('/tmp/work/out/%s.display.txt' % sc, encoding='latin-1'))[fr]
    mine = [x for x in mi['items'] if not isbat(x)]
    # fill the unknown areas from the stored items in order
    out = []
    for i, x in enumerate(mine):
        p = x.split(' ')
        if '?' in p[2:6] and i < len(items):
            q = items[i].split(' ')
            if q[:2] == p[:2] and q[6:] == p[6:]:
                p[2:6] = q[2:6]
        out.append(' '.join(p))
    items = out
lines = [f['frame']] + items + [f['cursor']]
data = ''.join(l + '\n' for l in lines).encode('latin-1')
stored = None
for l in lzma.open('/data/reference/presentation/%s/scopes.txt.xz' % sc, 'rt'):
    p = l.split()
    if p and p[0] == str(fr): stored = p
print('items', len(items), 'stored ic', stored[5], 'io', stored[6], 'mine/stored-list HB', HB(data))
