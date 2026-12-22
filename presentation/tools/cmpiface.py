"""cmpiface.py SCENARIO A-B -- compare, per frame, every item that is not a battle-view item (by kind and picture name) of the stored list and mine, in order; print the first difference.
The made-up game lacks features and some effects, so those items (lavastuff, fx, fog, shards, models, terrain, smoke) are left out on both sides."""
import lzma, sys, re
sc = sys.argv[1]; a, b = map(int, sys.argv[2].split('-'))
def rd(it):
    fr = {}; cur = None
    for l in it:
        p = l.rstrip('\n').split(' ')
        if p[0] == 'frame': cur = int(p[1]); fr[cur] = []
        elif cur is not None and p[0] not in ('picture',): fr[cur].append(l.rstrip('\n'))
    return fr
BAT = re.compile(r'^(terrain|model|cargo|projectile|debris|shard) |lavastuff|anims/fx\.gaf|anims/fog\.gaf|textures/|ExplosionFrame|^(fill|gray|sprite_gray) screen (12[89]|1[3-9]\d|[2-6]\d\d) ')
def keep(x):
    if BAT.search(x): return False
    p = x.split(' ')
    # a glyph wholly outside the screen: the host drops it, the local host (unknown size) does not
    if p[0] in ('sprite', 'sprite_lit') and p[1] == 'screen' and p[2] == '?':
        try:
            if int(p[-2]) >= 640 or int(p[-1]) >= 480: return False
        except ValueError: pass
    return True
def eq(s, m):
    ps, pm = s.split(' '), m.split(' ')
    if len(ps) != len(pm): return False
    for i, (u, v) in enumerate(zip(ps, pm)):
        if u == v or v == '?' or u == '?': continue
        return False
    return True
st = rd(lzma.open('/data/reference/displaylists/%s.txt.xz' % sc, 'rt', encoding='latin-1'))
mi = rd(open('/tmp/work/out/%s.display.txt' % sc, encoding='latin-1'))
bad = 0
for f in range(a, b + 1):
    if f not in st: continue
    S = [x for x in st[f] if keep(x)]
    M = [x for x in mi.get(f, []) if keep(x)]
    n = min(len(S), len(M)); k = 0
    while k < n and eq(S[k], M[k]): k += 1
    if k < max(len(S), len(M)):
        bad += 1
        if bad <= int(sys.argv[3]) if len(sys.argv) > 3 else 5:
            print('frame', f, 'stored', len(S), 'mine', len(M), 'first diff at', k)
            print('  S', S[k][:200] if k < len(S) else None)
            print('  M', M[k][:200] if k < len(M) else None)
print('frames compared', b - a + 1, 'differing', bad)
