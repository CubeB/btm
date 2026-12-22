#!/usr/bin/env python3
"""mission_fields.py RECORDING: the line the core's diagnostic (run.rs, note_mission) prints for the mission record the recording holds."""
import sys, re, struct
vals = {}
txt = open(sys.argv[1]).read()
for l in txt.split('\n'):
    m = re.match(r'  [ro] (Mission#0\.[\w\[\]\.]+) (.*)$', l)
    if m: vals.setdefault(m.group(1), m.group(2))
def g(k, d='0'): return vals.get('Mission#0.' + k, d)
def i32(v): return int(v[4:], 16) if v.startswith('f32:') else int(v) & 0xffffffff
def sg(v): return struct.unpack('<i', struct.pack('<I', v))[0]
ty = int(re.findall(r'Mission#0\.type (\d+)', txt)[-1])
nu, nr, nf = int(g('unitCount')), int(g('ruleCount')), int(g('featureCount'))
t = 'm %d %d %x %d %x %d %d %d %d %x %x sm %x %x %x %x n %d %d %d' % (ty, i32(g('multi')), i32(g('surfaceMetal')), sg(i32(g('gravity'))), i32(g('tidalStrength')), i32(g('lavaWorld')), i32(g('noSeaLevelTrigger')), i32(g('waterDoesDamage')), i32(g('waterDamage')), i32(g('killMul')), i32(g('timeMul')), i32(g('startMetal0','f32:0x0')), i32(g('startMetal1','f32:0x0')), i32(g('startEnergy0','f32:0x0')), i32(g('startEnergy1','f32:0x0')), nu, nr, nf)
def fnv(h, b):
    for x in b: h = ((h ^ x) * 16777619) & 0xffffffff
    return h
A = B = 2166136261
cols=[2166136261]*9
pre=[2166136261]*3
for k in range(nu):
    p = f'units[{k}]'
    for f in ('name', 'ident', 'initialMission'):
        v = g(p + '.' + f, 'null')
        if v == 'null': A = fnv(A, b'\xff')
        else:
            s = re.match(r'"(.*)"$', v).group(1).encode()
            A = fnv(fnv(A, s), b'\0')
    b = struct.pack('<iiihhihBB', int(g(p+'.x')), int(g(p+'.y')), int(g(p+'.z')), int(g(p+'.angle')), int(g(p+'.health')), int(g(p+'.creationCountdown')), int(g(p+'.buildPriority')), int(g(p+'.player')), int(g(p+'.flags')))
    B = fnv(B, b)
    for j,(o,l) in enumerate([(0,4),(4,4),(8,4),(12,2),(14,2),(16,4),(20,2),(22,1),(23,1)]): cols[j]=fnv(cols[j], b[o:o+l])
    for j,(o,l) in enumerate([(0,4),(4,4),(8,4)]): pre[j]=fnv(pre[j], b[o:o+l])
    if k == 0:
        t += ' u0 %d %d %d %d %d %d %d' % (int(g(p+'.x')), int(g(p+'.y')), int(g(p+'.z')), int(g(p+'.angle')), int(g(p+'.health')), int(g(p+'.player')), int(g(p+'.flags')))
t += ' A %08x B %08x C' % (A, B) + ''.join(' %06x' % (c>>8) for c in cols)
t += ' P %06x %06x %06x' % tuple(c>>8 for c in pre)
if nr: t += ' r0 %s %s %s %s' % (g('rules[0].type'), g('rules[0].id'), g('rules[0].x'), g('rules[0].z'))
if nf: t += ' f0 %s %s %s' % (g('features[0].name').strip('"'), g('features[0].x'), g('features[0].y'))
print(t)
