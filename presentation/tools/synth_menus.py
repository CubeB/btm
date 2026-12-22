"""synth_menus.py OUT.bin NFRAMES "frame:kind,a,b[;kind,a,b...]" ... [--seed N] -- a recording of a session at the menus that never
starts a match: NFRAMES frames with no view, the given input events in their frames (kinds of docs/ui-log.md: 1 key down, 2 key up,
3 character, 4 mouse move, 5 left down, 6 left up, 7 right down, 8 right up). For smoke tests of the screens no stored scenario reaches:

    python3 -I synth_menus.py /tmp/work/synth.bin 60 "21:4,188,402" "22:5,188,402" "23:6,188,402"
    node harness2.js ../module.wasm /tmp/work/synth.bin /tmp/work/game --out /tmp/work/out/synth

Run with python3 -I.
"""
import sys, struct

def main():
    a = sys.argv[1:]
    out, n = a[0], int(a[1])
    seed = 3122
    ev = {}
    rest = a[2:]
    if '--seed' in rest:
        i = rest.index('--seed')
        seed = int(rest[i + 1])
        del rest[i:i + 2]
    for r in rest:
        f, evs = r.split(':', 1)
        for e in evs.split(';'):
            k, x, y = (int(v) for v in e.split(','))
            ev.setdefault(int(f), []).append((k, x, y))
    o = open(out, 'wb')
    o.write(b'PR2\0')
    o.write(struct.pack('<7i', seed, 640, 480, 0, 0, 0, 0))
    o.write(b''.ljust(256, b'\0'))
    o.write(struct.pack('<5i', 0, 0, 0, 0, 0))
    for f in range(1, n + 1):
        inputs = ev.get(f, [])
        o.write(struct.pack('<10I', f, 0, 0, 0, 0, len(inputs), 0, 0, 0, 0))
        for i in inputs:
            o.write(struct.pack('<iii', *i))
    o.close()

main()
