// scrollrun.js MODULE BIN [UI]: hosts the module on an exported recording (scrollexport.py) and prints the `Scroll` calls it
// makes as `<tick> scroll <x> <z>`; with UI (the stored reference/ui log) it compares them and prints the first difference.
// The sound part's own draws only are made (no particles), so a shake that depends on other draws is not reproduced: the
// comparison stops at the first tick where the stored log's `view` count tells that a shake runs (--noshake).
const fs = require('fs');
const [, , wasmPath, binPath, uiPath] = process.argv;
const bin = fs.readFileSync(binPath);
const files = JSON.parse(fs.readFileSync(binPath + '.json'));
const fmap = new Map();
const order = [];
for (const [k, v] of Object.entries(files)) { fmap.set(k.toLowerCase(), Buffer.from(v, 'latin1')); order.push(k); }
const mod = new WebAssembly.Module(fs.readFileSync(wasmPath));
const memory = new WebAssembly.Memory({ initial: 6426, maximum: 6426 });
const table = new WebAssembly.Table({ initial: 560, element: 'anyfunc' });
const mem8 = () => new Uint8Array(memory.buffer);
const dv = () => new DataView(memory.buffer);
function cstr(p) { const m = mem8(); let e = p; while (m[e]) e++; return Buffer.from(m.subarray(p, e)).toString('latin1'); }
const scrolls = [];
const handles = new Map(); let nextH = 1; const finds = new Map(); let nextF = 1;
function wild(p) { return new RegExp('^' + p.toLowerCase().replace(/[.+^${}()|[\]\\]/g, '\\$&').replace(/\*/g, '.*').replace(/\?/g, '.') + '$'); }
function setfd(fd, name) { const m = mem8(); for (let i = 0; i < 280; i++) m[fd + i] = 0; for (let i = 0; i < name.length; i++) m[fd + 20 + i] = name.charCodeAt(i); }
const impl = {
  interface: { Scroll: (t, x, z) => scrolls.push([t, x, z]) },
  files: {
    OpenRead: (p) => { const k = cstr(p).toLowerCase(); if (!fmap.has(k)) return 0; const h = nextH++; handles.set(h, { b: fmap.get(k), pos: 0 }); return h; },
    Close: (h) => { handles.delete(h); return 0; },
    Read: (h, buf, n) => { const f = handles.get(h); if (!f) return -1; const c = Math.min(n, f.b.length - f.pos); mem8().set(f.b.subarray(f.pos, f.pos + c), buf); f.pos += c; return c; },
    Length: (h) => handles.get(h).b.length,
    LengthByName: (p) => { const k = cstr(p).toLowerCase(); return fmap.has(k) ? fmap.get(k).length : 0; },
    FindFirst: (p, fd, st, rec) => {
      if (rec === 0) return -1; // the disk alone: nothing is loose
      const path = cstr(p).toLowerCase(); const i = path.lastIndexOf('\\'); const dir = path.slice(0, i + 1); const re = wild(path.slice(i + 1));
      const list = order.filter(k => { const kl = k.toLowerCase(); return kl.startsWith(dir) && !kl.slice(dir.length).includes('\\') && re.test(kl.slice(dir.length)); }).map(k => k.slice(dir.length));
      if (!list.length) return -1; const h = nextF++; finds.set(h, { list, i: 0 }); setfd(fd, list[0]); return h;
    },
    FindNext: (h, fd) => { const f = finds.get(h); f.i++; if (f.i >= f.list.length) return -1; setfd(fd, f.list[f.i]); return 0; },
    FindClose: (h) => { finds.delete(h); return 0; },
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
const SCR = 0xF0000, VIEW = 0x14100000;
let off = 0;
const [seed, itype, fromSave, camx, camz, diff, side, mlen] = [0, 1, 2, 3, 4, 5, 6, 7].map(i => (i < 2 || i === 7 ? bin.readUInt32LE(4 * i) : bin.readInt32LE(4 * i)));
off = 32;
const mapName = bin.subarray(off, off + mlen); off += mlen;
const d = dv();
d.setUint32(SCR, seed, true); d.setInt32(SCR + 4, 640, true); d.setInt32(SCR + 8, 480, true);
d.setUint32(SCR + 16, fromSave, true); d.setInt32(SCR + 20, camx, true); d.setInt32(SCR + 24, camz, true);
mem8().set(Buffer.concat([mapName, Buffer.from([0])]), SCR + 28);
d.setUint32(SCR + 284, itype, true); d.setUint32(SCR + 296, diff, true); d.setUint32(SCR + 300, side, true);
if (ex.__fuel_set) ex.__fuel_set(2147483647n);
if (ex.Load(SCR) !== 0) throw new Error('load');
while (off < bin.length) {
  const [frame, tick, steps, me, nin, nev, vlen] = [0, 1, 2, 3, 4, 5, 6].map(i => bin.readUInt32LE(off + 4 * i)); off += 28;
  const inp = bin.subarray(off, off + 12 * nin); off += 12 * nin;
  const evs = bin.subarray(off, off + 32 * nev); off += 32 * nev;
  let hasView = vlen !== 0;
  if (vlen !== 0 && vlen !== 0xffffffff) { mem8().set(bin.subarray(off, off + vlen), VIEW); off += vlen; }
  const IN = SCR + 64, EV = IN + 12 * nin + 16;
  const m = mem8();
  m.set(inp, IN); m.set(evs, EV);
  const dd = dv();
  [frame, tick, steps, nin, IN, nev, EV, hasView ? VIEW : 0, me, 0, 0, 0, 0].forEach((v, i) => dd.setInt32(SCR + 4 * i, v, true));
  if (ex.__fuel_set) ex.__fuel_set(2147483647n);
  ex.Frame(SCR);
}
const got = scrolls.map(s => `${s[0]} scroll ${s[1]} ${s[2]}`);
if (!uiPath) { console.log(got.join('\n')); process.exit(0); }
const ui = fs.readFileSync(uiPath, 'latin1').split('\n').filter(l => / scroll /.test(l));
const lastTick = scrolls.length ? Math.max(...scrolls.map(s => s[0])) : 0;
let bad = -1;
const n = Math.max(got.length, ui.length);
for (let i = 0; i < n; i++) { if (got[i] !== ui[i]) { bad = i; break; } }
console.log(`${binPath}: ${got.length} records, stored ${ui.length}${bad < 0 ? ' equal' : `; first difference at ${bad}: got [${got[bad]}] stored [${ui[bad]}]`}`);
