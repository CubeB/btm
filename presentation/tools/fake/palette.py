"""palette: a `palettes/palette.pal` whose gray table (4.E.11) is the one the stored lists show.

`tools/learn_gray.py` read from the stored `RADAR MAPPED` pictures which gray index the game gives each picture index (11 of
them: the picture's colours). The real palette is not in the kit, so this one is made up to give the same table entries through the
rule of 4.E.11: the gray index `g` is a pure gray `(m, m, m)` of its own level, and each picture index `i` that maps to it is
a colour of the same sum `3m` that is not gray (so `g` alone has the smallest distance). Everything else is the base palette.
"""
import json
from pathlib import Path

HERE = Path(__file__).parent


def pictures_take(ctx, pal):
    """The pictures of `bitmaps/` (but the glamour ones) carry the game's palette, so that the colour table made against any of them is the
    one made against `palettes/palette.pal` (frontend spec 4.A.1.5: C[0] 0, C[2] 2, C[4] 213, C[7] 85, ...)."""
    rgb = b''.join(bytes(pal[4 * i:4 * i + 3]) for i in range(256))
    for f in sorted((ctx.root / 'bitmaps').glob('*.PCX')):
        d = f.read_bytes()
        if len(d) > 769 and d[-769] == 12:
            f.write_bytes(d[:-768] + rgb)


def finish(ctx):
    if (HERE / 'real_palette.bin').exists():
        ctx.write('palettes/palette.pal', (HERE / 'real_palette.bin').read_bytes(), overwrite=True)
        ctx.write('palettes/palette.alp', (HERE / 'real_alp.bin').read_bytes(), overwrite=True)
        ctx.write('palettes/guipal.pal', ctx.guipal((HERE / 'real_palette.bin').read_bytes()), overwrite=True)
        pictures_take(ctx, (HERE / 'real_palette.bin').read_bytes())
        return
    gray = json.load(open(HERE / 'gray.json'))
    pal = bytearray(ctx.palette())
    level = {}
    for i, g in sorted(gray.items(), key=lambda kv: (kv[1], int(kv[0]))):
        g = int(g)
        if g not in level:
            level[g] = 40 + 12 * len(level)
    taken = {g: [3 * m] * 1 for g, m in level.items()}
    for g, m in level.items():
        pal[4 * g:4 * g + 3] = bytes([m, m, m])
    n = {}
    for i, g in sorted(gray.items(), key=lambda kv: int(kv[0])):
        i, g = int(i), int(g)
        m = level[g]
        k = n.get(g, 0) + 1
        n[g] = k
        pal[4 * i:4 * i + 3] = bytes([m + k, m - k // 2 - 1 if k else m, m - k + k // 2 + 1])
    ctx.write('palettes/palette.pal', bytes(pal), overwrite=True)
    pictures_take(ctx, bytes(pal))
