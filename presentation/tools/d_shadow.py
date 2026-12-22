"""Reference for 4.D.6.4: the explosion shadow pictures from a crtSeed (checks the hashes of 7.D E6)."""
import math
import sys


def hb(b):
    h = 0xcbf29ce484222325
    m = (1 << 64) - 1
    i = 0
    while i + 8 <= len(b):
        w = int.from_bytes(b[i:i + 8], 'little')
        h = ((h ^ w) * 0x100000001b3) & m
        i += 8
    while i < len(b):
        h = ((h ^ b[i]) * 0x100000001b3) & m
        i += 1
    return h


def run(seed):
    st = [seed]
    cnt = [0]

    def draw():
        st[0] = (st[0] * 214013 + 2531011) & 0xffffffff
        cnt[0] += 1
        return (st[0] >> 16) & 0x7fff

    out = []
    for anim, (frames, base, step) in enumerate([(12, 64, 4), (15, 128, 7), (15, 200, 11)]):
        for i in range(frames):
            s = base - step * i
            half = s // 2
            hd = float(half)
            px = bytearray()
            for y in range(s):
                dy = hd - y
                dy2 = 1.33 * (dy * dy)
                for x in range(s):
                    dx = hd - x
                    n = draw() * 10 // 32768
                    d = math.sqrt(dy2 + (dx * dx)) + float(n)
                    v = int(32.0 * (d / hd)) & 0xff
                    c = (32 - v) & 0xff
                    p = 255 if c >= 0x22 else (0x6e if c >= 0x20 else (c + 0x4f) & 0xff)
                    px.append(p)
            out.append((anim, i, s, hb(bytes(px))))
    return out, cnt[0]


if __name__ == '__main__':
    for seed in (int(a) for a in sys.argv[1:]):
        o, c = run(seed)
        print(seed, 'draws', c)
        for t in o:
            print(t[0], t[1], t[2], '%016x' % t[3])
