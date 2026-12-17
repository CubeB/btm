#!/usr/bin/env python3
"""cmp_dump.py MEM.bin REAL_DUMP: compares the Player records and the game scalars of a CORE_MEMDUMP image with the same lines of a real dump (tick block 'tick')."""
import json, struct, sys, re
S = json.load(open('/data/data/trace_schema.json'))
mem = open(sys.argv[1], 'rb').read()
GAME_SIZE = 234062
real = {}
for l in open(sys.argv[2]):
    p = l.rstrip('\n').split(' ', 3)
    if len(p) == 4 and p[1] == 'tick':
        real[p[2]] = p[3]
def fmt(b, f):
    k = f['kind']
    if k == 'bytes' or len(b) not in (1, 2, 4, 8):
        return 'hex:' + b.hex()
    v = int.from_bytes(b, 'little')
    return '0x%0*x' % (2 * len(b), v)
bad = 0
pl = S['tables']['Player']
for i in range(10):
    base = 7011 + 331 * i
    for f in pl['fields']:
        if f['kind'] == 'ref':
            continue
        name = f['name'] or '+0x%x' % f['offset']
        key = 'players[%d].%s' % (i, name)
        if key not in real: continue
        mine = fmt(mem[base + f['offset']: base + f['offset'] + f['size']], f)
        if mine != real[key]:
            bad += 1
            print(key, 'mine', mine[:60], 'real', real[key][:60])
for g in S['game_scalars']:
    key = 'game.' + g['name']
    if key in real:
        mine = fmt(mem[g['offset']:g['offset'] + g['size']], g)
        if mine != real[key]:
            print(key, 'mine', mine, 'real', real[key])
print('bad', bad)

import os
if os.path.exists(sys.argv[1] + '.units'):
    um = open(sys.argv[1] + '.units', 'rb').read()
    ut = S['tables']['Unit']
    n = 0
    for idx in (1, 251):
        for f in ut['fields']:
            if f['kind'] == 'ref':
                continue
            name = f['name'] or '+0x%x' % f['offset']
            key = 'units[%d].%s' % (idx, name)
            if key not in real: continue
            b = um[280*idx + f['offset']: 280*idx + f['offset'] + f['size']]
            mine = fmt(b, f)
            if mine != real[key]:
                n += 1
                print(key, 'mine', mine[:50], 'real', real[key][:50])
    print('unit diffs', n)
