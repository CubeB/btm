#!/usr/bin/env python3
"""errcodes.py CODE...: the string literals of the core and of the modules whose diag_code (run.rs) is CODE."""
import re,sys,zlib,glob
codes=set(map(int,sys.argv[1:]))
def code(m):
    m=m.split(b'{')[0].split(b'"')[0]
    b=bytes(x for x in m if not 48<=x<=57)[:40]
    return 16+(zlib.crc32(b)%200)
lits=set()
for f in glob.glob('/work/core/src/**/*.rs',recursive=True):
    for m in re.finditer(rb'"((?:[^"\\\n]|\\.)*)"',open(f,'rb').read()):
        lits.add(m.group(1).replace(b'\\"',b'"'))
for f in glob.glob('/work/core/modules/*.wasm'):
    for m in re.finditer(rb'[\x20-\x7e]{6,}',open(f,'rb').read()):
        lits.add(m.group(0))
for l in sorted(lits):
    if code(l) in codes: print(code(l),l.decode('latin1'))
