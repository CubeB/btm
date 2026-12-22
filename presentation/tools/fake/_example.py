"""An example plug-in (not loaded: names starting with `_` are skipped). Copy it to fake/<name>.py to make one.

A plug-in defines `build(ctx)` and, if it needs the other plug-ins' definitions first, `finish(ctx)`. It never edits the
framework or `base.py`; to replace what `base` wrote it passes `overwrite=True` or registers the same key again.
"""


def build(ctx):
    # a feature definition file (the features chapter's plug-in writes these from the stored lists)
    ctx.write('features/example.tdf', ctx.tdf([
        ('Tree1', [('object', 'tree1'), ('footprintx', 1), ('footprintz', 1), ('height', 40)]),
    ]), overwrite=False)
    # a GAF entry: 3 frames of 20 ticks, picture sizes from fake/picsizes.json when they were learned
    ctx.gaf_entry('anims/fx.gaf', 'ExampleBoom', frames=3, loop=0, duration=20)
    # a weapon record: ID 7 with the keys the weapons chapter reads
    ctx.weapon(7, 'EXAMPLE', rendertype=1, model='missile', soundstart='cannon1')
    # a unit definition at the next free index (the names of the table must sort by index; base fills the rest)
    # ctx.unit(29, 'ARMEXAMPLE', objectname='armexample', pieces=['base', 'turret'], cobn=2, footprint=(2, 2), height=20 * 65536)


def finish(ctx):
    # everything the plug-ins registered can be changed here, e.g. the map
    m = ctx.maps['The Pass']
    # m.heights[z][x] = byte; m.feature_cells[(x, z)] = index into m.feature_names
