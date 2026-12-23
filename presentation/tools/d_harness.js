// Hosts a module build on the frames d_export.py wrote and compares chapter 4.D's output with the stored recording:
// the `View` records against the ui log's `view` lines, and the module's item calls against the display list's items.
//   node d_harness.js MODULE.wasm BIN [FILES.json]
// The module must read its scroll from the addresses 0x1000 and 0x1004 (a test build: e::scroll_x/scroll_y) and draw the lists
// itself from a::draw_frame (tools/bins/dtest).
const fs = require('fs');
const [, , wasmPath, binPath, filesPath] = process.argv;
const exp = JSON.parse(fs.readFileSync(binPath + '.json'));
const bin = fs.readFileSync(binPath);
const fmap = new Map();
const order = [];
if (filesPath) {
  const files = JSON.parse(fs.readFileSync(filesPath));
  for (const [k, v] of Object.entries(files)) {
    fmap.set(k.toLowerCase(), Buffer.from(v, typeof v === 'string' && v.startsWith('b64:') ? 'base64' : 'latin1'));
    order.push(k);
  }
}
const mod = new WebAssembly.Module(fs.readFileSync(wasmPath));
const memory = new WebAssembly.Memory({ initial: 6426, maximum: 6426 });
const table = new WebAssembly.Table({ initial: 560, element: 'anyfunc' });
const mem8 = () => new Uint8Array(memory.buffer);
const dv = () => new DataView(memory.buffer);
function cstr(p) {
  const m = mem8();
  let e = p;
  while (m[e]) e++;
  return Buffer.from(m.subarray(p, e)).toString('latin1');
}
const nm = (s) => s.replace(/ /g, '%20');
let curTick = 0, curFrame = 0;
let calls = [];
const viewCalls = new Map();
const vlist = [];
const eticks = [];
let eti = 0, evp = 0, ev = 0, epe = 0, epm = 0;
const handles = new Map();
let nextH = 1;
const finds = new Map();
let nextF = 1;
function wild(p) {
  return new RegExp('^' + p.toLowerCase().replace(/[.+^${}()|[\]\\]/g, '\\$&').replace(/\*/g, '.*').replace(/\?/g, '.') + '$');
}
function setfd(fd, name) {
  const m = mem8();
  for (let i = 0; i < 280; i++) m[fd + i] = 0;
  for (let i = 0; i < name.length; i++) m[fd + 20 + i] = name.charCodeAt(i);
}
const pictures = new Map();
const rec = (kind, ...a) => calls.push([kind, ...a]);
const impl = {
  display: {
    Fill: (a, b, c, d, e) => rec('fill', a, b, c, d, e),
    Line: (a, b, c, d, e) => rec('line', a, b, c, d, e),
    SpriteBlend: (p, x, y) => rec('sprite_blend', nm(cstr(p)), x, y),
    SpriteShadow: (p, x, y) => rec('sprite_shadow', nm(cstr(p)), x, y),
    Sprite: (p, x, y) => rec('sprite', nm(cstr(p)), x, y),
    Projectile: (p, ox, oy, oz, h, ax, ay, az) => rec('projectile', nm(cstr(p)), ox, oy, oz, ax, ay, az),
    Debris: (p, c, ox, oy, oz, ax, ay, az) => rec('debris', nm(cstr(p)), c, ox, oy, oz, ax, ay, az),
    Shard: (p, c, ox, oy, oz, ax, ay, az, cp) => {
      const d = dv();
      const cs = [];
      for (let i = 0; i < 8; i++) cs.push(`${d.getInt32(cp + 12 * i, true)},${d.getInt32(cp + 12 * i + 4, true)},${d.getInt32(cp + 12 * i + 8, true)}`);
      rec('shard', p ? nm(cstr(p)) : '#' + c, ox, oy, oz, ax, ay, az, ...cs);
    },
    Picture: (n, w, h, xo, yo, tr, px) => pictures.set(cstr(n), { w, h }),
  },
  interface: { View: (t, n) => (viewCalls.set(t, n), vlist.push([t, n])) },
  files: {
    OpenRead: (p) => {
      if (process.env.TRACEF) console.log('OPEN', cstr(p));
      const k = cstr(p).toLowerCase();
      if (!fmap.has(k)) return 0;
      const h = nextH++;
      handles.set(h, { b: fmap.get(k), pos: 0 });
      return h;
    },
    Close: (h) => (handles.delete(h), 0),
    Seek: (h, p) => ((handles.get(h).pos = p), 0), // 0, as for an archived file: a loose unit file is no definition
    Read: (h, buf, n) => {
      const f = handles.get(h);
      if (!f) return -1;
      const c = Math.min(n, f.b.length - f.pos);
      mem8().set(f.b.subarray(f.pos, f.pos + c), buf);
      f.pos += c;
      return c;
    },
    Length: (h) => handles.get(h).b.length,
    LengthByName: (p) => {
      const k = cstr(p).toLowerCase();
      return fmap.has(k) ? fmap.get(k).length : 0;
    },
    FindFirst: (p, fd, st, rec) => {
      if (!rec) return -1;
      const path = cstr(p).toLowerCase();
      const i = path.lastIndexOf('\\');
      const dir = path.slice(0, i + 1);
      const re = wild(path.slice(i + 1));
      const list = order
        .filter((k) => {
          const kl = k.toLowerCase();
          return kl.startsWith(dir) && !kl.slice(dir.length).includes('\\') && re.test(kl.slice(dir.length));
        })
        .map((k) => k.slice(dir.length));
      if (!list.length) return -1;
      const h = nextF++;
      finds.set(h, { list, i: 0 });
      setfd(fd, list[0]);
      return h;
    },
    FindNext: (h, fd) => {
      const f = finds.get(h);
      f.i++;
      if (f.i >= f.list.length) return -1;
      setfd(fd, f.list[f.i]);
      return 0;
    },
    FindClose: (h) => (finds.delete(h), 0),
  },
};
const imports = { env: { memory, __indirect_function_table: table } };
for (const im of WebAssembly.Module.imports(mod)) {
  if (im.module === 'env') continue;
  imports[im.module] = imports[im.module] || {};
  imports[im.module][im.name] = (impl[im.module] && impl[im.module][im.name]) || (() => 0);
}
const inst = new WebAssembly.Instance(mod, imports);
const ex = inst.exports;
if (ex.__fuel_set) ex.__fuel_set(2147483647n);
const SCR = 0xf0000, VIEW = 0x14100000;
const OFFS = [[6792700, 48], [6807100, 44], [6820300, 40], [6824300, 12], [6953096, 16], [7215240, 2], [7346312, 32]];
let off = 0;
const seed = bin.readUInt32LE(0), crt = bin.readUInt32LE(4), W = bin.readUInt32LE(8), H = bin.readUInt32LE(12);
off = 20;
dv().setUint32(SCR, seed, true);
dv().setInt32(SCR + 4, W, true);
dv().setInt32(SCR + 8, H, true);
dv().setUint32(SCR + 12, crt, true);
mem8().set(Buffer.from('map\0'), SCR + 28);
if (ex.Load(SCR) !== 0) throw new Error('load');
const scrolls = exp.scrolls;
const extraSet = new Set((process.env.EXTRA || '').split(',').filter(Boolean).map(Number));
const frameInfo = [];
let si = 0, cur = [304, 32];
let fuelMax = 0n;
const frameCalls = new Map();
const t0 = Date.now();
while (off < bin.length) {
  const [frame, tick, steps, me, nin, nev, vlen] = [0, 1, 2, 3, 4, 5, 6].map((i) => bin.readUInt32LE(off + 4 * i));
  off += 28;
  const inp = bin.subarray(off, off + 12 * nin);
  off += 12 * nin;
  const evs = bin.subarray(off, off + 32 * nev);
  off += 32 * nev;
  const view = bin.subarray(off, off + vlen);
  off += vlen;
  curTick = tick;
  curFrame = frame;
  const m = mem8();
  if (vlen) {
    m.set(view.subarray(0, 1144), VIEW);
    let p = 1144;
    for (const [base, sz] of OFFS) {
      const n = view.readUInt32LE(p);
      p += 4;
      m.set(view.subarray(p, p + n * sz), VIEW + base);
      p += n * sz;
    }
  }
  while (si < scrolls.length && scrolls[si][0] <= tick) {
    cur = [scrolls[si][1], scrolls[si][2]];
    si++;
  }
  frameInfo.push([frame, tick, steps]);
  dv().setInt32(0x1008, extraSet.has(frame) ? 1 : 0, true);
  dv().setInt32(0x1000, cur[0], true);
  dv().setInt32(0x1004, cur[1], true);
  const IN = SCR + 64, EV = IN + 12 * nin + 16;
  m.set(inp, IN);
  m.set(evs, EV);
  const d = dv();
  [frame, tick, steps, nin, IN, nev, EV, vlen ? VIEW : 0, me].forEach((v, i) => d.setInt32(SCR + 4 * i, v, true));
  calls = [];
  if (ex.__fuel_set) ex.__fuel_set(2147483647n);
  ex.Frame(SCR);
  if (ex.__fuel_get) {
    const used = 2147483647n - ex.__fuel_get();
    if (used > fuelMax) fuelMax = used;
  }
  if (process.env.DUMP && +process.env.DUMP === frame) for (const c of calls) console.log('CALL', frame, c.join(' ').slice(0, 160));
  frameCalls.set(frame, calls);
  if (process.env.EARLY) {
    if (!eticks.length) eticks.push(...Object.keys(exp.views).map(Number).sort((a, b) => a - b));
    while (eti < eticks.length && eticks[eti] <= tick) {
      const t = eticks[eti];
      while (evp < vlist.length && vlist[evp][0] <= t) ev = vlist[evp++][1];
      const e2 = exp.views[t];
      if (e2 - epe > ev - epm) {
        const f = frameInfo.find((x) => x[1] - x[2] < t && t <= x[1]);
        if (f) {
          console.log('NEXT ' + f[0]);
          process.exit(0);
        }
      }
      epe = e2;
      epm = ev;
      eti++;
    }
  }
}
// the View records: the increments between consecutive stored lines (the speech part needs the game's sound files, absent here)
let vbad = 0, vn = 0;
const ticks = Object.keys(exp.views).map(Number).sort((a, b) => a - b);
let calls_sorted = [...viewCalls.entries()].sort((a, b) => a[0] - b[0]);
function mineAt(t) {
  let v = 0;
  for (const [tt, n] of calls_sorted) {
    if (tt <= t) v = n;
    else break;
  }
  return v;
}
let pe = 0, pm = 0;
for (const t of ticks) {
  const e = exp.views[t], mv = mineAt(t);
  vn++;
  if (e - pe !== mv - pm) {
    if (e - pe > mv - pm) {
      const f = frameInfo.find((x) => x[1] - x[2] < t && t <= x[1]);
      if (f) console.log('NEXT ' + f[0]);
    }
    if (vbad < 6) console.log(`view tick ${t}: mine +${mv - pm} (${mv}) expected +${e - pe} (${e})`);
    vbad++;
  }
  pe = e;
  pm = mv;
}
// the items
function key(kind, a) {
  return [kind, ...a].join(' ');
}
function expKey(line) {
  const p = line.split(' ');
  const kind = p[0];
  if (kind === 'fill') return ['fill', p[2], p[3], p[4], p[5], p[6]].join(' ');
  if (kind === 'line') return ['line', ...p.slice(6)].join(' ');
  if (kind === 'sprite' || kind === 'sprite_blend' || kind === 'sprite_shadow') return [kind, p[6], p[7], p[8]].join(' ');
  return [kind, ...p.slice(6)].join(' ');
}
function myKey(c) {
  const [kind, ...a] = c;
  if (kind === 'fill') {
    // clip to the view rectangle as the host does
    const x0 = Math.max(a[0], 128), y0 = Math.max(a[1], 32), x1 = Math.min(a[2], 640), y1 = Math.min(a[3], 448);
    if (x0 >= x1 || y0 >= y1) return null;
    return ['fill', x0, y0, x1, y1, a[4]].join(' ');
  }
  return [kind, ...a].join(' ');
}
let shown = 0;
let fbad = 0, fn = 0, inItems = 0, missing = 0, extra = 0;
for (const [fr, items] of Object.entries(exp.items)) {
  const mine = (frameCalls.get(+fr) || []).map(myKey).filter((x) => x !== null);
  if (!frameCalls.has(+fr)) continue;
  fn++;
  const want = items.map(expKey).filter((l) => !l.startsWith('line') || true);
  // the display list's items must appear in order among mine; mine that are not there must be off screen
  let j = 0;
  const miss = [];
  const used = new Array(mine.length).fill(false);
  for (const w of want) {
    let k = j;
    while (k < mine.length && mine[k] !== w) k++;
    if (k < mine.length) {
      used[k] = true;
      j = k + 1;
    } else miss.push(w);
  }
  if (process.env.SHOWMINE && +fr === +process.env.SHOWFR) for (const x of mine) if (x.startsWith(process.env.SHOWMINE)) console.log('MINE', fr, x.slice(0, 120));
  inItems += want.length;
  const ext = mine.filter((_, i) => !used[i]);
  if (process.env.SHOW) for (const x of miss) if (x.startsWith(process.env.SHOW) && shown++ < 6) console.log('MISS', fr, x.slice(0, 300));
  missing += miss.length;
  extra += ext.length;
  if (miss.length || ext.length) {
    fbad++;
    if (fbad <= 4) {
      console.log(`frame ${fr}: missing ${miss.length}, extra ${ext.length}`);
      for (const x of miss.slice(0, 3)) console.log('   missing', x);
      for (const x of ext.slice(0, 3)) console.log('   extra  ', x);
    }
  }
}
console.log(`${binPath}: view lines ${vn} diffs ${vbad}; frames with items ${fn} diffs ${fbad}; list items ${inItems}, missing ${missing}, extra calls ${extra}; fuelMax ${fuelMax}; pictures ${pictures.size}; ${Date.now() - t0} ms`);
