#!/usr/bin/env python3
"""mission_struct.py: FNV (6 hex digits) over x, y, z of the immobile units of mission-build-unit as the map recording holds them at tick 121
(post-snap positions), in mission order; also the same over the file's positions, to compare with the core's diagnostic `S`."""
import re, struct, sys
names = {}; mobile = {}
for l in open('/tmp/real/d1.txt'):
    m = re.match(r'1 tick defs\[(\d+)\]\.(unitname|mobile) (.*)', l.rstrip())
    if not m: continue
    i = int(m.group(1))
    if m.group(2) == 'unitname': names[i] = bytes.fromhex(m.group(3)[4:]).split(b'\0')[0].decode()
    else: mobile[i] = int(m.group(3), 16)
bytype = {names[i]: mobile.get(i, 0) for i in names}
vals = {}
for l in open('/data/tests/replay/mission/long/mission-build-unit.txt'):
    m = re.match(r'  [ro] Mission#0\.units\[(\d+)\]\.(\w+) (.*)', l.rstrip())
    if m: vals.setdefault((int(m.group(1)), m.group(2)), m.group(3))
pos = {}; dfn = {}; yard = {}
for l in open('/data/tests/replay/map/mission-build-unit.txt'):
    my = re.match(r'  [rw] UnitDef#(\d+)\.yardmap (.*)', l.rstrip())
    if my: yard.setdefault(int(my.group(1)), my.group(2))
    m = re.match(r'  [rw] Unit#(\d+)\.(posX|posY|posZ|def) (.*)', l.rstrip())
    if m:
        if m.group(2) == 'def': dfn.setdefault(int(m.group(1)), m.group(3))
        else: pos.setdefault((int(m.group(1)), m.group(2)), int(m.group(3)))
def fnv(h, b):
    for x in b: h = ((h ^ x) * 16777619) & 0xffffffff
    return h
cnt = {1: 0, 2: 0}; hs = hf = 2166136261; bad = 0; n = 0
for k in range(160):
    p = int(vals[(k, 'player')]); cnt[p] += 1
    uid = (1 if p == 1 else 251) + cnt[p] - 1
    nm = vals[(k, 'name')].strip('"')
    di = int(re.sub(r'\D', '', dfn.get(uid, '0')))
    if yard.get(di, 'null') != 'null':
        n += 1
        hs = fnv(hs, struct.pack('<iii', pos[(uid, 'posX')], pos[(uid, 'posY')], pos[(uid, 'posZ')]))
        hf = fnv(hf, struct.pack('<iii', int(vals[(k, 'x')]), int(vals[(k, 'y')]), int(vals[(k, 'z')])))
print('immobile', n, 'name mismatches', bad, 'S %06x' % (hs >> 8), 'F %06x' % (hf >> 8))
