#!/usr/bin/env python3
"""Maps offsets of the serialised view (S, after the 8-byte file header) to field paths of a stored view file.
usage: viewoff.py FILE.bin OFFSET[+LEN] ..."""
import sys
sys.path.insert(0, '/data/tools')
import viewblock as vb
data = open(sys.argv[1], 'rb').read()
raw = data[8:]
flds = vb.fields(raw)
pos = 0
spans = []
for path, val, b in flds:
    spans.append((pos, pos + len(b), path, val))
    pos += len(b)
for a in sys.argv[2:]:
    o, _, n = a.partition('+')
    o = int(o); n = int(n or 1)
    for s, e, path, val in spans:
        if s < o + n and o < e:
            print(a, path, val, '(%d..%d)' % (s, e))
