#!/usr/bin/env python3
"""mission_expect.py RECORDING: the standalone hash (5 hex digits) of the `mission` section a recording of the mission module implies
(its `r Mission#0.*` lines), as tools/statehash_secdump.py prints it for a dump."""
import sys, re, json, struct
sys.path.insert(0, '/data/tools')
import tracerehash as T
vals = {}
for l in open(sys.argv[1]):
    m = re.match(r'  [ro] (Mission#0\.[\w\[\]\.]+) (.*)$', l.rstrip('\n'))
    if m:
        vals.setdefault(m.group(1), m.group(2))
def g(k, d='0'):
    return vals.get('Mission#0.' + k, d)
def i32(v):
    if v.startswith('f32:'): return int(v[4:], 16)
    return int(v) & 0xffffffff
def sstr(v):
    if v == 'null': return 'null'
    m = re.match(r'"(.*)"$', v)
    return 'str:' + (m.group(1).encode().decode('unicode_escape') if m else v)
lines = []
def add(k, v): lines.append((k, v))
def h8(v): return '0x%08x' % (v & 0xffffffff)
ty = int(g('type', '1'))
# the record's final type for the match: the last `type` seen
types = [int(x) for x in re.findall(r'Mission#0\.type (\d+)', open(sys.argv[1]).read())]
ty = types[-1]
add('mission.type', h8(ty)); add('mission.multi', h8(i32(g('multi'))))
add('mission.threshold', h8(i32(g('surfaceMetal')))); add('mission.gravity', h8(i32(g('gravity'))))
add('mission.tidalStrength', h8(i32(g('tidalStrength')))); add('mission.lavaWorld', h8(i32(g('lavaWorld'))))
add('mission.noSeaLevelTrigger', h8(i32(g('noSeaLevelTrigger')))); add('mission.waterDoesDamage', h8(i32(g('waterDoesDamage'))))
add('mission.waterDamage', h8(i32(g('waterDamage')))); add('mission.killMul', h8(i32(g('killMul')))); add('mission.timeMul', h8(i32(g('timeMul'))))
def f(k): return struct.pack('<I', i32(g(k, 'f32:0x00000000')))
add('mission.startMetal', 'hex:' + (f('startMetal0') + f('startMetal1')).hex())
add('mission.startEnergy', 'hex:' + (f('startEnergy0') + f('startEnergy1')).hex())
nu, nr, nf = int(g('unitCount')), int(g('ruleCount')), int(g('featureCount'))
add('mission.unitCount', h8(nu)); add('mission.ruleCount', h8(nr)); add('mission.featureCount', h8(nf))
if ty == 1:
    add('mission.startMetalRest', 'hex:' + b''.join(f('startMetal%d' % k) for k in range(2, 10)).hex())
    add('mission.startEnergyRest', 'hex:' + b''.join(f('startEnergy%d' % k) for k in range(2, 10)).hex())
add('mission.units.count', h8(nu))
for k in range(nu):
    p = f'units[{k}]'
    add(f'mission.units[{k}].name', sstr(g(p + '.name', 'null'))); add(f'mission.units[{k}].ident', sstr(g(p + '.ident', 'null')))
    add(f'mission.units[{k}].initialMission', sstr(g(p + '.initialMission', 'null')))
    b = struct.pack('<iiihhihBB', int(g(p + '.x')), int(g(p + '.y')), int(g(p + '.z')), int(g(p + '.angle')), int(g(p + '.health')),
                    int(g(p + '.creationCountdown')), int(g(p + '.buildPriority')), int(g(p + '.player')), int(g(p + '.flags')))
    add(f'mission.units[{k}]', 'hex:' + b.hex())
add('mission.rules.count', h8(nr))
rb = b''.join(struct.pack('<iihh', int(g(f'rules[{k}].type')), int(g(f'rules[{k}].id')), int(g(f'rules[{k}].x')), int(g(f'rules[{k}].z'))) for k in range(nr))
add('mission.rules', 'hex:' + rb.hex())
add('mission.features.count', h8(nf))
for k in range(nf):
    nm = g(f'features[{k}].name', '""')
    add(f'mission.features[{k}].name', sstr(nm))
    add(f'mission.features[{k}].pos', 'hex:' + struct.pack('<ii', int(g(f'features[{k}].x')), int(g(f'features[{k}].y'))).hex())
schema = T.Schema(json.load(open('/data/data/trace_schema.json')))
w = T.Walker(schema, lines)
w.mission()
print('%05x' % (w.hash.h >> 44))
