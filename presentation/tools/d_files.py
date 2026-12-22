"""Makes up the game files chapter 4.D needs to reproduce a stored display list: GAF files for the shards' textures (one entry
for each texture name the list's shards name, in the file the list names) and the weapon records of the explosion sprites.

    python3 -I d_files.py SCENARIO OUT.json
"""
import json
import lzma
import struct
import sys

scen, out = sys.argv[1], sys.argv[2]
files = {}
gafs = {}
weapons = {}
for l in lzma.open(f'/data/reference/displaylists/{scen}.txt.xz', 'rt'):
    p = l.rstrip('\n').split(' ')
    if p[0] == 'shard' and not p[6].startswith('#'):
        path, name, _ = p[6].rsplit(':', 2)
        name = name.replace('%20', ' ')
        gafs.setdefault(path, [])
        if name not in gafs[path]:
            gafs[path].append(name)
    if p[0] == 'sprite' and p[6].startswith('anims/') and 'fx.gaf' not in p[6]:
        gaf, entry, _ = p[6].rsplit(':', 2)
        weapons[gaf] = entry
for path, names in sorted(gafs.items()):
    n = len(names)
    head = struct.pack('<IiI', 0x10100, n, 0) + b''.join(struct.pack('<I', 12 + 4 * n + 40 * i) for i in range(n))
    body = b''.join(struct.pack('<HHI', 1, 0, 0) + nm.encode('latin1').ljust(32, b'\0') for nm in names)
    files[path.replace('/', '\\')] = (head + body).decode('latin1')
t = ''
for i, (gaf, entry) in enumerate(weapons.items()):
    g = gaf.split('/')[1][:-4]
    t += '[W%d]\n{\n\tID=%d;\n\texplosiongaf=%s;\n\texplosionart=%s;\n}\n' % (i, 122, g, entry)
if t:
    files['weapons\\w1.tdf'] = t
# the unit definitions and the models of the exploded pieces: the 112th definition is the model's, the others are fillers
models = {}
for l in lzma.open(f'/data/reference/displaylists/{scen}.txt.xz', 'rt'):
    p = l.rstrip('\n').split(' ')
    if p[0] == 'debris':
        m, pc = p[6].split(':')
        models.setdefault(m, set()).add(pc)


def tdo(names):
    n = len(names)
    strs = b''
    soff = []
    base = 52 * n
    for nm in names:
        soff.append(base + len(strs))
        strs += nm.encode('latin1') + b'\0'
    out = b''
    for i, nm in enumerate(names):
        w = [0] * 13
        w[7] = soff[i]
        if i == 0 and n > 1:
            w[12] = 52
        if 1 <= i < n - 1:
            w[11] = 52 * (i + 1)
        out += struct.pack('<13I', *w)
    return out + strs


FBI = '[UNITINFO]\n{\n\tUnitName=%s;\n\tObjectName=%s;\n\tVersion=1;\n\tCopyright=Copyright 1997 Humongous Entertainment. All rights reserved.;\n}\n'
if models:
    for i in range(111):
        files['units\\a%03d.fbi' % i] = FBI % ('a%03d' % i, 'a%03d' % i)
    for m, pcs in models.items():
        files['units\\%s.fbi' % m] = FBI % (m, m)
        files['objects3d\\%s.3do' % m] = tdo(['base'] + sorted(pcs)).decode('latin1')
# projectiles of shot kind 1 (the weapon id is the third argument): a model with a root object and one child
pm = {}
for l in lzma.open(f'/data/reference/displaylists/{scen}.txt.xz', 'rt'):
    p = l.rstrip('\n').split(' ')
    if p[0] == 'projectile':
        m, pc = p[6].split(':')
        pc = pc.replace('%20', ' ')
        pm.setdefault(m, [])
        if pc not in pm[m]:
            pm[m].append(pc)
if pm and len(sys.argv) > 3:
    t = ''
    for m, names in pm.items():
        files['objects3d\\%s.3do' % m] = tdo(names[:2]).decode('latin1')
        t += '[W%s]\n{\n\tID=%s;\n\trendertype=1;\n\tmodel=%s;\n\tweapontimer=5;\n}\n' % (sys.argv[3], sys.argv[3], m)
    files['weapons\\w2.tdf'] = t
json.dump(files, open(out, 'w'))
