// harness2.js MODULE.wasm BIN GAMEDIR [--out PREFIX] [--frames A-B] [--dump-input] [--no-pictures] [--quiet]
//   [--picsizes FILE] [--fonts FILE]
// The local host of the presentation module (see README.md): the frame input as the gate lays it out, the complete
// PlayerView at 0x14100000, the five import groups, a recorder of the display list, the sound log and the UI log,
// and a file service over a directory (every file counts as being in an archive).
'use strict';
const fs = require('fs');
const path = require('path');

const args = process.argv.slice(2);
const pos = args.filter((a, i) => !a.startsWith('--') && !(i > 0 && ['--out', '--frames', '--picsizes', '--fonts', '--replay-list', '--dump-view', '--dump-tables', '--gametype', '--close-at', '--graphics-too-old'].includes(args[i - 1])));
const [wasmPath, binPath, gameDir] = pos;
function opt(name) { const i = args.indexOf(name); return i >= 0 ? args[i + 1] : null; }
const flag = (n) => args.includes(n);
if (!args.includes('--replay-list') && (!wasmPath || !binPath || !gameDir)) {
  console.error('usage: harness2.js MODULE.wasm BIN GAMEDIR [--out PREFIX] [--frames A-B] [--dump-input] [--no-pictures] [--quiet] [--close-at FRAME] [--graphics-too-old 0|1]');
  process.exit(2);
}
const outPrefix = opt('--out');
let fromFrame = 0, toFrame = 1e9;
if (opt('--frames')) { const m = opt('--frames').split('-'); fromFrame = +m[0]; toFrame = m.length > 1 && m[1] !== '' ? +m[1] : 1e9; }

const PAGES = 6426, TABLE = +(process.env.TABLE || 560);
const SCR = 720896, SCRATCH = 327680, VIEW = 0x14100000;

// ---------------------------------------------------------------------------------------------------------------
// Memory and helpers
const memory = new WebAssembly.Memory({ initial: PAGES, maximum: PAGES });
const table = new WebAssembly.Table({ initial: TABLE, element: 'anyfunc' });
let M8 = new Uint8Array(memory.buffer), DV = new DataView(memory.buffer);
function i32(a) { return DV.getInt32(a, true); }
function u32(a) { return DV.getUint32(a, true); }
function cbytes(p) { let e = p; while (M8[e]) e++; return Buffer.from(M8.subarray(p, e)); }
function cstr(p) { return cbytes(p).toString('latin1'); }
function esc(s) { // a name as the module passes it: already spelled (spec section 2); the host refuses a byte it would have to escape
  if (s === '') return '-';
  for (let i = 0; i < s.length; i++) { const c = s.charCodeAt(i); if (c < 0x21 || c > 0x7e) throw new Error('name with an unspelled byte: ' + JSON.stringify(s)); }
  return s === '-' ? '%2D' : s;
}
function escPic(s) { // a picture name keeps the comma of its :xo,yo suffix
  const m = /^(.*:)(-?\d+,-?\d+)$/.exec(s);
  if (m) return esc(m[1]) + m[2];
  return esc(s);
}
const hex8 = (v) => (v >>> 0).toString(16).padStart(8, '0');

// ---------------------------------------------------------------------------------------------------------------
// Output
const outs = {};
function openOut(ext) {
  if (!outPrefix) return null;
  return { fd: fs.openSync(outPrefix + '.' + ext, 'w'), buf: [], n: 0 };
}
function put(o, line) { if (!o) return; o.buf.push(line); o.n += line.length + 1; if (o.n > (1 << 20)) flush(o); }
function flush(o) { if (o && o.buf.length) { fs.writeSync(o.fd, o.buf.join('\n') + '\n'); o.buf = []; o.n = 0; } }
const O = { display: openOut('display.txt'), sound: openOut('sound.txt'), ui: openOut('ui.txt'), cmd: openOut('cmd.txt'), scopes: openOut('scopes.txt'), scope: openOut('scope.txt') };
function flushAll() { for (const k in O) flush(O[k]); }

// ---------------------------------------------------------------------------------------------------------------
// Tables learned from the stored lists
const here = __dirname;
function loadJson(p) { try { return JSON.parse(fs.readFileSync(p, 'utf8')); } catch (e) { return null; } }
const picSizes = loadJson(opt('--picsizes') || path.join(here, 'fake', 'picsizes.json')) || {};
const fontMetrics = loadJson(opt('--fonts') || path.join(here, 'fake', 'fonts.json')) || {};

// ---------------------------------------------------------------------------------------------------------------
// Recording
const replay = opt('--replay-list');
let bin = null, exp = {}, bo = 4, L = [0, 640, 480, 0, 0, 0, 0], mapName = Buffer.alloc(256), interfaceType = 0, pageBitCount = 0, difficulty = 0, side = 0, debugKeys = 0, pageBits = Buffer.alloc(0);
if (!replay) {
  bin = fs.readFileSync(binPath);
  if (bin.toString('latin1', 0, 3) !== 'PR2') throw new Error('not an export2 file');
  exp = loadJson(binPath + '.json') || {};
  L = [];
  for (let i = 0; i < 7; i++) { L.push(bin.readInt32LE(bo)); bo += 4; }
  mapName = bin.subarray(bo, bo + 256); bo += 256;
  [interfaceType, pageBitCount, difficulty, side, debugKeys] = [0, 1, 2, 3, 4].map((i) => bin.readInt32LE(bo + 4 * i)); bo += 20;
  pageBits = bin.subarray(bo, bo + 8 * pageBitCount); bo += 8 * pageBitCount;
}
const DISPLAY_W = L[1], DISPLAY_H = L[2];

// ---------------------------------------------------------------------------------------------------------------
// State of the frame
let curFrame = 0, curTick = 0, curSteps = 0, frameHasView = false, inFrame = false, frameSounds = 0;
let letters = [];
const stat = { bc: 0, bq: 0, ic: 0, fc: 0, items: 0, dropped: 0 };
let lastPalette = Buffer.alloc(1024);
const FNV_P = 0x100000001b3n, MASK = (1n << 64n) - 1n;
function HB(buf) {
  let h = 0xcbf29ce484222325n;
  const w = buf.length - buf.length % 8;
  for (let i = 0; i < w; i += 8) h = ((h ^ buf.readBigUInt64LE(i)) * FNV_P) & MASK;
  for (let i = w; i < buf.length; i++) h = ((h ^ BigInt(buf[i])) * FNV_P) & MASK;
  return h.toString(16).padStart(16, '0');
}

// targets
let targets = []; // live surfaces: {raw, disp, w, h, clip}
let cur = null;
const pictures = new Map(); // escaped name -> {w,h,xo,yo}
const givenPictures = new Set();
const pending = new Map();
const freedNames = new Set();
function mkTarget(raw, w, h) {
  const base = esc(raw);
  let n = 1, disp = base;
  while (targets.some((t) => t.disp === disp) || freedNames.has(disp)) { n++; disp = base + '#' + n; }
  const t = { raw, disp, w, h, clip: [0, 0, w, h] };
  targets.push(t);
  return t;
}
function findTarget(raw, what) {
  for (let i = targets.length - 1; i >= 0; i--) if (targets[i].raw === raw) return targets[i];
  throw new Error(`${what}: no surface called "${raw}" (frame ${curFrame})`);
}
function resetTargets() { targets = []; cur = mkTarget('screen', 640, 480); } // the host's screen starts at 640 by 480 and only grows (presentation-gate.md, "The names of surfaces")
resetTargets();

function emitLine(s) { put(O.display, s); }
function scrSize() { const t = targets.find((x) => x.raw === 'screen'); return t ? [t.w, t.h] : [640, 480]; }
function inBattle(c) { const [W, H] = scrSize(); return c[0] >= 128 && c[1] >= 32 && c[2] <= W && c[3] <= H - 32; }
function needFrame(what) { if (!inFrame) throw new Error(`${what} outside a frame (frame ${curFrame})`); }

// an item: kind, area [x0,y0,x1,y1] already cut (or null for unknown), fields text
function item(kind, area, fields) {
  needFrame(kind);
  if (area && (area[0] >= area[2] || area[1] >= area[3])) { stat.dropped++; if (process.env.SHOWDROP) console.log(`drop frame ${curFrame} ${kind} ${cur.disp} ${area.join(' ')} ${fields}`); return; }
  const t = cur;
  t.used = true;
  if (!frameHasView) { stat.fc++; letters.push('f'); }
  else if (t.raw === 'screen' && inBattle(t.clip)) { stat.bc++; if (!area) stat.bq++; letters.push('b'); }
  else { stat.ic++; letters.push('i'); }
  stat.items++;
  const a = area ? area.join(' ') : '? ? ? ?';
  emitLine(`${kind} ${t.disp} ${a}${fields === '' ? '' : ' ' + fields}`);
}
function cut(x0, y0, x1, y1) {
  const c = cur.clip;
  return [Math.max(x0, c[0], 0), Math.max(y0, c[1], 0), Math.min(x1, c[2], cur.w), Math.min(y1, c[3], cur.h)];
}
function rd8(p) { return M8[p]; }
function ints(p, n) { const r = []; for (let i = 0; i < n; i++) r.push(i32(p + 4 * i)); return r; }

function picSize(name, ename) {
  if (pictures.has(ename)) return pictures.get(ename);
  if (name.startsWith('target:')) {
    const raw = name.slice(7);
    for (let i = targets.length - 1; i >= 0; i--) if (targets[i].raw === raw) return { w: targets[i].w, h: targets[i].h, xo: 0, yo: 0 };
  }
  const s = picSizes[ename];
  if (s) return { w: s[0], h: s[1], xo: s[2], yo: s[3] };
  return null;
}
function sprite(kind, p, x, y, extra) {
  const name = cstr(p), en = escPic(name);
  const sz = picSize(name, en);
  let area = null;
  if (sz) area = cut(x - sz.xo, y - sz.yo, x - sz.xo + sz.w, y - sz.yo + sz.h);
  else {
    const c = cur.clip;
    // a fog tile's picture (32 by 32 at most, offsets 0 or negative) lies right of and below its origin
    const m = name.startsWith('anims/fog.gaf') ? 8 : 400, l = name.startsWith('anims/fog.gaf') ? 40 : 400;
    // a frame whose offsets are 0 (`:0,0`) lies right of and below its origin: from the clip's right or bottom edge on, its area is empty
    if (name.endsWith(':0,0') && (x >= c[2] || y >= c[3])) { stat.dropped++; return; }
    if (x < c[0] - l || x > c[2] + m || y < c[1] - l || y > c[3] + m) { stat.dropped++; return; }
  }
  item(kind, area, `${en} ${x} ${y}${extra === undefined ? '' : ' ' + extra}`);
}
function box(pts) {
  let x0 = 1e9, y0 = 1e9, x1 = -1e9, y1 = -1e9;
  for (const [x, y] of pts) { x0 = Math.min(x0, x); y0 = Math.min(y0, y); x1 = Math.max(x1, x); y1 = Math.max(y1, y); }
  return cut(x0, y0, x1 + 1, y1 + 1);
}
const DRAW = 'smtzunhvr';
function drawLetters(d) { let s = ''; for (let i = 0; i < 9; i++) if (d >> i & 1) s += DRAW[i]; return s === '' ? '-' : s; }
function modelItem(kind, p) {
  const f = {
    type: cstr(u32(p)), model: cstr(u32(p + 4)), x: i32(p + 8), y: i32(p + 12), wx: i32(p + 16), wy: i32(p + 20), wz: i32(p + 24),
    ax: i32(p + 28), ay: i32(p + 32), az: i32(p + 36), colour: i32(p + 40), build: u32(p + 44), cloak: i32(p + 48),
    light: [u32(p + 52), u32(p + 56), u32(p + 60)], keyKind: i32(p + 64), keyNumber: i32(p + 68), cache: i32(p + 72), draw: i32(p + 76),
    n: i32(p + 80), pieces: u32(p + 84),
  };
  const parts = [];
  for (let i = 0; i < f.n; i++) {
    const q = f.pieces + 60 * i;
    parts.push([esc(cstr(q)), ...ints(q + 32, 7)].join(','));
  }
  const key = (f.keyKind === 1 ? 'f' : '') + f.keyNumber;
  const cache = f.cache === 1 ? 'n' : f.cache === 2 ? 'k' : '-';
  const text = `${esc(f.type)} ${esc(f.model)} ${f.x} ${f.y} ${f.wx} ${f.wy} ${f.wz} ${f.ax} ${f.ay} ${f.az} ${f.colour} ${hex8(f.build)} ${f.cloak} ` +
    `${f.light.map(hex8).join(',')} ${key} ${cache} ${drawLetters(f.draw)}${parts.length ? ' ' + parts.join(' ') : ''}`;
  item(kind, cut(-1e9, -1e9, 1e9, 1e9), text);
}
function textWidth(font, s) {
  const fm = fontMetrics[font];
  if (!fm) return null;
  let w = 0;
  for (const ch of s) { const v = fm.w[ch]; if (v === undefined) return null; w += v; }
  return { w, h: fm.h, dx: fm.dx || 0, dy: fm.dy || 0 };
}

const display = {
  FrameBegin: (f, t, s) => {
    if (inFrame) throw new Error(`FrameBegin inside a frame (frame ${curFrame})`);
    inFrame = true; sawBegin = true; freedNames.clear(); for (const tt of targets) tt.used = false;
    // the surface of the frame, with its whole surface as clip
    const scr = targets.find((x) => x.raw === 'screen');
    if (scr) scr.clip = [0, 0, scr.w, scr.h];
    cur = scr;
    emitLine(`frame ${f} ${t} ${s} ${HB(lastPalette)}`);
  },
  FrameEnd: () => { needFrame('FrameEnd'); inFrame = false; sawEnd = true; },
  Palette: (p) => { lastPalette = Buffer.from(M8.subarray(p, p + 1024)); },
  TargetCreate: (n, w, h) => { const nm = cstr(n); if (nm === 'screen') { const t = targets.find((x) => x.raw === 'screen'); t.w = Math.max(t.w, w); t.h = Math.max(t.h, h); return; } mkTarget(nm, w, h); },
  TargetFree: (n) => { const t = findTarget(cstr(n), 'TargetFree'); if (t.used) freedNames.add(t.disp); targets.splice(targets.indexOf(t), 1); if (cur === t) cur = targets.find((x) => x.raw === 'screen'); },
  Target: (n) => { cur = findTarget(cstr(n), 'Target'); },
  Clip: (x0, y0, x1, y1) => { cur.clip = [Math.max(x0, 0), Math.max(y0, 0), Math.min(x1, cur.w), Math.min(y1, cur.h)]; },
  Picture: (n, w, h, xo, yo, tr, px) => {
    const name = cstr(n), en = escPic(name);
    const bytes = Buffer.from(M8.subarray(px, px + w * h));
    const hash = HB(bytes);
    pictures.set(en, { w, h, xo, yo, hash });
    // a bare name (the radar pictures) is spelled `@<name>:<w>x<h>:<hash>` by the host when a `Pixels` item uses it
    const pname = name.startsWith('@') ? en : `@${en}:${w}x${h}:${hash}`;
    const key = pname + ' ' + xo + ' ' + yo;
    if (givenPictures.has(key) || flag('--no-pictures')) return;
    givenPictures.add(key);
    pending.set(en, `picture ${pname} ${xo} ${yo} ${tr} ${bytes.toString('hex')}`);
    if (name.startsWith('@')) { emitLine(pending.get(en)); pending.delete(en); }
  },
  Cursor: (p, x, y) => { needFrame('Cursor'); emitLine(p ? `cursor ${escPic(cstr(p))} ${x} ${y}` : 'cursor - - -'); },
  Sprite: (p, x, y) => sprite('sprite', p, x, y),
  SpriteOpaque: (p, x, y) => sprite('sprite_opaque', p, x, y),
  SpriteBlend: (p, x, y) => sprite('sprite_blend', p, x, y),
  SpriteGray: (p, x, y) => sprite('sprite_gray', p, x, y),
  SpriteShadow: (p, x, y) => sprite('sprite_shadow', p, x, y),
  SpriteLit: (p, x, y, r) => sprite('sprite_lit', p, x, y, r),
  SpriteErase: (p, x, y, r) => sprite('sprite_erase', p, x, y, r),
  Lens: (p, x, y) => sprite('lens', p, x, y),
  Quad: (p, c, s) => {
    const q = ints(c, 8);
    const src = s ? ints(s, 8).join(',') : '-';
    item('quad', box([[q[0], q[1]], [q[2], q[3]], [q[4], q[5]], [q[6], q[7]]]),
      `${escPic(cstr(p))} ${q[0]},${q[1]} ${q[2]},${q[3]} ${q[4]},${q[5]} ${q[6]},${q[7]} ${src}`);
  },
  Blit: (s, x, y) => { const src = findTarget(cstr(s), 'Blit'); src.used = true; item('blit', cut(x, y, x + src.w, y + src.h), `${src.disp} ${x} ${y}`); },
  Copy: (s, sx0, sy0, sx1, sy1, x, y) => {
    const src = findTarget(cstr(s), 'Copy'); src.used = true;
    item('copy', cut(x, y, x + sx1 - sx0 + 1, y + sy1 - sy0 + 1), `${src.disp} ${sx0} ${sy0} ${sx1} ${sy1} ${x} ${y}`);
  },
  Clear: (c) => item('clear', [0, 0, cur.w, cur.h], `${c}`),
  Fill: (x0, y0, x1, y1, c) => item('fill', cut(x0, y0, x1, y1), `${c}`),
  Fade: (x0, y0, x1, y1, l) => item('fade', cut(x0, y0, x1, y1), `${l}`),
  Gray: (x0, y0, x1, y1) => item('gray', cut(x0, y0, x1, y1), ''),
  Dither: (x0, y0, x1, y1, ph) => item('dither', cut(x0, y0, x1, y1), `${ph}`),
  Outline: (a, b, c, d, col) => item('outline', cut(a, b, c + 1, d + 1), `${a} ${b} ${c} ${d} ${col}`),
  OutlineLit: (a, b, c, d, r) => item('outline_lit', cut(a, b, c + 1, d + 1), `${a} ${b} ${c} ${d} ${r}`),
  Line: (ax, ay, bx, by, c) => item('line', box([[ax, ay], [bx, by]]), `${ax} ${ay} ${bx} ${by} ${c}`),
  Pixel: (x, y, c) => item('pixel', cut(x, y, x + 1, y + 1), `${x} ${y} ${c}`),
  Circle: (x, y, r, c) => item('circle', cut(x - r, y - r, x + r + 1, y + r + 1), `${x} ${y} ${r} ${c}`),
  CircleDashed: (x, y, r, c, d, s) => item('circle_dashed', cut(x - r, y - r, x + r + 1, y + r + 1), `${x} ${y} ${r} ${c} ${d} ${s}`),
  Polygon: (c, p, n) => {
    const pts = []; for (let i = 0; i < n; i++) pts.push([i32(p + 8 * i), i32(p + 8 * i + 4)]);
    item('polygon', n ? box(pts) : [0, 0, 0, 0], `${c} ${pts.map((q) => q.join(',')).join(' ')}`);
  },
  Text: (f, fore, back, key, x, y, s) => {
    const font = cstr(f), str = cstr(s);
    if (process.env.TEXTLOG) console.error('text', JSON.stringify(str), x, y, 'clip', cur.clip.join(','), 'target', cur.raw);
    const m = textWidth(font, str);
    let area = null;
    if (m) {
      const a = [x + m.dx, y + m.dy, x + m.dx + m.w, y + m.dy + m.h], c = cur.clip;
      if (a[0] < c[0] || a[1] < c[1] || a[2] >= c[2] || a[3] >= c[3]) { stat.dropped++; return; }
      area = a;
    }
    item('text', area, `${esc(font)} ${fore} ${back} ${key} ${x} ${y} ${esc(str)}`);
  },
  PictureFromTarget: (n, s, sx0, sy0, sx1, sy1) => {
    const name = cstr(n), en = escPic(name);
    findTarget(cstr(s), 'PictureFromTarget');
    pictures.set(en, { w: sx1 - sx0 + 1, h: sy1 - sy0 + 1, xo: 0, yo: 0, hash: '0000000000000000' });
  },
  Pixels: (x0, y0, p) => {
    const name = cstr(p), en = escPic(name);
    let sz = picSize(name, en);
    if (!sz) { const m = /^@.*:(\d+)x(\d+):/.exec(name); if (m) sz = { w: +m[1], h: +m[2] }; }
    // the host spells a made picture's name itself: @<name>:<w>x<h>:<HB of its pixels> (4.E.9: the module gives the bare name)
    const pic = pictures.get(en);
    const shown = pic && pic.hash !== undefined && !name.startsWith('@') ? `@${en}:${pic.w}x${pic.h}:${pic.hash}` : en;
    if (pending.has(en)) { emitLine(pending.get(en)); pending.delete(en); }
    item('pixels', sz ? cut(x0, y0, x0 + sz.w, y0 + sz.h) : null, shown);
  },
  Terrain: (m, sx, sy, x0, y0, x1, y1) => item('terrain', cut(x0, y0, x1, y1), `${esc(cstr(m))} ${sx} ${sy}`),
  Model: (p) => modelItem('model', p),
  Cargo: (p) => modelItem('cargo', p),
  Projectile: (pc, ox, oy, oz, ht, ax, ay, az) =>
    item('projectile', cut(-1e9, -1e9, 1e9, 1e9), `${esc(cstr(pc))} ${ox} ${oy} ${oz} ${ht ? `${ax} ${ay} ${az}` : '- - -'}`),
  Debris: (pc, col, ox, oy, oz, ax, ay, az) =>
    item('debris', cut(-1e9, -1e9, 1e9, 1e9), `${esc(cstr(pc))} ${col} ${ox} ${oy} ${oz} ${ax} ${ay} ${az}`),
  Shard: (pic, col, ox, oy, oz, ax, ay, az, c) => {
    const v = []; for (let i = 0; i < 8; i++) v.push(ints(c + 12 * i, 3).join(','));
    item('shard', cut(-1e9, -1e9, 1e9, 1e9), `${pic ? escPic(cstr(pic)) : '#' + col} ${ox} ${oy} ${oz} ${ax} ${ay} ${az} ${v.join(' ')}`);
  },
};
let sawBegin = false, sawEnd = false;

// ---------------------------------------------------------------------------------------------------------------
// sound, interface, commands
function snd(kind, name, vol, hp, x, y, z) {
  frameSounds++;
  if (process.env.SNDF) console.error(`SNDF ${curFrame} ${kind} ${name} ${vol}`);
  put(O.sound, `${curTick} ${kind} ${name} ${vol === null ? '-' : vol} ${hp ? x : '-'} ${hp ? y : '-'} ${hp ? z : '-'}`);
}
const sound = {
  Play: (n, v, h, x, y, z) => snd('play', cstr(n), v, h, x, y, z),
  Loop: (n, v, h, x, y, z) => snd('loop', cstr(n), v, h, x, y, z),
  PlayFile: (n, v) => snd('play_file', cstr(n), v, 0),
  Wav: (n) => snd('wav', cstr(n), null, 0),
  WavLoop: (n) => snd('wav_loop', cstr(n), null, 0),
  WavFile: (n) => snd('wav_file', cstr(n), null, 0),
  StopAll: () => snd('stop_all', '-', null, 0),
  StopStream: () => snd('stop_stream', '-', null, 0),
};
const unitList = (c, p) => c === 0 ? '-' : ints(p, c).sort((a, b) => a - b).join(',');
const iface = {
  Scroll: (t, x, z) => put(O.ui, `${t} scroll ${x} ${z}`),
  View: (t, n) => put(O.ui, `${t} view ${n}`),
  Select: (c, p) => put(O.ui, `${curTick} select ${unitList(c, p)}`),
  Group: (n, c, p) => put(O.ui, `${curTick} group ${n} ${unitList(c, p)}`),
  Groupsel: (n, c, p) => put(O.ui, `${curTick} groupsel ${n} ${unitList(c, p)}`),
  Speed: (n) => put(O.ui, `${curTick} speed ${n}`),
  RestoreSpeed: (n) => {},
  LeaveMatch: () => { put(O.cmd, `${curTick} leavematch`); },
  GraphicsRuntimeTooOld: () => (opt('--graphics-too-old') === '0' ? 0 : 1),
  Pause: (p) => put(O.cmd, `${curTick} pause ${p}`),
  Console: (p) => put(O.cmd, `${curTick} console ${cstr(p)}`),
  StartMatch: (p) => { put(O.cmd, `${curTick} startmatch ${p}`); return 1; },
};
const commands = {
  Send: (p, n) => put(O.cmd, `${curTick} send ${n} ${Buffer.from(M8.subarray(p, p + n)).toString('hex')}`),
};

// ---------------------------------------------------------------------------------------------------------------
// files: a directory, case-insensitive, both separators; every file is "in an archive"
const gd = path.resolve(gameDir || '.');
const index = new Map(); // lower path -> {real, dir, size, name}
const dirs = new Map();  // lower dir path ('' root) -> [{name, dir:bool, size, key}]
(gameDir ? (function scan(rel) {
  const full = path.join(gd, rel);
  const lst = [];
  for (const e of fs.readdirSync(full, { withFileTypes: true })) {
    const k = (rel ? rel + '/' : '') + e.name;
    if (e.isDirectory()) { lst.push({ name: e.name, dir: true, size: 0, key: k.toLowerCase() }); scan(k); }
    else { const st = fs.statSync(path.join(full, e.name)); lst.push({ name: e.name, dir: false, size: st.size, key: k.toLowerCase() }); index.set(k.toLowerCase(), { real: path.join(full, e.name), size: st.size }); }
  }
  // the frontend's made-up maps: `Canal Crossing.ota` first (the install's listing order puts it first, frontend spec 4.C.5)
  const key = (n) => (n.toLowerCase().startsWith('canal crossing') ? '\u0000' : n.toLowerCase());
  lst.sort((a, b) => (key(a.name) < key(b.name) ? -1 : key(a.name) > key(b.name) ? 1 : 0));
  dirs.set(rel.toLowerCase(), lst);
})('') : null);
const fileCache = new Map();
// the game's files are all in archives (nothing is loose, as the vectors of reference/files/lookup.json say): an archive name is
// separated by `\` only, `/` is an ordinary character, so a name with a `/`, a leading or a doubled `\` finds nothing
function norm(p) {
  if (p.includes('/') || p.startsWith('\\') || p.includes('\\\\') || p.endsWith('\\')) return '\0missing';
  return p.replace(/\\/g, '/').toLowerCase();
}
function fileBytes(k) { let b = fileCache.get(k); if (!b) { b = fs.readFileSync(index.get(k).real); fileCache.set(k, b); } return b; }
function wildRe(p) { p = p === '*.*' ? '*' : p; return new RegExp('^' + p.toLowerCase().replace(/[.+^${}()|[\]\\]/g, '\\$&').replace(/\*/g, '.*').replace(/\?/g, '.') + '$'); }
function listing(pathPat) {
  const n = pathPat.replace(/\\/g, '/');
  const i = n.lastIndexOf('/');
  const dir = i >= 0 ? n.slice(0, i).toLowerCase().replace(/^\/+/, '') : '';
  const pat = i >= 0 ? n.slice(i + 1) : n;
  const l = dirs.get(dir);
  if (!l) return [];
  const re = wildRe(pat);
  return l.filter((e) => re.test(e.name.toLowerCase()));
}
const handles = new Map(); let nextH = 1;
const finds = new Map(); let nextF = 1;
function setFind(fd, e) {
  M8.fill(0, fd, fd + 280);
  DV.setUint32(fd, e.dir ? 0x11 : 0x01, true);
  DV.setUint32(fd + 16, e.dir ? 0 : e.size, true);
  const b = Buffer.from(e.name, 'latin1'); M8.set(b.subarray(0, 259), fd + 20);
}
const files = {
  OpenRead: (p) => { const k = norm(cstr(p)); if (!index.has(k)) return 0; const h = nextH++; handles.set(h, { k, pos: 0 }); return h; },
  Close: (h) => { handles.delete(h); return 0; },
  Seek: (h, p) => { const f = handles.get(h); if (!f) return -1; const len = index.get(f.k).size; f.pos = p === -1 ? len : Math.max(0, Math.min(p, len)); return 0; },
  Tell: (h) => { const f = handles.get(h); return f ? f.pos : -1; },
  Read: (h, buf, n) => {
    const f = handles.get(h); if (!f) return -1;
    const b = fileBytes(f.k); const c = Math.max(0, Math.min(n, b.length - f.pos));
    M8.set(b.subarray(f.pos, f.pos + c), buf); f.pos += c; return c;
  },
  Length: (h) => { const f = handles.get(h); return f ? index.get(f.k).size : 0; },
  LengthByName: (p) => { const k = norm(cstr(p)); return index.has(k) ? index.get(k).size : 0; },
  ReadAt: (p, buf, pos, size) => {
    const k = norm(cstr(p)); if (!index.has(k)) return 0;
    const b = fileBytes(k); if (pos < 0 || pos > b.length) return 0;
    const c = Math.min(size, b.length - pos); M8.set(b.subarray(pos, pos + c), buf); return buf;
  },
  MatchWildcard: (s, p) => wildRe(cstr(p)).test(cstr(s).toLowerCase()) ? 1 : 0,
  FindFirst: (p, fd, state, rec) => {
    if (fd === 0) throw new Error('FindFirst: fd 0');
    if (state === -1 && (rec & 255) === 0) return -1; // the disk alone: nothing is loose
    if (state >= 1) return -1;                         // one archive only
    const l = listing(cstr(p));
    if (!l.length) return -1;
    if (finds.size >= 16) throw new Error('FindFirst: 16 searches open');
    const h = nextF++; finds.set(h, { l, i: 0 }); setFind(fd, l[0]); return h;
  },
  FindNext: (h, fd) => { const f = finds.get(h); if (!f) throw new Error('FindNext: unknown search ' + h); f.i++; if (f.i >= f.l.length) return -1; setFind(fd, f.l[f.i]); return 0; },
  FindClose: (h) => { if (!finds.delete(h)) throw new Error('FindClose: unknown search ' + h); return 0; },
  CountDirectoryEntries: (p, flag) => listing(cstr(p)).filter((e) => !flag || e.dir).length,
};

// ---------------------------------------------------------------------------------------------------------------
// the instance

// ---------------------------------------------------------------------------------------------------------------
// --replay-list FILE: feeds a stored display list through the display imports (a test of the recorder itself).
function runReplay(file) {
  const zlib = null; // the list is read by python when it is compressed: pass a .txt, or an .xz through `xz`-less python
  let text;
  if (file.endsWith('.xz')) text = require('child_process').execFileSync('python3', ['-I', '-c', 'import lzma,sys;sys.stdout.buffer.write(lzma.open(sys.argv[1]).read())', file], { maxBuffer: 1 << 30 }).toString('latin1');
  else text = fs.readFileSync(file, 'latin1');
  const unesc = (t) => t === '-' ? '' : t;
  let heap;
  const reset = () => { heap = SCR + 4096; };
  const alloc = (n) => { const a = heap; heap += (n + 7) & ~7; if (heap > SCR + SCRATCH + 8000000) throw new Error('replay heap'); return a; };
  const str = (t) => { const b = Buffer.from(t, 'latin1'); const a = alloc(b.length + 1); M8.set(b, a); M8[a + b.length] = 0; return a; };
  const intsAt = (v) => { const a = alloc(4 * v.length); v.forEach((x, i) => DV.setInt32(a + 4 * i, x, true)); return a; };
  const toI = (t) => parseInt(t, 10);
  let inF = false, n = 0, bad = 0;
  const endFrame = () => { if (inF) { display.FrameEnd(); inF = false; } };
  const select = (disp, sz) => {
    let t = targets.find((x) => x.disp === disp);
    if (!t) {
      const m = /^(.*)#(\d+)$/.exec(disp);
      const base = m ? m[1] : disp;
      while (!targets.some((x) => x.disp === disp)) { t = mkTarget(unesc(base), sz ? sz[0] : 4096, sz ? sz[1] : 4096); if (t.disp === disp) break; if (targets.length > 40) throw new Error('replay: cannot make ' + disp); }
      t = targets.find((x) => x.disp === disp);
    }
    cur = t; cur.clip = [0, 0, cur.w, cur.h];
    return t;
  };
  for (const line of text.split('\n')) {
    if (!line || line.startsWith('bt-display') || line.startsWith('picture ')) continue;
    reset();
    const p = line.split(' ');
    const k = p[0];
    if (k === 'frame') { endFrame(); frameHasView = true; curFrame = +p[1]; display.FrameBegin(+p[1], +p[2], +p[3]); inF = true; continue; }
    if (k === 'cursor') { display.Cursor(p[1] === '-' ? 0 : str(unesc(p[1]).replace(/^(.*:)(-?\d+),(-?\d+)$/, '$1$2,$3')), p[2] === '-' ? 0 : +p[2], p[3] === '-' ? 0 : +p[3]); continue; }
    const a = p.slice(2, 6).map(toI);
    const t = select(p[1], ['clear', 'blit', 'fade', 'gray'].includes(k) ? [a[2], a[3]] : null);
    if (t.raw === 'screen' && inBattle(a)) t.clip = [128, 32, t.w, t.h - 32];
    const f = p.slice(6);
    const pic = (x) => str(unescPic(x));
    const unescPic = (x) => { const m = /^(.*:)(-?\d+,-?\d+)$/.exec(x); return m ? unesc(m[1]) + m[2] : unesc(x); };
    n++;
    switch (k) {
      case 'sprite': case 'sprite_opaque': case 'sprite_blend': case 'sprite_gray': case 'sprite_shadow': case 'lens': {
        const fn = { sprite: 'Sprite', sprite_opaque: 'SpriteOpaque', sprite_blend: 'SpriteBlend', sprite_gray: 'SpriteGray', sprite_shadow: 'SpriteShadow', lens: 'Lens' }[k];
        display[fn](pic(f[0]), toI(f[1]), toI(f[2])); break; }
      case 'sprite_lit': display.SpriteLit(pic(f[0]), toI(f[1]), toI(f[2]), toI(f[3])); break;
      case 'sprite_erase': display.SpriteErase(pic(f[0]), toI(f[1]), toI(f[2]), toI(f[3])); break;
      case 'quad': {
        const c = [];
        for (let i = 1; i <= 4; i++) c.push(...f[i].split(',').map(toI));
        display.Quad(pic(f[0]), intsAt(c), f[5] === '-' ? 0 : intsAt(f[5].split(',').map(toI))); break; }
      case 'blit': {
        const src = f[0]; let st = targets.find((x) => x.disp === src);
        if (src !== 'screen' && (!st || st.w !== a[2] - a[0] || st.h !== a[3] - a[1])) { if (st) targets.splice(targets.indexOf(st), 1); const keep = cur; st = mkTarget(unesc(src.replace(/#\d+$/, '')), a[2] - a[0], a[3] - a[1]); cur = keep; if (st.disp !== src) throw new Error('replay blit source ' + src + ' vs ' + st.disp); }
        display.Blit(str(st.raw), toI(f[1]), toI(f[2])); break; }
      case 'clear': t.w = a[2]; t.h = a[3]; display.Clear(toI(f[0])); break;
      case 'fill': display.Fill(a[0], a[1], a[2], a[3], toI(f[0])); break;
      case 'fade': display.Fade(a[0], a[1], a[2], a[3], toI(f[0])); break;
      case 'gray': display.Gray(a[0], a[1], a[2], a[3]); break;
      case 'dither': display.Dither(a[0], a[1], a[2], a[3], toI(f[0])); break;
      case 'outline': display.Outline(...f.slice(0, 5).map(toI)); break;
      case 'outline_lit': display.OutlineLit(...f.slice(0, 5).map(toI)); break;
      case 'line': display.Line(...f.slice(0, 5).map(toI)); break;
      case 'pixel': display.Pixel(...f.slice(0, 3).map(toI)); break;
      case 'circle': display.Circle(...f.slice(0, 4).map(toI)); break;
      case 'circle_dashed': display.CircleDashed(...f.slice(0, 6).map(toI)); break;
      case 'polygon': {
        const c = []; for (const q of f.slice(1)) c.push(...q.split(',').map(toI));
        display.Polygon(toI(f[0]), intsAt(c), c.length / 2); break; }
      case 'text': {
        const txt = p.slice(12).join(' ');
        display.Text(str(unesc(f[0])), toI(f[1]), toI(f[2]), toI(f[3]), toI(f[4]), toI(f[5]), str(unesc(txt))); break; }
      case 'pixels': {
        const m = /^@.*:(\d+)x(\d+):/.exec(unesc(f[0]));
        display.Pixels(a[0], a[1], str(unesc(f[0]))); break; }
      case 'terrain': display.Terrain(str(unesc(f[0])), toI(f[1]), toI(f[2]), a[0], a[1], a[2], a[3]); break;
      case 'model': case 'cargo': {
        t.clip = a.slice();
        const item = alloc(88);
        const pieces = f.slice(17);
        const pa = alloc(60 * pieces.length + 8);
        pieces.forEach((pc, i) => { const q = pc.split(','); const b = Buffer.from(unesc(q[0]), 'latin1'); M8.set(b, pa + 60 * i); M8[pa + 60 * i + b.length] = 0; q.slice(1).forEach((v, j) => DV.setInt32(pa + 60 * i + 32 + 4 * j, toI(v), true)); });
        DV.setUint32(item, str(unesc(f[0])), true); DV.setUint32(item + 4, str(unesc(f[1])), true);
        for (let i = 0; i < 9; i++) DV.setInt32(item + 8 + 4 * i, toI(f[2 + i]), true);
        DV.setInt32(item + 40, toI(f[9 + 1]), true); // colour
        DV.setUint32(item + 44, parseInt(f[11], 16), true); DV.setInt32(item + 48, toI(f[12]), true);
        f[13].split(',').forEach((h, i) => DV.setUint32(item + 52 + 4 * i, parseInt(h, 16), true));
        const key = f[14]; DV.setInt32(item + 64, key[0] === 'f' ? 1 : 0, true); DV.setInt32(item + 68, toI(key.replace('f', '')), true);
        DV.setInt32(item + 72, f[15] === 'n' ? 1 : f[15] === 'k' ? 2 : 0, true);
        let d = 0; if (f[16] !== '-') for (const ch of f[16]) d |= 1 << DRAW.indexOf(ch);
        DV.setInt32(item + 76, d, true); DV.setInt32(item + 80, pieces.length, true); DV.setUint32(item + 84, pa, true);
        (k === 'model' ? display.Model : display.Cargo)(item); break; }
      case 'projectile': { t.clip = a.slice(); const ht = f[4] !== '-'; display.Projectile(str(unesc(f[0])), toI(f[1]), toI(f[2]), toI(f[3]), ht ? 1 : 0, ht ? toI(f[4]) : 0, ht ? toI(f[5]) : 0, ht ? toI(f[6]) : 0); break; }
      case 'debris': t.clip = a.slice(); display.Debris(str(unesc(f[0])), ...f.slice(1, 8).map(toI)); break;
      case 'shard': {
        t.clip = a.slice();
        const c = []; for (const q of f.slice(7, 15)) c.push(...q.split(',').map(toI));
        const colour = f[0][0] === '#' ? toI(f[0].slice(1)) : 0;
        display.Shard(f[0][0] === '#' ? 0 : pic(f[0]), colour, ...f.slice(1, 7).map(toI), intsAt(c)); break; }
      default: console.error('replay: unknown kind ' + k); bad++;
    }
  }
  endFrame();
  flushAll();
  console.log(`replayed ${n} items`);
}
if (replay) { O.display && put(O.display, 'bt-display 1.2'); try { runReplay(replay); } catch (e) { fail('replay: ' + e.message, e); } process.exit(0); }

const mod = new WebAssembly.Module(fs.readFileSync(wasmPath));
if (flag('--trace-files')) {
  for (const k of Object.keys(files)) {
    const f = files[k];
    files[k] = (...a) => {
      const r = f(...a);
      let d = '';
      if (['OpenRead', 'LengthByName', 'ReadAt'].includes(k)) d = ' ' + cstr(a[0]);
      else if (k === 'FindFirst' || k === 'CountDirectoryEntries') d = ' ' + cstr(a[0]);
      else if (k === 'MatchWildcard') d = ' ' + cstr(a[0]) + ' ' + cstr(a[1]);
      if (!['Read', 'Seek', 'Tell', 'Length', 'Close', 'FindNext', 'FindClose'].includes(k)) console.error(`[files] frame ${curFrame} ${k}${d} -> ${r}`);
      return r;
    };
  }
}
const music = {
  TrackCount: () => (mapName.some((b) => b !== 0) ? 0 : 16),
  Playing: () => 0,
  SetCategory: (c, f) => snd('music_category', String(c), f, 0),
  PlayTrack: (t) => snd('music_track', String(t), null, 0),
  StartNarration: (p) => snd('narration', cstr(p).split(/[\\/]/).pop() || '-', null, 0),
  StopMusic: () => snd('music_stop', '-', null, 0),
  PauseMusic: () => snd('music_pause', '-', null, 0),
  ResumeMusic: () => snd('music_resume', '-', null, 0),
  SetMusicVolume: (v) => snd('music_volume', String(v), null, 0),
};
const impl = { display, sound, interface: iface, commands, files, music };
const imports = { env: { memory, __indirect_function_table: table } };
const missing = [];
for (const im of WebAssembly.Module.imports(mod)) {
  if (im.module === 'env') continue;
  imports[im.module] = imports[im.module] || {};
  const f = impl[im.module] && impl[im.module][im.name];
  if (!f) missing.push(im.module + '.' + im.name);
  imports[im.module][im.name] = f || (() => { throw new Error('unimplemented import ' + im.module + '.' + im.name); });
}
if (missing.length) console.error('warning: no host function for ' + missing.join(' '));
const inst = new WebAssembly.Instance(mod, imports);
const ex = inst.exports;
const fuelSet = () => { if (ex.__fuel_set) ex.__fuel_set(2147483647n); };

function fail(msg, err) {
  flushAll();
  console.error(`harness2: ${msg}`);
  if (err && err.stack && !flag('--quiet')) console.error(err.stack.split('\n').slice(0, 6).join('\n'));
  process.exit(2);
}

// PresentationLoad
{
  M8.fill(0, SCR, SCR + 400);
  for (let i = 0; i < 7; i++) DV.setInt32(SCR + 4 * i, L[i], true);
  M8.set(mapName, SCR + 28);
  DV.setInt32(SCR + 284, interfaceType, true);
  DV.setInt32(SCR + 288, pageBitCount, true);
  DV.setInt32(SCR + 304, debugKeys, true);
  const pb = SCR + 320;
  M8.set(pageBits, pb);
  DV.setUint32(SCR + 292, pageBitCount ? pb : 0, true);
  DV.setInt32(SCR + 296, difficulty, true);
  DV.setInt32(SCR + 300, side, true);
  if (pb + pageBits.length > SCR + SCRATCH) fail('the page bits do not fit');
}
let fuelMax = 0n;
try {
  fuelSet();
  const r = ex.Load(SCR);
  if (r !== 0) fail('Load returned ' + r);
} catch (e) { fail('Load trapped: ' + e.message, e); }
if (O.display) put(O.display, 'bt-display 1.2');
if (opt('--rc')) { // temporary: the kept and shadow pictures of a made list against its stored frame (rastcheck build)
  const [listPath, framePath] = opt('--rc').split(',');
  const fr = fs.readFileSync(framePath);
  const FW = fr.readUInt16LE(6), FH = fr.readUInt16LE(8), PX = fr.subarray(1040);
  const blendF = fs.readFileSync(path.join(gameDir, 'palettes', fs.readdirSync(path.join(gameDir, 'palettes')).find((n) => /\.alp$/i.test(n))));
  const items = fs.readFileSync(listPath, 'latin1').split('\n').filter((l) => l.startsWith('model '));
  for (const line of items) {
    const f = line.split(' ');
    const [type, model] = [f[6], f[7]];
    const ox = +f[8], oy = +f[9], wx = +f[10], wy = +f[11], wz = +f[12], ax = +f[13], ay = +f[14], az = +f[15], colour = +f[16], build = f[17], cloak = +f[18];
    const light = f[19].split(',').map((h) => parseInt(h, 16));
    const key = f[20], cache = f[21], draw = f[22];
    const pieces = f.slice(23).map((p) => p.split(','));
    const IT = SCR + 0x20000, STR = SCR + 0x30000;
    let sp = STR;
    const putS = (str) => { const a = sp; for (let i = 0; i < str.length; i++) M8[sp++] = str.charCodeAt(i); M8[sp++] = 0; return a; };
    M8.fill(0, IT, IT + 88 + 60 * pieces.length);
    DV.setUint32(IT, putS(type), true); DV.setUint32(IT + 4, putS(model), true);
    [ox, oy, wx, wy, wz, ax, ay, az, colour].forEach((v, i) => DV.setInt32(IT + 8 + 4 * i, v, true));
    DV.setUint32(IT + 44, parseInt(build, 16), true); DV.setInt32(IT + 48, cloak, true);
    light.forEach((v, i) => DV.setUint32(IT + 52 + 4 * i, v, true));
    DV.setUint32(IT + 80, pieces.length, true); DV.setUint32(IT + 84, IT + 88, true);
    pieces.forEach((p, i) => {
      const b = IT + 88 + 60 * i;
      for (let k = 0; k < p[0].length; k++) M8[b + k] = p[0].charCodeAt(k);
      for (let k = 1; k <= 7; k++) DV.setInt32(b + 32 + 4 * (k - 1), +p[k], true);
    });
    const OUT = SCR + 0x10000;
    const rr = ex.rc_run(IT, OUT);
    if (rr) { console.log(`${key}: rc_run ${rr}`); continue; }
    const [w, h, L] = [i32(OUT), i32(OUT + 4), i32(OUT + 8)];
    const col = Array.from({ length: 5 }, (_, k) => i32(OUT + 12 + 4 * k)), sh = Array.from({ length: 5 }, (_, k) => i32(OUT + 32 + 4 * k));
    const [wk, hk, xok, yok, cp] = col, [ws, hs, xos, yos, sp2] = sh;
    const bg = 3, shb = blendF[(0 << 8) + bg];
    { const hist = {}; for (let q = 0; q < wk * hk; q++) { const v = M8[cp + q]; hist[v] = (hist[v] || 0) + 1; } console.log('  col hist', JSON.stringify(hist).slice(0, 200), 'shadow nonzero', (() => { let c = 0; for (let q = 0; q < ws * hs; q++) if (M8[sp2 + q]) c++; return c; })()); }
    let bad = 0, okc = 0, badk = 0, oks = 0, bads = 0, tot = 0;
    const Wy = (wy >> 16) << 16 >> 16;
    for (let j = 0; j < hk; j++) for (let i = 0; i < wk; i++) {
      const x = ox - xok + i, y = oy - yok + j;
      if (x < 128 || x >= 640 || y < 32 || y >= 448) continue;
      const c = M8[cp + j * wk + i], fp = PX[y * FW + x];
      if (c !== 1) { if (fp === c) okc++; else bad++; }
    }
    // the shadow: where the picture has no pixel
    const X = ox + 5, Y = oy + (Wy >> 1) - (-0 >> 1);
    const shadowAt = new Map();
    for (let j = 0; j < hs; j++) for (let i = 0; i < ws; i++) if (M8[sp2 + j * ws + i] !== 1 && M8[sp2 + j * ws + i] !== 0 ? false : true) {}
    let shpix = 0;
    for (let j = 0; j < hs; j++) for (let i = 0; i < ws; i++) {
      const x = X - xos + i, y = Y - yos + j;
      if (x < 128 || x >= 640 || y < 32 || y >= 448) continue;
      const kx = x - (ox - xok), ky = y - (oy - yok);
      let covered = kx >= 0 && ky >= 0 && kx < wk && ky < hk && M8[cp + ky * wk + kx] !== 1;
      if (covered) continue;
      const sv = M8[sp2 + j * ws + i]; // nonzero: the shadow pixel is not the key (the mask holds 1 there)
      const fp = PX[y * FW + x];
      if (sv !== 0) { shpix++; if (fp === shb) oks++; else bads++; } else { if (fp === bg) oks++; else bads++; }
    }
    console.log(`${key} ${model} ${draw}: kept ${wk}x${hk} (${okc} ok ${bad} bad), shadow ${ws}x${hs} L ${L} (${oks} ok ${bads} bad, ${shpix} shadow pixels)`);
  }
  process.exit(0);
}


const dumpView = opt('--dump-view') ? [+opt('--dump-view').split(':')[0], opt('--dump-view').split(':').slice(1).join(':')] : null;
const t0 = Date.now();
let nframes = 0, ended = false;
const frameStats = [];
while (bo < bin.length && !ended) {
  let [frame, tick, steps, me, hasView, nin, nev, nrad, nposes, nruns] = Array.from({ length: 10 }, (_, i) => bin.readUInt32LE(bo + 4 * i)); bo += 40;
  // the arrays, one after the other from the base of the scratch area (laid out as the gate does)
  let at = SCR + 56;
  // --close-at F: the window's close request (input kind 11, a and b 0) is added to the inputs of frame F
  const closeIn = opt('--close-at') !== null && frame === +opt('--close-at') ? 1 : 0;
  const inA = at; M8.set(bin.subarray(bo, bo + 12 * nin), inA); bo += 12 * nin;
  if (closeIn) { DV.setInt32(inA + 12 * nin, 11, true); DV.setInt32(inA + 12 * nin + 4, 0, true); DV.setInt32(inA + 12 * nin + 8, 0, true); }
  nin += closeIn; at += 12 * nin;
  const evA = at; M8.set(bin.subarray(bo, bo + 32 * nev), evA); at += 32 * nev; bo += 32 * nev;
  const radA = at; at += 16 * nrad;
  for (let i = 0; i < nrad; i++) {
    const t = bin.readInt32LE(bo), k = bin.readUInt32LE(bo + 4), n = bin.readUInt32LE(bo + 8); bo += 12;
    DV.setInt32(radA + 16 * i, t, true); DV.setUint32(radA + 16 * i + 4, k, true); DV.setUint32(radA + 16 * i + 8, n, true); DV.setUint32(radA + 16 * i + 12, at, true);
    M8.set(bin.subarray(bo, bo + n), at); at += n; bo += n; at = (at + 3) & ~3;
  }
  const poA = at; M8.set(bin.subarray(bo, bo + 16 * nposes), poA); at += 16 * nposes; bo += 16 * nposes;
  if (at - SCR > SCRATCH) fail(`frame ${frame}: the input arrays take ${at - SCR} bytes and the scratch area holds ${SCRATCH}`);
  for (let i = 0; i < nruns; i++) {
    const d = bin.readUInt32LE(bo), n = bin.readUInt32LE(bo + 4); bo += 8;
    M8.set(bin.subarray(bo, bo + n), VIEW + d); bo += n;
  }
  if (opt('--gametype') && hasView) M8[VIEW + 10] = +opt('--gametype'); // a made-up game type for the whole run
  const w = [frame, tick, steps, nin, inA, nev, evA, hasView ? VIEW : 0, me, nrad, radA, nposes, poA];
  w.push(0); w.forEach((v, i) => DV.setInt32(SCR + 4 * i, v, true));
  curFrame = frame; curTick = tick; curSteps = steps; frameHasView = !!hasView; frameSounds = 0; sawBegin = sawEnd = false;
  stat.bc = stat.bq = stat.ic = stat.fc = stat.items = stat.dropped = 0; letters = [];
  const inRange = frame >= fromFrame && frame <= toFrame;
  if (flag('--dump-input') && inRange) {
    console.log(`frame ${frame} tick ${tick} steps ${steps} match ${me} view ${hasView ? 'yes' : 'no'} inputs ${nin} events ${nev} radar ${nrad} poses ${nposes} runs ${nruns}`);
    for (let i = 0; i < Math.min(nin, 4); i++) console.log(`  input ${i32(inA + 12 * i)} ${i32(inA + 12 * i + 4)} ${i32(inA + 12 * i + 8)}`);
    for (let i = 0; i < Math.min(nev, 6); i++) console.log(`  event tick ${i32(evA + 32 * i)} ${ints(evA + 32 * i + 4, 7).join(' ')}`);
    for (let i = 0; i < Math.min(nposes, 3); i++) console.log(`  pose ${ints(poA + 16 * i, 4).join(' ')}`);
    if (hasView) console.log(`  view: tick ${u32(VIEW + 4)} viewer ${M8[VIEW + 8]} map ${u32(VIEW + 20)}x${u32(VIEW + 24)} units ${u32(VIEW + 52)} features ${u32(VIEW + 68)}` +
      (u32(VIEW + 52) ? ` unit0 id ${u32(VIEW + 1144)} x ${i32(VIEW + 1144 + 4)}` : ''));
  }
  // the outputs of out-of-range frames are dropped: keep the file contents of the range only
  const saved = {};
  if (!inRange) for (const k in O) { saved[k] = O[k]; O[k] = null; }
  try {
    fuelSet();
    const r = ex.Frame(SCR);
    if (ex.__fuel_get) { const used = 2147483647n - ex.__fuel_get(); if (used > fuelMax) fuelMax = used; }
    if (r === 1) ended = true;
  } catch (e) {
    for (const k in saved) O[k] = saved[k];
    fail(`frame ${frame} (tick ${tick}) trapped: ${e.message}`, e);
  }
  if (process.env.MDUMP && process.env.MDUMP.split(',').includes(String(frame))) { const A = 0x151a0000 + 0x4000000 - 0x10000; console.log(`mdump ${frame} ${ints(A, 8).join(' ')} | ${ints(A + 32, 30).join(' ')} | idx ${i32(A + 152)} last ${u32(A + 156)} count ${i32(A + 160)} mood ${i32(A + 164)} clock ${u32(A + 168)} prev ${u32(A + 188)}`); }
  if (process.env.VIEWHASH && hasView) { // the probe's hash of the view's header, players and player names (FNV-1a 64), for the table of a probe build
    let h = 0xcbf29ce484222325n; const P = 0x100000001b3n, MK = (1n << 64n) - 1n;
    const hb = (a, n) => { for (let i = 0; i < n; i++) h = ((h ^ BigInt(M8[a + i])) * P) & MK; };
    hb(VIEW, 1144); hb(VIEW + 8542352, 320);
    console.log(`vh ${frame} ${h.toString(16)}`);
  }
  if (process.env.INHASH) { // the probe's hash of the frame's input (FNV-1a 64 of the counts, the inputs, the events and the poses)
    let h = 0xcbf29ce484222325n; const P = 0x100000001b3n, MK = (1n << 64n) - 1n;
    const hw = (v) => { for (let k = 0; k < 4; k++) h = ((h ^ BigInt((v >>> (8 * k)) & 255)) * P) & MK; };
    const hb = (a, n) => { for (let i = 0; i < n; i++) h = ((h ^ BigInt(M8[a + i])) * P) & MK; };
    for (const v of [frame, tick, steps, nin, nev, me, nrad, nposes]) hw(v >>> 0);
    hb(inA, 12 * nin); hb(evA, 32 * nev); hb(poA, 16 * nposes);
    console.log(`ih ${frame} ${h.toString(16)}`);
  }
  if (process.env.CALLHASH) { // the probe build's category hashes of its calls on the watched layers: 7 u64 at PM + 0x7000, the count at +64
    const a = 0x151a7000, hs = [];
    for (let k = 0; k < 12; k++) hs.push((BigInt(u32(a + 8 * k + 4)) << 32n | BigInt(u32(a + 8 * k))).toString(16));
    console.log(`ch ${frame} ${u32(a + 96)} ${hs.join(' ')}`);
  }
  if (process.env.SPMIN) { // the lowest stack pointer the instrumented build wrote (a cell at 0x18000000)
    const v = u32(402653184); if (!global.__spmin || v < global.__spmin) { global.__spmin = v; console.log(`spmin frame ${frame} ${v}`); }
  }
  if (process.env.COVBASE) { // function coverage of an instrumented build: bytes at COVBASE, one for each function; print the functions first seen in this frame
    const cb = +process.env.COVBASE; const CN = +(process.env.COVN || 4096); global.__cov = global.__cov || new Uint8Array(CN);
    const fresh = [];
    for (let i = 0; i < CN; i++) { if (M8[cb + i] && !global.__cov[i]) { global.__cov[i] = 1; fresh.push(i); } }
    if (fresh.length) console.log(`cov frame ${frame}: ${fresh.join(' ')}`);
  }
  if (flag('--dbg')) { // the debug ring of a build with the `dbg` feature: count at PM+0x8000, 8 words an entry from PM+0x8004
    const pm = 0x151a0000 + 0x8000, nd = u32(pm);
    if (inRange) for (let i = 0; i < Math.min(nd, 4000); i++) console.log(`dbg f${frame} t${tick}: ${ints(pm + 4 + 32 * i, 8).join(' ')}`);
    DV.setUint32(pm, 0, true);
  }
  if (inRange) {
    if (!sawBegin || !sawEnd || inFrame) console.error(`warning: frame ${frame}: FrameBegin/FrameEnd ${sawBegin ? '' : 'missing '}${sawEnd ? '' : 'FrameEnd missing'}`);
    put(O.scope, `${frame} ${letters.join('')}`);
    put(O.scopes, `${frame} ${tick} ${stat.bc} ${stat.bq} ${stat.ic} ${stat.fc} ${frameSounds}`);
  }
  for (const k in saved) O[k] = saved[k];
  inFrame = false;
  if (dumpView && frame === dumpView[0]) fs.writeFileSync(dumpView[1], M8.subarray(VIEW, VIEW + 17393792));
  nframes++;
}
if (opt('--dump-tables')) { // the palette tables of src/rast.rs (state at PM + 0x1a0080)
  const st = 0x151a0000 + 0x1a0080, bp = u32(st), sp2 = u32(st + 4), f = opt('--dump-tables');
  if (u32(st + 8) === 1) { fs.writeFileSync(f + '.blend', M8.subarray(bp, bp + 65536)); fs.writeFileSync(f + '.shade', M8.subarray(sp2, sp2 + 8192)); }
  else console.error('tables not built, state', u32(st + 8));
}
try { fuelSet(); ex.Shutdown(); } catch (e) { fail('Shutdown trapped: ' + e.message, e); }
flushAll();
if (!flag('--quiet')) console.log(`${path.basename(binPath)}: ${nframes} frames in ${Date.now() - t0} ms, fuel max ${fuelMax}`);
