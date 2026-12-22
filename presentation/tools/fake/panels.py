"""The top bar, the bottom panel and the score panel (interface spec 4.5): the side data, the two FNT fonts and the panel pictures.

The stock side data (4.5, "Side data"): SIDE0 ARM and SIDE1 CORE (and the others of `base`, with the same figures), `fonts/console.fnt`
(line height 11; the widths are those that make the stored `text` items' widths come out: the digits and `+-.` as the lists show, the
letters one solution of the system the stored strings give) and `fonts/comix.fnt` (height 14; the digits of the stored items, the rest
guessed), the panel GAFs with the sizes and offsets the stored `sprite` items imply, and the 32xlogos frames.
"""

import struct

# console: widths consistent with every stored colour 83 string (a solution of the linear system, not the real font)
CONSOLE = {' ': 7, '.': 3, '0': 6, '1': 6, '2': 6, '3': 6, '4': 6, '5': 6, '6': 6, '7': 6, '8': 6, '9': 6, ':': 4, '+': 6, '-': 6,
           'A': 7, 'B': 7, 'C': 13, 'D': 4, 'E': 9, 'F': 7, 'G': 8, 'I': 7, 'K': 7, 'L': 7, 'M': 2, 'N': 8, 'P': 7, 'R': 7, 'S': 5,
           'T': 6, 'V': 10, 'W': 14, 'a': 7, 'b': 7, 'c': 8, 'd': 8, 'e': 7, 'f': 13, 'g': 5, 'h': 4, 'i': 3, 'k': 6, 'l': 8, 'm': 7,
           'n': 7, 'o': 2, 'p': 6, 'r': 2, 's': 2, 't': 6, 'u': 14, 'v': 2, 'w': 3, 'y': 5}
COMIX = {'0': 6, '1': 4, '2': 6, '3': 6, '4': 8, '5': 6, '6': 6, '7': 6, '8': 6, '9': 6}

STOCK = [('LOGO', 132, 5, 152, 25), ('LOGO2', 132, 455, 152, 475), ('ENERGYBAR', 471, 12, 598, 14), ('METALBAR', 218, 12, 345, 14),
         ('ENERGYNUM', 529, 18), ('METALNUM', 278, 18), ('ENERGY0', 468, 1), ('METAL0', 215, 1), ('ENERGYMAX', 595, 1),
         ('METALMAX', 341, 1), ('ENERGYPRODUCED', 609, 5), ('METALPRODUCED', 358, 5), ('ENERGYCONSUMED', 609, 17),
         ('METALCONSUMED', 358, 17), ('UNITNAME', 245, 452), ('UNITNAME2', 555, 452), ('DAMAGEBAR', 200, 463, 290, 465),
         ('DAMAGEBAR2', 510, 463, 600, 465), ('UNITMETALMAKE', 350, 458), ('UNITENERGYMAKE', 400, 458), ('UNITMETALUSE', 350, 468),
         ('UNITENERGYUSE', 400, 468), ('MISSIONTEXT', 385, 449), ('NAME', 132, 452), ('DESCRIPTION', 132, 465),
         ('TOTALUNITS', 0, 0), ('TOTALTIME', 0, 0), ('RELOAD1', 0, 0), ('RELOAD2', 0, 0), ('RELOAD3', 0, 0)]


def fnt(height, widths, default=7):
    first = 32
    table = bytearray()
    data = bytearray()
    base = 4 + 2 * (256 - first)
    for c in range(first, 256):
        if c >= 127:
            table += struct.pack('<H', 0)
            continue
        table += struct.pack('<H', base + len(data))
        data += bytes([widths.get(chr(c), default)]) + bytes(height)
    return bytes([height, 0, 0, first]) + bytes(table) + bytes(data)


def subsection(row):
    keys = ['x1', 'y1', 'x2', 'y2']
    return (row[0], [(k, v) for k, v in zip(keys, row[1:])])


def build(ctx):
    sides = []
    for i, (n, c, gaf) in enumerate([('Arm', 'ARMCOM', 'ARMINT'), ('Core', 'CORCOM', 'CORINT'), ('Side2', 'SIDE2COM', 'ARMINT'),
                                     ('Side3', 'SIDE3COM', 'ARMINT'), ('Side4', 'SIDE4COM', 'ARMINT')]):
        pre = 'COR' if i == 1 else 'ARM'
        items = [('name', n), ('nameprefix', pre), ('commander', c), ('font', 'console'), ('intgaf', gaf), ('energycolor', 208), ('metalcolor', 224)]
        sides.append((f'SIDE{i}', items + [subsection(r) for r in STOCK]))
    ctx.write('gamedata/sidedata.tdf', ctx.tdf(sides), overwrite=True)
    ctx.write('fonts/console.fnt', fnt(11, CONSOLE))
    ctx.write('fonts/comix.fnt', fnt(14, COMIX))
    # the panels' pictures: the offsets of the stored sprite items (the origin is the position plus the frame's offsets)
    for gaf, off in (('armint', {'PANELTOP': (1, 0), 'PANELBOT': (0, -33), 'PANELSIDE': (0, 0)}),
                     ('corint', {'PANELTOP': (-31, 39), 'PANELBOT': (0, 0), 'PANELSIDE': (58, 56)})):
        for entry, (xo, yo) in off.items():
            w, h = {'PANELTOP': (513, 32), 'PANELBOT': (513, 32), 'PANELSIDE': (129, 480)}[entry]
            ctx.gaf_entry(f'anims/{gaf}.gaf', entry, 1, sizes=[(w, h, xo, yo)])
    ctx.gaf_entry('textures/logos.gaf', '32xlogos', 11, sizes=[(32, 32, 0, 0)] * 11)


# the unit types the stored bottom panels name: Name, Description, BuildCostMetal, BuildCostEnergy (4.5, "The bottom panel")
UNITS = {'armpw': ('Peewee', 'Infantry Kbot', 53, 697), 'armck': ('Construction KBot', 'Tech Level 1', 120, 2410),
         'armca': (None, 'Construction Aircraft', 0, 0), 'armsolar': ('Solar Collector', 'Produces Energy', 145, 760),
         'armlab': ('Kbot Lab', 'Produces Kbots', 0, 0), 'corfmd': ('Fortitude Missile Defense', 'Anti-nuke defense', 0, 0)}


def finish(ctx):
    import re
    for u in ctx.units.values():
        d = UNITS.get(u.name.lower())
        if d:
            if d[0]:
                u.fbi['Name'] = d[0]
            u.fbi['Description'] = d[1]
            if u.name.lower() == 'armlab':
                u.fbi['MaxDamage'] = 2690  # the stored bar is full at the view's health 2690 (7.9: v = m)
            if d[2]:
                u.fbi['BuildCostMetal'] = d[2]
                u.fbi['BuildCostEnergy'] = d[3]
    # types whose unit panel's bar the stored lists show full: a MaxDamage not above the view's health (made up)
    for u in ctx.units.values():
        if u.name.lower() in ('corak', 'corfmd', 'corcom') and 'MaxDamage' not in u.fbi:
            u.fbi['MaxDamage'] = 1
    # the features' `description`: `Metal` for the metal rock (indestructible, only its name shows), `Tree` with energy 250
    for f in ('rocks', 'trees'):
        path = ctx.root / f'features/{f}.tdf'
        if not path.exists():
            continue
        text = path.read_text('latin-1')

        def add(m):
            name = m.group(1)
            extra = ''
            if name.lower().startswith('rockmetal'):
                extra = 'description=Metal;\n'
            elif name.lower().startswith('tree'):
                extra = 'description=Tree;\nenergy=250;\n'
            return m.group(0) + ('\n' + extra if extra else '')
        text = re.sub(r'\[(\w+)\]\s*\{', add, text)
        ctx.write(f'features/{f}.tdf', text, overwrite=True)
