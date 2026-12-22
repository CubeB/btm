"""radlogo: the minimap's 4 by 4 picture of a unit (`anims/fx.gaf:radlogo:<colour>`, 4.E.12).

The stored `picture @RADAR FINAL` lines of the load frame show it, drawn over the mapped surface at a unit: origin offset 1 1,
transparent corners, a ring of index 89 and an inside of 227 for the colour 0 and 212 for the colour 1 (the two colours the
lists show). The colours the lists do not show are made up: the inside steps down by 15 for each colour.
"""


def finish(ctx):
    GafSpec = type(ctx.gafs['anims/fx.gaf']['radlogo'])
    spec = GafSpec(ctx.gafs['anims/fx.gaf']['radlogo'].loop)
    for c in range(10):
        inner = 227 - 15 * c
        t = 9
        rows = [[t, 89, 89, t], [89, inner, inner, 89], [89, inner, inner, 89], [t, 89, 89, t]]
        spec.frames.append((ctx.Frame(4, 4, 1, 1, t, rows=rows), 3))
    ctx.gafs['anims/fx.gaf']['radlogo'] = spec
