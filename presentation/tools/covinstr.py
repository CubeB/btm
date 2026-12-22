"""covinstr.py IN.wasm OUT.wasm [BASE] -- instruments every defined function of a module to write a 1 at BASE + its index at entry (for tools/harness2.js with COVBASE=BASE).
Prints the function names by index to OUT.names."""
import subprocess, sys, re
src, dst = sys.argv[1], sys.argv[2]; base = int(sys.argv[3]) if len(sys.argv) > 3 else 0x18000000
wat = subprocess.run(['wasm-tools', 'print', src], capture_output=True, text=True, check=True).stdout.split('\n')
BLOCKS = len(sys.argv) > 4 and sys.argv[4] == 'blocks'
BLOCKBASE = 4096
blocks = []; cur = -1
out = []; names = {}
nfunc = 0
# count imported functions and defined ones
for l in wat:
    m = re.match(r'  \((import|func) .*\(;(\d+);\)', l)
    if m and (m.group(1) == 'func' or ' (func ' in l): nfunc = max(nfunc, int(m.group(2)) + 1)
covidx = nfunc
i = 0
while i < len(wat):
    l = wat[i]
    m = re.match(r'  \(func (\$\S+ )?\(;(\d+);\)', l)
    if m:
        idx = int(m.group(2)); names[idx] = m.group(1) or ''
        out.append(l); i += 1
        while i < len(wat) and re.match(r'    \(local ', wat[i]):
            out.append(wat[i]); i += 1
        out.append('    i32.const %d' % idx)
        out.append('    call %d' % covidx)
        cur = idx
        continue
    out.append(l); i += 1
    if BLOCKS and re.match(r'\s+(if|else|loop|block)\b', l) and not l.strip().startswith('(') :
        bid = len(blocks); blocks.append((cur, i))
        out.append('    i32.const %d' % (BLOCKBASE + bid))
        out.append('    call %d' % covidx)
# the last line is `)` closing the module: add the recorder function before it
assert out[-1].strip() == ')' or out[-2].strip() == ')'
while out and out[-1].strip() == '': out.pop()
close = out.pop()
out.append('  (func (;%d;) (param i32)' % covidx)
out.append('    i32.const %d' % base)
out.append('    local.get 0')
out.append('    i32.add')
out.append('    i32.const 1')
out.append('    i32.store8')
out.append('  )')
out.append(close)
open(dst + '.wat', 'w').write('\n'.join(out) + '\n')
subprocess.run(['wasm-tools', 'parse', dst + '.wat', '-o', dst], check=True)
open(dst + '.blocks', 'w').write('\n'.join('%d %d %d' % (BLOCKBASE + k, f, ln) for k, (f, ln) in enumerate(blocks)) + '\n')
open(dst + '.names', 'w').write('\n'.join('%d %s' % (k, v) for k, v in sorted(names.items())) + '\n')
print('functions', len(names), 'recorder', covidx)
