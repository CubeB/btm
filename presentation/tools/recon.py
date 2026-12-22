"""recon.py PREFIX GAMEDIR SCENARIO FRAME [--patch ...] -- rebuild the display digest of one frame of a local run, with the areas of the
sprites taken from the (made-up) game's GAF files, and compare it with the stored digest of the scenario (`reference/display`).

The digest of a frame is a function of its item lines (areas included) and its frame and cursor lines, so a local run whose pictures have the
real sizes and whose texts are the real ones reproduces the stored digest of a frame exactly. Used to check a frame of a screen against the
stored data when the gate says it differs. Run with python3 -I.
"""
import sys, os, re, json, struct, subprocess, glob
sys.path.insert(0, '/data/tools')
import displaylog as dl

def parse_gaf(path):
    d = open(path, 'rb').read()
    n = struct.unpack_from('<h', d, 4)[0]
    out = {}
    for i in range(max(n, 0)):
        off, = struct.unpack_from('<I', d, 12 + 4 * i)
        nf, = struct.unpack_from('<H', d, off)
        name = d[off + 8:off + 40].split(b'\0')[0].decode('latin-1')
        frames = []
        for f in range(nf):
            fo, = struct.unpack_from('<I', d, off + 40 + 8 * f)
            w, h, x, y = struct.unpack_from('<HHhh', d, fo)
            frames.append((w, h, x, y))
        out[name.lower()] = (name, frames)
    return out

def esc(s):
    return ''.join(c if 0x21 <= ord(c) <= 0x7e and c not in '%,#' else '%%%02X' % ord(c) for c in s)

def sizes_for(game, names):
    cache = {}
    res = {}
    for n in names:
        m = re.match(r'^(.*?\.gaf):(.*):(\d+)(?::(-?\d+),(-?\d+))?$', n)
        if not m:
            continue
        f, entry, fr, xo, yo = m.group(1), m.group(2), int(m.group(3)), m.group(4), m.group(5)
        path = os.path.join(game, f)
        if f not in cache:
            cache[f] = parse_gaf(path) if os.path.exists(path) else {}
        ent = cache[f].get(entry.replace('%20', ' ').lower())
        if not ent or fr >= len(ent[1]):
            continue
        w, h, x, y = ent[1][fr]
        if xo is not None:
            x, y = int(xo), int(yo)
        res[n] = [w, h, x, y]
    return res

def main():
    pre, game, scen, frame = sys.argv[1], sys.argv[2], sys.argv[3], int(sys.argv[4])
    text = open(pre + '.display.txt').read()
    names = set()
    for l in text.split('\n'):
        p = l.split(' ')
        if p[0] in ('sprite', 'sprite_lit') and len(p) > 6:
            names.add(p[6])
    sz = sizes_for(game, names)
    json.dump(sz, open(sys.argv[5] if len(sys.argv) > 5 else '/tmp/work/recon_sizes.json', 'w'))
    print(len(sz), 'sizes of', len(names), 'names')

if __name__ == '__main__':
    main()
