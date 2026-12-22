"""mkreal.py: writes real_palette.bin (the retail palette, from the palette of a stored frame, offset 16, 1024 bytes) and real_alp.bin
(the blend table made as host-display.md 4.1 says) beside this file. Run once: python3 -I mkreal.py. The two files are not committed."""
import hashlib, sys
from pathlib import Path
HERE = Path(__file__).parent
pal = open('/data/reference/frames/display-tab-menu/20.bin', 'rb').read()[16:16 + 1024]
R = [pal[4 * i] for i in range(256)]; G = [pal[4 * i + 1] for i in range(256)]; B = [pal[4 * i + 2] for i in range(256)]
idx = list(range(256)); sm = [R[i] + G[i] + B[i] for i in range(256)]
for k in range(256):
    for j in range(k + 1, 256):
        if sm[k] > sm[j]:
            idx[k], idx[j] = idx[j], idx[k]; sm[k], sm[j] = sm[j], sm[k]

def nearest(r, g, b):
    s = r + g + b; best = None; bd = None
    for p in range(256):
        if s - 40 <= sm[p] <= s + 40:
            i = idx[p]; d = (R[i] - r) ** 2 + (G[i] - g) ** 2 + (B[i] - b) ** 2
            if bd is None or d < bd: bd = d; best = i
    if best is None:
        for p in range(256):
            if sm[p] > s + 40: return idx[p]
    return best

blend = bytearray(65536)
for a in range(256):
    for b in range(256):
        blend[a * 256 + b] = a if a == b else nearest((R[a] + R[b]) // 2, (G[a] + G[b]) // 2, (B[a] + B[b]) // 2)
assert hashlib.sha256(blend).hexdigest() == '93ec860f8a5cc85789c3d4b349f1c8f653eca7528a861594da073f9caa17f874'
(HERE / 'real_palette.bin').write_bytes(pal)
(HERE / 'real_alp.bin').write_bytes(bytes(blend))
print('ok')
