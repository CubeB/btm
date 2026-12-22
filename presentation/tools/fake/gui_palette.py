"""gui_palette: the colour table C the widgets make from `palettes/guipal.pal` against the battle palette (interface spec 4.3.2, frontend
spec 4.A.1.5): C[0] 0, C[2] 2, C[4] 213, C[7] 85, C[8] 90, C[9] 9, C[10] 233, C[12] 211, C[14] 194, C[15] 255, C[17] 82, C[20] 84.

`common.guipal` (the framework's) already makes entries 0 to 15 (`UI_COLOUR`: the stored lists' colours) and leaves the others to be their
own palette index; the frontend spec names C[17] = 82 and C[20] = 84 too (the gray border's and the pressed button's fill, which no battle
list draws), so the two entries are made to be the colours of palette entries 82 and 84. `palette.py` writes the file in its own `finish`
with `ctx.guipal`, so the framework's function is wrapped here at `build` time and every later call makes the table with them.
"""

EXTRA = {17: 82, 20: 84}


def build(ctx):
    orig = ctx.guipal

    def guipal(pal):
        out = bytearray(orig(pal))
        for n, i in EXTRA.items():
            out[4 * n:4 * n + 4] = pal[4 * i:4 * i + 4]
        return bytes(out)

    ctx.guipal = guipal
