"""A made-up recording for a smoke test of the rarely used kinds (teleport, thrust, wake, bubbles, weapon smoke, plume, white and
black smoke): d_synth.py OUT; then DUMP=<frame> node d_harness.js MODULE OUT."""
import json
import struct
import sys

out = sys.argv[1]


def ev(tick, kind, args):
    a = list(args) + [0] * 12
    rec = struct.pack('<i', tick) + struct.pack('<HH', kind, 0) + struct.pack('<6i', *a[:6])
    if len(args) > 6:
        rec += struct.pack('<i', tick) + struct.pack('<HH', kind, 0x8000) + struct.pack('<6i', *a[6:12])
        return rec, 2
    return rec, 1


def P(x, y, z):
    return [x << 16, y << 16, z << 16]


events = {
    2: [ev(2, 5, P(600, 20, 500) + P(700, 20, 600) + [30, 5]),
        ev(2, 6, P(600, 20, 500) + P(610, 20, 505) + [1, 6, 7]),
        ev(2, 7, P(650, 10, 520) + P(700, 10, 560) + [8, 2]),
        ev(2, 8, P(650, 10, 520) + P(700, 10, 560) + [8, 7]),
        ev(2, 9, P(600, 20, 500) + [9]),
        ev(2, 10, P(600, 20, 500) + [4]),
        ev(2, 28, P(610, 20, 500) + [5]),
        ev(2, 29, P(620, 20, 500) + [9]),
        ev(2, 4, P(620, 20, 500) + P(630, 30, 510) + P(660, 40, 500) + [6]),
        ev(2, 13, [1]), ev(2, 22, [1])],
}
view = bytearray(1144 + 7 * 4)
struct.pack_into('<I', view, 20, 100)
struct.pack_into('<I', view, 24, 100)
struct.pack_into('<i', view, 40, -186)
struct.pack_into('<i', view, 44, -5058)
struct.pack_into('<i', view, 48, 8155)
struct.pack_into('<i', view, 36, 100)
o = open(out, 'wb')
o.write(struct.pack('<IIIII', 2302, 1402, 640, 480, 0))
for f in range(1, 40):
    evs = events.get(f - 3, [])
    blob = b''.join(e[0] for e in evs)
    n = sum(e[1] for e in evs)
    v = bytes(view) if f >= 4 else b''
    o.write(struct.pack('<IIIIIII', f, f - 3 if f >= 4 else 0, 1 if f >= 4 else 0, 1 if f == 4 else 0, 0, n, len(v)))
    o.write(blob)
    o.write(v)
o.close()
json.dump({'views': {}, 'scrolls': [], 'items': {}, 'frames': 39}, open(out + '.json', 'w'))
