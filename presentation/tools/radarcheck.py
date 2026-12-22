#!/usr/bin/env python3
"""Host-side model of the minimap (spec 4.E.9 to 4.E.14), checked against the stored display lists.

    python3 -I radarcheck.py [scenario ...]        (default: the 14 scenarios of /data/reference/displaylists)

The model decodes a recording's frames (events and radar snapshots), builds the mapped surface, the unit/projectile items, the
panel's blit/outline and the load frame's three pictures, and compares them with the lines of the stored list. Not available:
the .tnt, palette.pal and the radlogo pixels. So the RADAR PICTURE is taken from the stored `picture` line (4.E.10 is the
`make_picture` below, unchecked), the gray table is only known at 0xa8 and 0xa9 (a frame that needs another entry is skipped),
and the final surface of the load is checked by its bounding rectangle (the logo taken as opaque).
Hover (radlogohigh) and selection (the rings) come from the pointer and selection: the sprites of the hover are dropped from the
stored lines; the stored circles must be a sub-multiset of the model's rings (every unit taken as selected).
"""
import lzma
import re
import struct
import sys
from pathlib import Path

sys.path.insert(0, '/data/tools')
import presentationrec as pr  # noqa: E402

UI = [0, 4, 2, 6, 213, 5, 203, 85, 90, 9, 233, 32, 211, 253, 194, 255]
M64 = (1 << 64) - 1


def hb(data):
    h = 0xcbf29ce484222325
    i = 0
    while i + 8 <= len(data):
        h = ((h ^ int.from_bytes(data[i:i + 8], 'little')) * 0x100000001b3) & M64
        i += 8
    while i < len(data):
        h = ((h ^ data[i]) * 0x100000001b3) & M64
        i += 1
    return h


def geometry(mw, mh):
    map_w, map_h = 16 * mw - 32, 16 * mh - 128
    if map_w >= map_h:
        rw = 126
        rh = map_h * 126 // map_w
        return 0, (126 - rh) // 2, rw, rh, map_w, map_h
    rh = 126
    rw = map_w * 126 // map_h
    return (126 - rw) // 2, 0, rw, rh, map_w, map_h


def make_picture(m, W, rw, rh, alp):
    """4.E.10."""
    out = bytearray(rw * rh)
    for r in range(rh):
        for c in range(rw):
            p1 = alp[m[2 * r * W + 2 * c] << 8 | m[2 * r * W + 2 * c + 1]]
            p2 = alp[m[(2 * r + 1) * W + 2 * c] << 8 | m[(2 * r + 1) * W + 2 * c + 1]]
            out[r * rw + c] = alp[p1 << 8 | p2]
    return out


def gray_table(pal):
    """4.E.11; pal is 1024 bytes."""
    ent = [tuple(pal[4 * i:4 * i + 3]) for i in range(256)]
    sums = [sum(e) for e in ent]
    ss, ix = sums[:], list(range(256))
    for k in range(256):
        for j in range(k + 1, 256):
            if ss[k] > ss[j]:
                ss[k], ss[j] = ss[j], ss[k]
                ix[k], ix[j] = ix[j], ix[k]
    pos = {ix[k]: k for k in range(256)}
    gray = []
    for i in range(256):
        m = sums[i] // 3
        best = None
        for k in range(256):
            if abs(sums[k] - 3 * m) <= 40 and 3 * m - 40 <= sums[k] <= 3 * m + 40:
                d = sum((c - m) ** 2 for c in ent[k])
                key = (d, sums[k], pos[k])
                if best is None or key < best[0]:
                    best = (key, k)
        gray.append(best[1])
    return gray


class Skip(Exception):
    pass


def mapped_surface(snap, pic, rw, rh, gray):
    w, h, cells = struct.unpack_from('<III', snap, 0)
    cw, ch = w // 2, h // 2
    cell = snap[12:12 + cells]
    out = bytearray(rw * rh)
    for i in range(rh):
        for j in range(rw):
            k = ((i * ch) // rh) * cw + (j * cw) // rw
            v = cell[k] if k < len(cell) else 0
            p = pic[i * rw + j]
            if v == 1:
                out[i * rw + j] = p
            elif v == 2:
                if p not in gray:
                    raise Skip
                out[i * rw + j] = gray[p]
    return out


def bbox(a, b, rw, rh):
    xs, ys = [], []
    for i in range(rh):
        for j in range(rw):
            if a[i * rw + j] != b[i * rw + j]:
                xs.append(j)
                ys.append(i)
    if not xs:
        return None
    return min(xs), min(ys), max(xs) + 1, max(ys) + 1


def pixels_line(name, surf, rect, rw):
    x0, y0, x1, y1 = rect
    data = b''.join(bytes(surf[(y0 + y) * rw + x0:(y0 + y) * rw + x1]) for y in range(y1 - y0))
    nm = name.replace(' ', '%20')
    return f'pixels {nm} {x0} {y0} {x1} {y1} @{nm}:{x1 - x0}x{y1 - y0}:{hb(data):016x}'


def cut(r, rw, rh):
    x0, y0, x1, y1 = max(r[0], 0), max(r[1], 0), min(r[2], rw), min(r[3], rh)
    return (x0, y0, x1, y1) if x1 > x0 and y1 > y0 else None


def units_items(snap, tick, t0, geo, rings):
    """The lines of one units event (not the load's): (lines, ring lines, hot spots)."""
    px_, py_, rw, rh, mw, mh = geo
    n, pn = struct.unpack_from('<II', snap, 0)
    lines, ring_lines, hot = [], [], []
    bl = ((tick - t0 - 1) // 8) & 1 if tick > t0 else 0
    lines.append(f'blit RADAR%20FINAL 0 0 {rw} {rh} RADAR%20MAPPED 0 0')
    for i in range(n):
        u = snap[8 + 48 * i:8 + 48 * i + 48]
        slot, uid, x = struct.unpack_from('<HHh', u, 0)
        y, = struct.unpack_from('<i', u, 8)
        color, flags = u[12], u[13]
        radar, sonar, rj, sj = struct.unpack_from('<4h', u, 14)
        bx, by = int(x * rw / mw), int(y * rh / mh)
        hot.append((uid, px_ + bx, py_ + by))
        if not (flags & 1) or bl:
            a = cut((bx - 1, by - 1, bx + 3, by + 3), rw, rh)
            if a:
                lines.append(f'sprite RADAR%20FINAL {a[0]} {a[1]} {a[2]} {a[3]} anims/fx.gaf:radlogo:{color} {bx} {by}')
        if flags & 2:
            for d, col in ((radar, UI[10]), (sonar, UI[10]), (rj, UI[12]), (sj, UI[12])):
                if d:
                    r = int(rw * d / mw)
                    rings.append(circle_line(bx, by, r, col, rw, rh))
        if flags & 4:
            for w in range(3):
                cov, icpt, stk = struct.unpack_from('<iBB', u, 24 + 8 * w)
                if icpt == 1:
                    r = int(rw * (cov - 512) / mw)
                    if stk == 1:
                        rings.append(circle_line(bx, by, r, UI[15], rw, rh, f' 32 {bl}'))
                    else:
                        rings.append(circle_line(bx, by, r, UI[15], rw, rh))
    for i in range(pn):
        p = snap[8 + 48 * n + 12 * i:8 + 48 * n + 12 * i + 12]
        x, y = struct.unpack_from('<ii', p, 0)
        kind, color = p[8], p[9]
        px, py = int(x * rw / mw), int(y * rh / mh)
        if kind == 1:
            if 0 <= px < rw and 0 <= py < rh:
                lines.append(f'pixel RADAR%20FINAL {px} {py} {px + 1} {py + 1} {px} {py} {UI[14]}')
        elif kind == 2:
            a = cut((px - 3, py - 3, px + 4, py + 4), rw, rh)
            if a:
                lines.append(f'sprite RADAR%20FINAL {a[0]} {a[1]} {a[2]} {a[3]} anims/fx.gaf:nuclogo:{color} {px} {py}')
    return lines, hot


def circle_line(bx, by, r, col, rw, rh, extra=''):
    a = cut((bx - r, by - r, bx + r + 1, by + r + 1), rw, rh)
    if not a:
        return None
    kind = 'circle_dashed' if extra else 'circle'
    return f'{kind} RADAR%20FINAL {a[0]} {a[1]} {a[2]} {a[3]} {bx} {by} {r} {col}{extra}'


def list_frames(path):
    frames, cur = {}, None
    for l in lzma.open(path, 'rt'):
        l = l.rstrip('\n')
        if l.startswith('frame '):
            cur = int(l.split()[1])
            frames[cur] = []
        elif cur is not None:
            frames[cur].append(l)
    return frames


def is_radar_line(l):
    return (l.startswith('blit RADAR') or l.startswith('sprite RADAR') or l.startswith('pixel RADAR')
            or l.startswith('pixels RADAR%20MAPPED') or l.startswith('circle'))


def check(name):
    rec = pr.load(Path(f'/data/reference/presentation/{name}/presentation.bin.xz'))
    stored = list_frames(f'/data/reference/displaylists/{name}.txt.xz')
    ok = bad = skipped = 0
    msgs = []
    geo = pic = mapped = None
    gray = {0xa8: 0x5c, 0xa9: 0x5d}
    t0 = None
    for f in pr.frames(rec):
        view = f.view is not None
        if view and t0 is None:
            t0 = f.tick - f.steps
        lines_out, rings = [], []
        load_frame = False
        try:
            for tick, ev in f.events:
                kind = struct.unpack_from('<H', ev, 0)[0]
                if kind not in (34, 35):
                    continue
                idx = struct.unpack_from('<i', ev, 4)[0]
                _, _, snap = f.radar[idx]
                if geo is None:
                    if kind != 35:
                        raise Skip
                    geo = geometry(struct.unpack_from('<I', snap, 0)[0], struct.unpack_from('<I', snap, 4)[0])
                    px_, py_, rw, rh, mw, mh = geo
                    pl = stored[2]
                    pic = None
                    for l in pl:
                        m = re.match(r'picture @RADAR%20PICTURE:\d+x\d+:\w+ 0 0 0 (\w+)', l)
                        if m:
                            pic = bytearray.fromhex(m.group(1))
                    if pic is None:
                        raise Skip
                    mapped = bytearray(rw * rh)
                px_, py_, rw, rh, mw, mh = geo
                load = (not view) or (t0 is not None and tick <= t0)
                if not view:
                    load_frame = True
                if kind == 35:
                    new = mapped_surface(snap, pic, rw, rh, gray)
                    r = bbox(mapped, new, rw, rh)
                    if r and not load:
                        lines_out.append(pixels_line('RADAR MAPPED', new, r, rw))
                    mapped = new
                else:
                    final = bytearray(mapped)
                    n, = struct.unpack_from('<I', snap, 0)
                    if load:
                        for i in range(n):
                            u = snap[8 + 48 * i:8 + 48 * i + 48]
                            x, = struct.unpack_from('<h', u, 4)
                            y, = struct.unpack_from('<i', u, 8)
                            if not (u[13] & 1):
                                bx, by = int(x * rw / mw), int(y * rh / mh)
                                for yy in range(by - 1, by + 3):
                                    for xx in range(bx - 1, bx + 3):
                                        if 0 <= xx < rw and 0 <= yy < rh:
                                            final[yy * rw + xx] = 1
                        fin = final
                    else:
                        ls, _ = units_items(snap, tick, t0, geo, rings)
                        lines_out += ls
        except Skip:
            skipped += 1
            continue
        if f.number not in stored:
            continue
        want = stored[f.number]
        if load_frame:
            got = []
            for nm, surf in (('RADAR MAPPED', mapped), ('RADAR PICTURE', pic), ('RADAR FINAL', fin)):
                zz = bytearray(rw * rh)
                r = bbox(zz, surf, rw, rh)
                if r:
                    got.append((nm, r, pixels_line(nm, surf, r, rw)))
            have = [l for l in want if l.startswith('pixels RADAR')]
            for (nm, r, l), s in zip(got, have):
                if nm == 'RADAR FINAL':
                    same = s.split()[2:6] == [str(v) for v in r]
                else:
                    same = s == l
                if same:
                    ok += 1
                else:
                    bad += 1
                    msgs.append(f'{name} frame {f.number}: {l}\n   stored {s}')
            if len(got) != len(have):
                bad += 1
                msgs.append(f'{name} frame {f.number}: {len(got)} load pictures, {len(have)} stored')
            continue
        if not lines_out and not (view and any(struct.unpack_from('<H', e, 0)[0] in (34, 35) for _, e in f.events)):
            continue
        have = [l for l in want if is_radar_line(l)]
        have_main = [l for l in have if not l.startswith('circle') and 'radlogohigh' not in l]
        have_rings = sorted(l for l in have if l.startswith('circle'))
        if have_main == lines_out:
            ok += 1
        else:
            bad += 1
            msgs.append(f'{name} frame {f.number}:\n  model  {lines_out[:6]}\n  stored {have_main[:6]}')
        mr = sorted(r for r in rings if r)
        for l in have_rings:
            if l not in mr:
                bad += 1
                msgs.append(f'{name} frame {f.number}: ring {l} not in model {mr[:4]}')
            else:
                mr.remove(l)
    return ok, bad, skipped, msgs


def main():
    names = sys.argv[1:] or sorted(p.name[:-7] for p in Path('/data/reference/displaylists').glob('*.txt.xz'))
    for n in names:
        ok, bad, skipped, msgs = check(n)
        print(f'{n}: ok {ok} bad {bad} skipped(gray unknown) {skipped}')
        for m in msgs[:3]:
            print('   ', m)


if __name__ == '__main__':
    main()
