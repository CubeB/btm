"""cursors: the animations of `anims/cursors.gaf` that the order markers show (4.A.6.2).

The marker's frame is `(tick / (2 * duration)) % nframes` of the entry, so the entry's frame count and duration matter: the spec
gives `cursormove` 8 frames of duration 8 and `pathicon` 1 frame of duration 3 (the stored lists show `cursormove:2` at tick 43 of
`ui-scroll-groups`, 43 / 16 = 2). The other marker entries (the table of 4.A.6: `cursorattack`, `cursorpatrol`, ...) are in no stored
list: the module draws a marker only when the entry exists, so they are made here with 8 frames of duration 8 like `cursormove`
(frame counts and durations made up; the stored counts of the recordings with such orders, `ui-keys`, say a marker is drawn).
"""

MARKERS = ['cursorattack', 'cursorairstrike', 'cursortoofar', 'cursorcapture', 'cursordefend', 'cursorrepair', 'cursorpatrol',
           'cursorpickup', 'cursorteleport', 'cursorrevive', 'cursorreclamate', 'cursorload', 'cursorunload', 'cursormove',
           'cursorselect', 'cursorfindsite', 'cursorred', 'cursorgrn', 'cursornormal', 'cursorhourglass']


def finish(ctx):
    for e in MARKERS:
        if e == 'cursormove' or e not in ctx.gafs.get('anims/cursors.gaf', {}):
            ctx.gaf_entry('anims/cursors.gaf', e, frames=8, loop=1, duration=8)
    ctx.gaf_entry('anims/cursors.gaf', 'pathicon', frames=1, loop=1, duration=3)
