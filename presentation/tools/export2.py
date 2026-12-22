"""export2.py SCENARIO OUT.bin -- a recording in the form harness2.js reads (see README.md).

OUT.bin: header (the PresentationLoad fields), then per frame the frame record fields, the inputs, events, radar
snapshots, poses, and the view as runs (struct offset, length, bytes) that changed since the previous frame.
OUT.bin.json: the stored per-frame scope lines of scopes.txt, the tail line and the stored sound log.
Run with python3 -I.
"""
import sys, struct, lzma, json, os
sys.path.insert(0, '/data/tools')
import presentationrec as pr
import viewblock as vb
from pathlib import Path

MAGIC = b'PR2\0'
BLOCK = 256
VIEW_STRUCT = vb.layouts()[vb.ROOT_STRUCT]
OFF = {f.name: f.offset for f in VIEW_STRUCT.fields}
# destination offset (in PlayerView) of each part of S: the part's table field, tail at baseWidth, trailer at chatNames
DEST = {'players': OFF['players'], 'sight': OFF['sight'], 'tail': OFF['baseWidth'], 'trailer': OFF['chatNames']}
for t, _ in vb.TABLES + vb.AFTER_TABLES:
    DEST[t] = OFF[t]


def parts(s):
    """(destination, S bytes) of each part of S: the header, then each run of viewblock.runs()."""
    out = [(0, s[:vb.header_size()])]
    for table, at, n, size in vb.runs(s):
        out.append((DEST[table], s[at:at + n * size]))
    return out


def view_runs(s, prev):
    """The runs (dest, bytes) that turn the struct image of `prev` (a parts() list or None) into that of `s`."""
    cur = parts(s)
    res = []
    for i, (dest, data) in enumerate(cur):
        old = prev[i][1] if prev is not None and i < len(prev) else None
        if old == data:
            continue
        if old is None or len(old) != len(data):
            old = b''
        n = len(data)
        b = 0
        while b < n:
            if data[b:b + BLOCK] != old[b:b + BLOCK]:
                e = b + BLOCK
                while e < n and data[e:e + BLOCK] != old[e:e + BLOCK]:
                    e += BLOCK
                e = min(e, n)
                res.append((dest + b, data[b:e]))
                b = e
            else:
                b += BLOCK
    return cur, res


def main():
    s = sys.argv[1]
    out = sys.argv[2]
    data = pr.load(Path(f'/data/reference/presentation/{s}/presentation.bin.xz'))
    h = pr.header(data)
    o = open(out, 'wb')
    o.write(MAGIC)
    o.write(struct.pack('<7i', h.view_seed, h.width, h.height, h.crt_seed, h.from_save, h.camera_x, h.camera_z))
    o.write(h.map.encode('latin-1').ljust(256, b'\0'))
    o.write(struct.pack('<5i', h.interface_type, h.page_bit_count, h.difficulty, h.side, h.debug_keys))
    for unit, bits in h.page_bits:
        o.write(struct.pack('<ii', unit, bits))
    prev = None
    nf = 0
    for f in pr.frames(data):
        runs = []
        if f.view is not None:
            prev, runs = view_runs(f.view, prev)
        o.write(struct.pack('<10I', f.number, f.tick, f.steps, f.match_event, 0 if f.view is None else 1,
                            len(f.inputs), len(f.events), len(f.radar), len(f.poses), len(runs)))
        for i in f.inputs:
            o.write(struct.pack('<iii', *i))
        for t, e in f.events:
            o.write(struct.pack('<i', t) + e)
        for t, k, b in f.radar:
            o.write(struct.pack('<iII', t, k, len(b)) + b)
        for p in f.poses:
            o.write(pr.POSE.pack(*p))
        for dest, b in runs:
            o.write(struct.pack('<II', dest, len(b)) + b)
        nf += 1
    o.close()
    scopes = []
    tail = None
    for l in lzma.open(f'/data/reference/presentation/{s}/scopes.txt.xz', 'rt'):
        p = l.split()
        if p[0] == 'bt-presentation-scopes':
            continue
        if p[0] == 'tail':
            tail = p[1:]
            continue
        scopes.append(p)
    exp = []
    sp = f'/data/reference/sounds/{s}.txt'
    if os.path.exists(sp):
        for l in open(sp):
            if not l.startswith('bt-sound'):
                exp.append(l.rstrip('\n'))
    json.dump({'scopes': scopes, 'tail': tail, 'sounds': exp, 'frames': nf, 'map': h.map}, open(out + '.json', 'w'))


if __name__ == '__main__':
    main()
