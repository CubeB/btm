#!/usr/bin/env python3
# Writes src/fbi_tab.rs: the table of the FBI rules (specs/units.md, section 4, "The FBI rules"), one record for each
# field the table reads in order: kind, a 16-bit word, the key and a NUL; a record of kind 0 ends it.
# Kinds: '1' '2' '4' an integer stored in that many bytes at the offset, 'f' an integer to a float, 'd' a double to a float,
# 'x' a 16.16 number, 'b' the same with the default 0x10000, 'm' with the default 2 * maxvelocity, 'c' the moving cloak cost,
# 'F' a bit field of `flags1` (word: bit, width << 8, default 0), 'S' the same with the default 2, 'G' of `flags2`.
import struct, sys
T = [
 ('f', 390, 'buildcostenergy'), ('f', 394, 'buildcostmetal'),
 ('x', 402, 'maxvelocity'), ('x', 410, 'brakerate'), ('x', 414, 'acceleration'),
 ('b', 418, 'bankscale'), ('b', 426, 'damagemodifier'), ('x', 422, 'pitchscale'),
 ('m', 430, 'moverate1'), ('m', 434, 'moverate2'),
 ('2', 442, 'turnrate'), ('1', 556, 'waterline'), ('1', 554, 'transportsize'), ('1', 555, 'transportcapacity'),
 ('d', 450, 'energymake'), ('d', 454, 'energyuse'), ('d', 458, 'metalmake'), ('d', 462, 'extractsmetal'),
 ('1', 557, 'makesmetal'), ('d', 466, 'windgenerator'), ('d', 470, 'tidalgenerator'),
 ('d', 482, 'energystorage'), ('d', 486, 'metalstorage'),
 ('4', 490, 'buildtime'), ('2', 510, 'workertime'), ('2', 512, 'healtime'), ('4', 506, 'maxdamage'),
 ('2', 514, 'sightdistance'), ('2', 516, 'radardistance'), ('2', 518, 'sonardistance'),
 ('2', 522, 'radardistancejam'), ('2', 524, 'sonardistancejam'), ('1', 559, 'bmcode'),
 ('f', 474, 'cloakcost'), ('c', 478, 'cloakcostmoving'), ('2', 520, 'mincloakdistance'),
 ('2', 528, 'buildangle'), ('2', 530, 'builddistance'), ('2', 538, 'sortbias'),
 ('2', 540, 'cruisealt'), ('2', 532, 'maneuverleashlength'), ('2', 534, 'attackrunlength'), ('2', 536, 'kamikazedistance'),
 ('S', 0 | 2 << 8, 'standingmoveorder'), ('S', 2 | 2 << 8, 'standingfireorder'),
]
F1 = [('init_cloaked', 4), ('downloadable', 5), ('builder', 6), ('zbuffer', 7), ('stealth', 8), ('isairbase', 9),
 ('istargetingupgrade', 10), ('canfly', 11), ('canhover', 12), ('teleporter', 13), ('hidedamage', 14), ('shootme', 15),
 ('armoredstate', 17), ('activatewhenbuilt', 18), ('floater', 19), ('upright', 20), ('amphibious', 21), ('isfeature', 24),
 ('noshadow', 25), ('immunetoparalyzer', 26), ('hoverattack', 27), ('kamikaze', 28), ('antiweapons', 29), ('digger', 30)]
F2 = [('mobilestandorders', 0), ('firestandorders', 1), ('onoffable', 2), ('canstop', 3), ('canattack', 4), ('canguard', 5),
 ('canpatrol', 6), ('canmove', 7), ('canload', 8), ('canreclamate', 9), ('canreclamate', 10), ('canresurrect', 11),
 ('cancapture', 12), ('candgun', 14), ('norestrict', 15), ('showplayername', 17), ('commander', 18), ('cantbetransported', 19)]
for k, b in F1: T.append(('F', b | 1 << 8, k))
for k, b in F2: T.append(('G', b if b > 255 else b | 1 << 8, k))
out = bytearray()
for k, w, key in T:
    out += k.encode() + struct.pack('<H', w) + key.encode() + b'\0'
out += b'\0'
with open(sys.argv[1], 'w') as f:
    f.write('// Made by tools/gen_fbi.py.\nstatic FBI_T: [u8; %d] = [\n' % len(out))
    for i in range(0, len(out), 24):
        f.write('    ' + ', '.join(str(x) for x in out[i:i+24]) + ',\n')
    f.write('];\n')
