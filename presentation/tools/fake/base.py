"""base: what any run needs (palettes, sound tables, side and movement data, the unit table, The Pass, the GAF files).

The sound tables are those the earlier made-up files had (tools/gen_files.py): 42 named sounds, the weapon sounds at 42 and
up, one sound category and one unit definition for each of 400 unit definition indices. The unit definitions are real
names where a stored list names the type (fake/learned.json), and fillers that sort in between otherwise.
"""
import re
import os
from collections import deque
from common import unesc

NAMED = ['ADDBUILD', 'SUBBUILD', 'OPTIONS', 'PANEL', 'EXIT', 'MessageArrived', 'TREEBURN', 'Victory Condition', 'BGM',
         'IMMEDIATEORDERS', 'SELECTSQUAD', 'SMALLBUTTON', 'SelectMultipleUnits', 'SKIRMISH', 'OKTOBUILD', 'CREATESQUAD',
         'BIGBUTTON', 'SPECIALORDERS', 'NOTOKTOBUILD', 'SETMOVEORDERS', 'SETFIREORDERS', 'ORDERSBUTTON', 'BUILDBUTTON',
         'NEXTBUILDMENU', 'PREVIOUS', 'BIGBUTTON2', 'SMLBUTTON', 'CANCEL', 'MAPINFO']
WEAPON_SOUNDS = ("42 bombrel, 43 xplomed2, 46 rocklit3, 47 xplosml2, 48 torpedo1, 49 xplodep2, 51 torpedo2, 52 xplodep3, 53 armsml2, "
                 "54 lasrhit1, 55 armsml3, 57 lasrfir1, 58 lasrhit2, 59 disigun1, 60 xplomas2, 63 xplosml3, 65 lashit, 67 xplonuk3, "
                 "68 lasrlit1, 69 Rockhvy1, 70 xplomed4, 72 misicbm1, 73 rockhvy2, 75 canlite3, 76 cannon1, 77 xplomed3, 78 rocklit1, "
                 "79 xplomed1, 80 xplolrg4, 82 xplolrg3, 83 xplonuk4, 84 Lasrmas2, 85 cannhvy5, 86 lasrfir3, 87 lasrfast, 88 lasrlit3, "
                 "89 cannon2, 90 cannon3, 92 cannhvy1, 93 splshbig, 99 exmine1, 100 xplosml4")
SPEECH = ["select", "underattack", "activate", "deactivate", "ok", "arrived", "cant", "unitcomplete", "build", "repair", "working",
          "load", "unload", "cloak", "uncloak", "capture", "count5", "count4", "count3", "count2", "count1", "count0", "canceldestruct"]
N_DEFS = 400
# footprint (cells) and model height (pixels) of the types the stored lists name; made up (4.C.3 needs both)
GUESS = {'armcom': ((2, 2), 24), 'corcom': ((2, 2), 24), 'armpw': ((1, 1), 16), 'corak': ((1, 1), 16), 'armlab': ((6, 6), 40),
         'armllt': ((2, 2), 28), 'armsolar': ((5, 5), 24), 'corfmd': ((4, 4), 40)}
MAXDAMAGE = {'armsolar': 326, 'armcom': 3000, 'armck': 700, 'armca': 280, 'armbull': 2100, 'armpw': 250, 'armflash': 625}
BUILDERS = {'armcom', 'corcom', 'armlab', 'armck', 'armca'}
FEATURE_NAMES = ['RockMetal3', 'Tree1', 'Tree2', 'Tree3', 'Tree4', 'Tree6', 'Tree5']  # the map's own, in the file's order (4.B.2)


def build(ctx):
    pal = ctx.palette()
    ctx.write('palettes/palette.pal', pal)
    ctx.write('palettes/guipal.pal', ctx.guipal(pal))
    ctx.write('palettes/palette.alp', ctx.alp())
    sound(ctx)
    ctx.write('gamedata/sidedata.tdf', ctx.tdf([
        (f'SIDE{i}', [('name', n), ('commander', c), ('font', 'console')])
        for i, (n, c) in enumerate([('Arm', 'ARMCOM'), ('Core', 'CORCOM'), ('Side2', 'SIDE2COM'), ('Side3', 'SIDE3COM'), ('Side4', 'SIDE4COM')])]))
    ctx.write('gamedata/moveinfo.tdf', ctx.tdf([
        (f'CLASS{i}', [('Name', n), ('FootprintX', fx), ('FootprintZ', fz)])
        for i, (n, fx, fz) in enumerate([('KBOTSF2', 2, 2), ('TANKSH2', 2, 2), ('HOVER3', 3, 3)])]))
    units(ctx)
    the_pass(ctx)
    gafs(ctx)


def sound(ctx):
    names = list(NAMED)
    while len(names) < 42:
        names.append('FILLERN%d' % len(names))
    ctx.write('gamedata/allsound.tdf', ''.join('// c\n[%s]\n{\n\tsound=%s_f;\n\tvolume=1;\n}\n' % (n, n.lower().replace(' ', '_')) for n in names[:42]))
    m = {int(p.split()[0]): p.split()[1] for p in WEAPON_SOUNDS.split(', ')}
    # IDs 10000 and up: no weapon of a battle plug-in uses them; the sound part reads these records in file order
    ctx.write('weapons/00sound.tdf', ''.join('[W%d]\n{\n\tID=%d;\n\tsoundstart=%s;\n\tdamage { default=1; }\n}\n' % (i, 10000 + i, m.get(i, 'wfill%d' % i))
                                              for i in range(42, 101)))
    t = ''
    for d in range(1, N_DEFS + 1):
        t += '[CAT%d]\n{\n' % d + ''.join('\t%s=%s_%d;\n' % (k, k, d) for k in SPEECH) + '}\n'
    ctx.write('gamedata/sound.tdf', t)


def units(ctx):
    L = ctx.learned
    for name, t in L['types'].items():
        fp, h = GUESS.get(name, ((2, 2), 24))
        fbi = {'Builder': 1} if name in BUILDERS else {}
        if name in MAXDAMAGE:
            fbi['MaxDamage'] = MAXDAMAGE[name]
        ctx.unit(t['def'], name.upper(), objectname=t['model'], pieces=t['pieces'], cobn=t['cob'], footprint=fp, height=h * 65536, fbi=fbi)
    ctx.model3do('missile', ['missile', 'missile flare'])
    for m, pcs in L['models'].items():
        if m != 'missile' and m not in {t['model'] for t in L['types'].values()}:
            ctx.model3do(m, pcs)


def filler_names(known, n):
    """A name for each index 1..n that sorts by index and keeps the names of `known` {index: name} where they are."""
    out = {}
    idxs = sorted(known)
    for i in range(1, n + 1):
        if i in known:
            out[i] = known[i]
            continue
        below = max((j for j in idxs if j < i), default=None)
        if below is None:
            out[i] = '!%03d' % i
        else:
            above = min((j for j in idxs if j > i), default=None)
            base = known[below].lower()
            out[i] = base + '~%03d' % (i - below)
            if above is not None:
                assert out[i].lower() < known[above].lower(), (out[i], known[above])
    return out


def finish(ctx):
    known = {i: u.name for i, u in ctx.units.items()}
    for k in ctx.learned['defs']:
        i = int(k)
        assert i <= N_DEFS
    names = filler_names(known, N_DEFS)
    for i, nme in names.items():
        if i not in ctx.units:
            ctx.unit(i, nme.upper(), objectname='filler', footprint=(2, 2))
    ctx.model3do('filler', ['base'], height=16 * 65536)
    if getattr(ctx, 'mission_useonly', False):
        names = [u.name for i, u in sorted(ctx.units.items())]
        if os.environ.get('FAKE_DROP'):
            names = names[int(os.environ['FAKE_DROP']):]
        ctx.write('camps/useonly/ALLUNITS.tdf', ''.join('[%s]\n{\n}\n' % n for n in names))


def the_pass(ctx):
    L = ctx.learned
    W, H = 224, 102
    m = ctx.map('The Pass', W, H)
    # heights: the whole y of the ground units of the stored views, spread to every cell (nearest known)
    known = {tuple(map(int, k.split(','))): v for k, v in L['heights'].items()}
    grid = [[None] * W for _ in range(H)]
    q = deque()
    for (cx, cz), v in known.items():
        if 0 <= cx < W and 0 <= cz < H:
            grid[cz][cx] = v
            q.append((cx, cz))
    if not q:
        grid[0][0] = 0
        q.append((0, 0))
    while q:
        x, z = q.popleft()
        for dx, dz in ((1, 0), (-1, 0), (0, 1), (0, -1)):
            a, b = x + dx, z + dz
            if 0 <= a < W and 0 <= b < H and grid[b][a] is None:
                grid[b][a] = grid[z][x]
                q.append((a, b))
    m.heights = grid
    m.sea = L.get('sea', 0)
    m.feature_names = list(FEATURE_NAMES)
    m.feature_cells = {(cx, cz): fi for cx, cz, fi in L['features']}
    # the minimap block: with ALP[a << 8 | b] = a, the radar picture is m[2r][2c]
    r = L['radar']
    pix = bytes.fromhex(r['hex'])
    MW = MH = 252
    mm = bytearray(MW * MH)
    for row in range(MH):
        for col in range(MW):
            rr, cc = min(row // 2, r['h'] - 1), min(col // 2, r['w'] - 1)
            mm[row * MW + col] = pix[rr * r['w'] + cc]
    m.minimap = (MW, MH, bytes(mm))
    starts = L['starts']
    pos = [starts.get(str(i)) or [560 + 400 * i, 240 + 200 * i] for i in range(2)]
    sp = ''.join('\t\t\t\t[special%d]\n\t\t\t\t\t{\n\t\t\t\t\tspecialwhat=StartPos%d;\n\t\t\t\t\tXPos=%d;\n\t\t\t\t\tZPos=%d;\n\t\t\t\t\t}\n' % (i, i + 1, p[0], p[1])
                 for i, p in enumerate(pos))
    schema = lambda n, ty: ('\t[Schema %d]\n\t\t{\n\t\ttype=%s;\n\t\tSurfaceMetal=3;\n' % (n, ty)
                            + '\t\t[specials]\n\t\t\t{\n' + sp + '\t\t\t}\n\t\t[features]\n\t\t\t{\n\t\t\t}\n\t\t}\n')
    import os
    mission = os.environ.get('FAKE_MISSION') == '1'
    m.ota = ('[GlobalHeader]\n\t{\n\tmissionname=The Pass;\n\tplanet=Green Planet;\n\tlavaworld=0;\n'
             + ('\tuseonlyunits=ALLUNITS;\n' if mission else '')
             + schema(0, 'Network 1') + (schema(1, 'Easy') if mission else '') + '\t}\n')
    if mission:
        # a use-only list that holds every definition of the table: the indices stay those of the views
        ctx.mission_useonly = True


def gafs(ctx):
    L = ctx.learned
    glyph = {}
    for key, v in ctx.picsizes.items():
        m = re.match(r'^(anims/hattfont\d+\.gaf):(.*):(\d+):(-?\d+),(-?\d+)$', key)
        if m:
            glyph.setdefault((m[1], unesc(m[2])), {})[int(m[3])] = (v[0], v[1], int(m[4]), int(m[5]))
    for file, entries in L['gafs'].items():
        for entry, top in entries.items():
            if (file, entry) in glyph:
                g = glyph[(file, entry)]
                hi = g[73][1] if 73 in g else 14
                sizes = []
                for c in range(256):
                    if c in g:
                        w, h, xo, yo = g[c]
                        sizes.append((w, h, xo, yo + hi))
                    else:
                        sizes.append((7, hi, 0, hi))
                ctx.gaf_entry(file, entry, 256, loop=0, sizes=sizes)
            else:
                ctx.gaf_entry(file, entry, max(top, 0) + 1)
    for e in ('radlogo', 'radlogohigh', 'nuclogo'):
        if e not in ctx.gafs.get('anims/fx.gaf', {}):
            ctx.gaf_entry('anims/fx.gaf', e, 2 if e == 'radlogo' else 1)
