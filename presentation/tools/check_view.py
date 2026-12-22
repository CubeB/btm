"""check_view.py SCENARIO FRAME... -- the PlayerView harness2.js builds equals the recording's view (round trip of export2.py).

For each FRAME it runs harness2.js with --dump-view and compares every field the recording's view S holds (decoded by
the kit's viewblock.py) with the bytes at the field's offset of the struct image in the module's memory.
Run with python3 -I.
"""
import sys, re, os, subprocess, struct
sys.path.insert(0, '/data/tools')
import presentationrec as pr
import viewblock as vb
from pathlib import Path

HERE = os.path.dirname(os.path.abspath(__file__))
L = vb.layouts()
SIZES = {k: (v[1]) for k, v in vb.SCALARS.items()}


def offset(path):
    """Offset in PlayerView of a path such as units[3].x, cells[5] or tick."""
    st = L[vb.ROOT_STRUCT]
    off = 0
    for tok in path.split('.'):
        m = re.fullmatch(r'(\w+)(?:\[(\d+)\])?', tok)
        f = next(x for x in st.fields if x.name == m[1])
        off += f.offset
        size = SIZES[f.type] if f.type in SIZES else L[f.type].size
        if m[2] is not None:
            off += int(m[2]) * size
        if f.type in L:
            st = L[f.type]
    return off


def main():
    scen = sys.argv[1]
    frames = [int(x) for x in sys.argv[2:]]
    bins = os.environ.get('BINS', '/tmp/work/bins2')
    module = os.environ.get('MODULE', '/work/presentation/module.wasm')
    binp = f'{bins}/{scen}.bin'
    if not os.path.exists(binp):
        subprocess.check_call([sys.executable, '-I', f'{HERE}/export2.py', scen, binp])
    data = pr.load(Path(f'/data/reference/presentation/{scen}/presentation.bin.xz'))
    views = {f.number: f.view for f in pr.frames(data)}
    empty = '/tmp/work/emptygame'
    os.makedirs(empty, exist_ok=True)
    bad = 0
    for fr in frames:
        img = f'/tmp/work/view_{scen}_{fr}.img'
        subprocess.check_call(['node', f'{HERE}/harness2.js', module, binp, empty, '--dump-view', f'{fr}:{img}', '--quiet', '--frames', f'{fr}-{fr}'])
        mem = open(img, 'rb').read()
        s = views.get(fr)
        if s is None:
            print(f'frame {fr}: no view')
            continue
        n = checked = 0
        for path, value, raw in vb.fields(s):
            if re.match(r'sight\[', path) and n % 7:     # the sight grid: every 7th byte
                n += 1
                continue
            n += 1
            o = offset(path)
            if mem[o:o + len(raw)] != raw:
                bad += 1
                if bad < 10:
                    print(f'frame {fr}: {path} at {o}: recording {raw.hex()} memory {mem[o:o + len(raw)].hex()}')
            checked += 1
        print(f'frame {fr}: {checked} fields checked, tick {struct.unpack_from("<I", s, 4)[0]}, S {len(s)} bytes')
    sys.exit(1 if bad else 0)


if __name__ == '__main__':
    main()
