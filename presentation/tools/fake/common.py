"""Writers of the game's binary and text formats (docs/files-gate.md) and the context plug-ins build into.

Only this file and build_all.py are the framework; a plug-in is any other fake/<name>.py that defines `build(ctx)` (and
optionally `finish(ctx)`): see README.md. Run with python3 -I.
"""
import os, re, json, struct
from pathlib import Path

HERE = Path(__file__).resolve().parent
TOOLS = HERE.parent
UI_COLOUR = [0, 4, 2, 6, 213, 5, 203, 85, 90, 9, 233, 32, 211, 253, 194, 255]


def esc(s):
    """A name as the display log writes it (also the key form of fake/picsizes.json)."""
    if s == '':
        return '-'
    o = ''.join('%%%02X' % ord(c) if (ord(c) < 0x21 or ord(c) > 0x7e or c in '%,#') else c for c in s)
    return '%2D' if o == '-' else o


def unesc(s):
    return re.sub(r'%([0-9A-Fa-f]{2})', lambda m: chr(int(m[1], 16)), s)


# ---------------------------------------------------------------------------------------------------------------
# Binary writers (the layouts of docs/files-gate.md, as tools/filesfixtures.py of the kit writes them)

class Blob:
    """A file laid out front to back: `take` reserves bytes, `put` appends, `string` appends a NUL-ended name."""

    def __init__(self):
        self.data = bytearray()

    def take(self, n):
        at = len(self.data)
        self.data.extend(b'\0' * n)
        return at

    def put(self, raw):
        at = len(self.data)
        self.data.extend(raw)
        return at

    def string(self, name):
        return self.put(name.encode('latin-1') + b'\0')


def cob(scripts, pieces, statics=0, pairs=(), code=(), version=4):
    """A COB script: scripts [(name, start)], pieces [name]."""
    code = list(code)
    pairs = list(pairs)
    b = Blob()
    b.take(44)
    code_at = b.put(struct.pack('<%di' % len(code), *code))
    starts_at = b.put(struct.pack('<%di' % len(scripts), *[s for _, s in scripts]))
    names_at = b.take(4 * len(scripts))
    pieces_at = b.take(4 * len(pieces))
    pairs_at = b.take(8 * len(pairs))
    for i, (name, _) in enumerate(scripts):
        struct.pack_into('<i', b.data, names_at + 4 * i, b.string(name))
    for i, name in enumerate(pieces):
        struct.pack_into('<i', b.data, pieces_at + 4 * i, b.string(name))
    for i, (word, name) in enumerate(pairs):
        struct.pack_into('<ii', b.data, pairs_at + 8 * i, word, b.string(name))
    struct.pack_into('<11i', b.data, 0, version, len(scripts), len(pieces), len(code), statics, len(pairs),
                     starts_at, names_at, pieces_at, code_at, pairs_at)
    return bytes(b.data)


class Frame:
    """A GAF frame of uncompressed `rows` (lists of palette indices) or of `subframes`."""

    def __init__(self, width, height, x, y, transparent=0, rows=None, compressed=0, blend=0, subframes=None):
        self.width, self.height, self.x, self.y = width, height, x, y
        self.transparent, self.rows, self.compressed, self.blend = transparent, rows, compressed, blend
        self.subframes = subframes


def solid_frame(w, h, x, y, colour=1, transparent=0):
    return Frame(w, h, x, y, transparent, rows=[[colour] * w for _ in range(h)])


def gaf(entries):
    """A GAF file of (name, loop, [(Frame, duration)]) entries."""
    b = Blob()
    b.take(12 + 4 * len(entries))
    struct.pack_into('<III', b.data, 0, 0x00010100, len(entries), 0)

    def frame(f):
        at = b.take(24)
        if f.subframes:
            data = b.take(4 * len(f.subframes))
            for k, sub in enumerate(f.subframes):
                struct.pack_into('<I', b.data, data + 4 * k, frame(sub))
        else:
            data = b.put(bytes(p for row in f.rows for p in row))
        struct.pack_into('<HHhhBBBBIII', b.data, at, f.width, f.height, f.x, f.y, f.transparent, f.compressed,
                         len(f.subframes or ()), f.blend, 0, data, 0)
        return at

    for i, (name, loop, frames) in enumerate(entries):
        at = b.take(40 + 8 * len(frames))
        struct.pack_into('<HBBI32s', b.data, at, len(frames), loop, 0, 0, name.encode('latin-1'))
        struct.pack_into('<I', b.data, 12 + 4 * i, at)
        for j, (f, duration) in enumerate(frames):
            struct.pack_into('<II', b.data, at + 40 + 8 * j, frame(f), duration)
    return bytes(b.data)


class Piece:
    """A 3DO piece: `primitives` are (colour, vertex indices, texture name or None); the file's z is the game's z negated."""

    def __init__(self, name, offset=(0, 0, 0), vertices=(), primitives=(), selection=-1, children=()):
        self.name, self.offset, self.vertices, self.primitives = name, offset, list(vertices), list(primitives)
        self.selection, self.children = selection, list(children)


def model(pieces):
    """A 3DO model whose top level is `pieces` (the first at offset 0)."""
    b = Blob()

    def chain(rest):
        if not rest:
            return 0
        p = rest[0]
        at = b.take(52)
        name = 0 if p.name is None else b.string(p.name)
        verts = b.put(b''.join(struct.pack('<iii', *v) for v in p.vertices))
        prims = b.take(32 * len(p.primitives))
        for i, (colour, indices, texture) in enumerate(p.primitives):
            idx = b.put(struct.pack('<%dH' % len(indices), *indices))
            tex = 0 if texture is None else b.string(texture)
            struct.pack_into('<8i', b.data, prims + 32 * i, colour, len(indices), 0, idx, tex, 0, 0, 0)
        child = chain(p.children)
        sibling = chain(rest[1:])
        struct.pack_into('<13i', b.data, at, 1, len(p.vertices), len(p.primitives), p.selection, *p.offset, name, 0,
                         verts, prims, sibling, child)
        return at

    chain(list(pieces))
    return bytes(b.data)


def chain_model(names, box=1048576, height=0, rich=(), extent=None):
    """A 3DO whose walk order is `names`: each piece the only child of the one before.

    The first piece (the root) has four vertices at y 0 spanning +-box in x and z (the selection box of a unit);
    the second has one vertex `height` high (16.16), which is the model's height H of 4.C.2.
    """
    ps = [Piece(n) for n in names]
    if ps:
        ps[0].vertices = [(-box, 0, -box), (box, 0, -box), (box, 0, box), (-box, 0, box)]
        if extent:  # (lo x, hi x, lo z, hi z) in 16.16 as the game's model has them: the file's z is the negative of the model's
            lx, hx, lz, hz = extent
            lx, hx = -hx, -lx  # the game's model has the file's x negated too (A-Q1)
            ps[0].vertices = [(lx, 0, -lz), (hx, 0, -lz), (hx, 0, -hz), (lx, 0, -hz)]
        ps[0].primitives = [(1, [0, 1, 2, 3], None)]
    if len(ps) > 1:
        ps[1].vertices = [(0, height, 0)]
    for p in ps[2:]:
        if p.name in rich:  # a piece with no row in the view is `shown` when it has 3 vertices or more (4.C.3a)
            p.vertices = [(0, 0, 0), (0, 0, 0), (0, 0, 0)]
    for a, c in zip(ps, ps[1:]):
        a.children = [c]
    return model(ps[:1])


# ---------------------------------------------------------------------------------------------------------------
# Text

def tdf(items, level=0):
    """TDF text from [(key, value)] and [(name, [items])] items: a value is str/int, a list is a section."""
    out = []
    pad = '\t' * level
    for k, v in items:
        if isinstance(v, list):
            out.append(f'{pad}[{k}]\n{pad}\t{{\n{tdf(v, level + 2)}{pad}\t}}\n')
        else:
            out.append(f'{pad}{k}={v};\n')
    return ''.join(out)


# ---------------------------------------------------------------------------------------------------------------
# Palettes

def palette():
    """palettes/palette.pal: 256 entries of red, green, blue, 0; every colour is different."""
    out = bytearray()
    for i in range(256):
        out += bytes([(i * 37 + 11) % 256, (i * 91 + 13) % 256, (i * 53 + 101) % 256, 0])
    assert len({bytes(out[4 * i:4 * i + 3]) for i in range(256)}) == 256
    return bytes(out)


# the colours of the stock beams (4.D.5): guipal entry -> palette index
UI_EXTRA = {208: 179, 232: 212, 234: 180, 96: 250, 98: 250, 209: 179, 211: 21}


def guipal(pal):
    """palettes/guipal.pal: entry n is the colour of palette entry UiColour[n] (n below 16) or n, so the nearest match is exact."""
    out = bytearray()
    for n in range(256):
        i = UI_COLOUR[n] if n < 16 else UI_EXTRA.get(n, n)
        out += pal[4 * i:4 * i + 4]
    return bytes(out)


def alp():
    """palettes/palette.alp, 65536 bytes: the blend of two indices, made up as `a` (the first of the pair)."""
    return bytes((i >> 8) & 255 for i in range(65536))


# ---------------------------------------------------------------------------------------------------------------
# The map file

def tnt(width, height, heights, feature_names, feature_cells, minimap, sea=0, ntiles=1):
    """A TNT of version 0x2000: heights[z][x] bytes, feature_cells {(x, z): index}, minimap (W, H, bytes)."""
    b = Blob()
    b.take(64)
    tiles_w, tiles_h = width // 2, height // 2
    data_at = b.put(b'\0\0' * (tiles_w * tiles_h))
    attr = bytearray()
    for z in range(height):
        for x in range(width):
            f = feature_cells.get((x, z), 0xffff)
            attr += bytes([heights[z][x] & 255, f & 255, f >> 8, 0])
    attr_at = b.put(bytes(attr))
    tiles_at = b.put(bytes(1024 * ntiles))
    names_at = b.take(132 * len(feature_names))
    for i, n in enumerate(feature_names):
        raw = n.encode('latin-1')[:127]
        b.data[names_at + 132 * i + 4:names_at + 132 * i + 4 + len(raw)] = raw
    mw, mh, mpix = minimap
    mini_at = b.put(struct.pack('<II', mw, mh) + mpix)
    struct.pack_into('<16I', b.data, 0, 0x2000, width, height, data_at, attr_at, tiles_at, ntiles, len(feature_names),
                     names_at, sea & 0xffffffff, mini_at, 1, 0, 0, 0, 0)
    return bytes(b.data)


# ---------------------------------------------------------------------------------------------------------------
# The context a plug-in builds into

class UnitSpec:
    def __init__(self, index, name, **kw):
        self.index = index
        self.name = name                      # UnitName
        self.objectname = kw.get('objectname', name.lower())
        self.fbi = dict(kw.get('fbi', {}))    # more keys of [UNITINFO]
        self.pieces = kw.get('pieces')        # the 3DO's pieces in pose-list order (None: no 3DO is written for it)
        self.cobn = kw.get('cobn', 0)         # the first cobn of `pieces` are the COB's piece table (0: no COB file)
        self.box = kw.get('box', 1048576)     # root piece half-extent in x and z, 16.16
        self.height = kw.get('height', 24 * 65536)  # model height H, 16.16
        self.footprint = kw.get('footprint', (2, 2))
        self.extent = kw.get('extent')        # (lo x, hi x, lo z, hi z) of the root piece's box, 16.16 (None: +-box)


class MapSpec:
    def __init__(self, name, width, height):
        self.name, self.width, self.height = name, width, height
        self.heights = [[0] * width for _ in range(height)]
        self.feature_names = []
        self.feature_cells = {}
        self.sea = 0
        self.minimap = None        # (W, H, bytes)
        self.ota = ''              # the .ota text


class GafSpec:
    def __init__(self, loop=1):
        self.loop = loop
        self.frames = []           # [(Frame, duration)]


class Ctx:
    def __init__(self, root, learned=None, picsizes=None):
        self.root = Path(root)
        self.learned = learned or {}
        self.picsizes = picsizes or {}
        self.reference = {
            'displaylists': '/data/reference/displaylists', 'presentation': '/data/reference/presentation',
            'sounds': '/data/reference/sounds', 'ui': '/data/reference/ui', 'views': '/data/reference/views',
            'docs': '/data/docs', 'spec': '/work/specs/presentation-battle.md',
        }
        self.written = {}
        self.plugin = '?'
        self.units = {}            # unitDefIndex -> UnitSpec (base fills the rest in its `finish`)
        self.models = {}           # extra 3DO models: name -> (piece names, box, height)
        self.weapons = {}          # ID -> {key: value}, written to weapons/fake.tdf
        self.gafs = {}             # 'anims/x.gaf' -> {entry: GafSpec}
        self.maps = {}             # name -> MapSpec
        self.tdf = tdf
        self.esc = esc
        self.cob, self.gaf, self.model, self.Piece, self.Frame = cob, gaf, model, Piece, Frame
        self.chain_model, self.solid_frame, self.palette, self.guipal, self.alp, self.tnt = chain_model, solid_frame, palette, guipal, alp, tnt

    # files
    def write(self, path, data, overwrite=False):
        """Write a file of the game directory (a str is Latin-1 text). A second write of a path needs overwrite=True."""
        key = path.replace('\\', '/').lower()
        if key in self.written and not overwrite:
            raise RuntimeError(f'{self.plugin}: {path} was written by {self.written[key]}; pass overwrite=True to replace it')
        if isinstance(data, str):
            data = data.encode('latin-1')
        full = self.root / path.replace('\\', '/')
        full.parent.mkdir(parents=True, exist_ok=True)
        full.write_bytes(data)
        self.written[key] = self.plugin

    # registries (flushed by build_all after every plug-in's build and finish)
    def unit(self, index, name, **kw):
        """Define unit type number `index` (the ViewUnit.unitDefIndex): see UnitSpec. The names must sort by index."""
        self.units[index] = UnitSpec(index, name, **kw)
        return self.units[index]

    def model3do(self, name, pieces, box=1048576, height=0):
        self.models[name] = (list(pieces), box, height)

    def weapon(self, wid, name=None, **keys):
        """A weapon record `ID=wid` with the keys; repeated calls for an ID merge."""
        w = self.weapons.setdefault(wid, {})
        if name:
            w['_name'] = name
        w.update(keys)

    def gaf_entry(self, file, entry, frames=1, loop=1, duration=3, sizes=None):
        """An entry of anims/<file>.gaf: `frames` frames of `duration` ticks; sizes[i] = (w, h, x, y), else fake/picsizes.json, else 16x16."""
        g = self.gafs.setdefault(file, {})
        spec = GafSpec(loop)
        for i in range(frames):
            s = sizes[i] if sizes and i < len(sizes) else None
            if s is None:
                s = self.picsizes.get(f'{file}:{esc(entry)}:{i}')
                s = (s[0], s[1], s[2], s[3]) if s else (16, 16, 8, 8)
            spec.frames.append((solid_frame(s[0], s[1], s[2], s[3], colour=1 + (i % 250)), duration))
        g[entry] = spec
        return spec

    def map(self, name, width, height):
        m = MapSpec(name, width, height)
        self.maps[name] = m
        return m
