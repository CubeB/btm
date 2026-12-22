"""Exports a recording for d_harness.js: the frames (inputs, events, the view's header and the tables chapter 4.D reads), the stored
`view` counts and `scroll` records of the ui log, and the stored display list's items of this chapter, frame by frame.

    python3 -I d_export.py SCENARIO OUT      (writes OUT, OUT.json)
"""
import json
import lzma
import struct
import sys
from pathlib import Path

sys.path.insert(0, '/data/tools')
import presentationrec as pr  # noqa: E402

# view.h offsets (see src/view.rs)
V_PROJ_N, V_DEB_N, V_EXP_N, V_VERT_N, V_FACE_N, V_IDX_N, V_TEX_N = 72, 76, 80, 84, 88, 92, 96
V_PROJ, V_DEB, V_EXP, V_VERT, V_FACE, V_IDX, V_TEX = 6792700, 6807100, 6820300, 6824300, 6953096, 7215240, 7346312
SIZES = {V_PROJ: 48, V_DEB: 44, V_EXP: 40, V_VERT: 12, V_FACE: 16, V_IDX: 2, V_TEX: 32}


def tables(v):
    """The header and the tables of this chapter, taken from the serialisation S (docs/view.md, "The recorded view")."""
    cnt = struct.unpack_from('<13I', v, 52)  # units, pieces, orders, blips, features, projectiles, debris, exploded, vertices, faces, indices, textures, messages
    sizes = (84, 20, 24, 16, 32, 48, 44, 40, 12, 16, 2, 32, 28)
    pos = 1144
    at = []
    for n, sz in zip(cnt, sizes):
        at.append(pos)
        pos += n * sz
    out = [v[:1144]]
    for k in (5, 6, 7, 8, 9, 10, 11):
        out.append(struct.pack('<I', cnt[k]) + v[at[k]:at[k] + cnt[k] * sizes[k]])
    return b''.join(out)


def mine(p):
    """True for the display list's items that chapter 4.D makes."""
    k = p[0]
    if k in ('debris', 'shard', 'projectile', 'sprite_shadow'):
        return True
    if k == 'fill':
        return p[6].isnumeric() and 161 <= int(p[6]) <= 167 and int(p[4]) - int(p[2]) <= 2 and int(p[5]) - int(p[3]) <= 2
    if k == 'sprite_blend':
        return any(w in p[6] for w in ('smoke%20', 'flamestream', ':shadow:', 'cannonshell', 'plasma', 'ultrashell'))
    if k == 'sprite':
        return (p[6].startswith('anims/fx.gaf') and 'radlogo' not in p[6]) or ('boom' in p[6].lower() and 'trees.gaf' not in p[6])
    return False


def main():
    s, out = sys.argv[1], sys.argv[2]
    data = pr.load(Path(f'/data/reference/presentation/{s}/presentation.bin.xz'))
    h = pr.header(data)
    o = open(out, 'wb')
    o.write(struct.pack('<IIIII', h.view_seed, h.crt_seed, h.width, h.height, 0))
    nf = 0
    for f in pr.frames(data):
        v = tables(f.view) if f.view is not None else b''
        o.write(struct.pack('<IIIIIII', f.number, f.tick, f.steps, f.match_event, len(f.inputs), len(f.events), len(v)))
        for i in f.inputs:
            o.write(struct.pack('<iii', *i))
        for t, e in f.events:
            o.write(struct.pack('<i', t) + e)
        o.write(v)
        nf += 1
    o.close()
    views, scrolls = {}, []
    for l in open(f'/data/reference/ui/{s}.txt'):
        p = l.split()
        if len(p) >= 3 and p[1] == 'view':
            views[int(p[0])] = int(p[2])
        if len(p) >= 4 and p[1] == 'scroll':
            scrolls.append((int(p[0]), int(p[2]), int(p[3])))
    # the display list: the items of this chapter by frame
    frames = {}
    cur = None
    lst = Path(f'/data/reference/displaylists/{s}.txt.xz')
    for l in (lzma.open(lst, 'rt') if lst.exists() else []):
        p = l.rstrip('\n').split(' ')
        if p[0] == 'frame':
            cur = int(p[1])
            frames[cur] = []
        elif cur is not None and mine(p):
            frames[cur].append(' '.join(p))
    json.dump({'views': views, 'scrolls': scrolls, 'items': frames, 'frames': nf}, open(out + '.json', 'w'))


main()
