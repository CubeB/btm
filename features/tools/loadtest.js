// Local test of the load slots: node loadtest.js module.wasm
// A fake host with made-up game files (written from the spec's statements); it checks that the slots run, and prints what they leave.
const fs = require('fs');
const wasm = fs.readFileSync(process.argv[2]);
const PAGES = 4400;
const mem = new WebAssembly.Memory({ initial: PAGES, maximum: PAGES });
const table = new WebAssembly.Table({ element: 'anyfunc', initial: 600, maximum: 600 });
const u8 = new Uint8Array(mem.buffer);
const dv = new DataView(mem.buffer);
const BB = 0x100000, LOADB = 0x10100000;
let blockTop = BB + 0x400000; // services allocate from here
let loadTop = LOADB + 0x1000;
const GAME = BB + 0x1000;
const O = { width: 82483, height: 82487, fcount: 82515, scan: 82519, features: 82543, cells: 82567, defs: 82843, pool: 82443 };
const W = 40, H = 30;
const cstr = (p) => { let s = ''; while (u8[p]) s += String.fromCharCode(u8[p++]); return s; };
const put = (p, s) => { for (let i = 0; i < s.length; i++) u8[p + i] = s.charCodeAt(i); u8[p + s.length] = 0; };

// ---- the made-up files ----
const files = {}; // lower-case name -> {name, data: Buffer, arch: position or -1}
const dirs = []; // [{path, state}]
function addFile(name, data, arch) { files[name.toLowerCase()] = { name, data: Buffer.from(data), arch }; }
function u32(...v) { const b = Buffer.alloc(4 * v.length); v.forEach((x, i) => b.writeInt32LE(x, 4 * i)); return b; }
function gaf(seqs) { // seqs: [[name, loop, [durations]]]
  const n = seqs.length; let off = 12 + 4 * n; const parts = []; const offs = [];
  const recs = seqs.map(([name, loop, durs]) => {
    const b = Buffer.alloc(40 + 8 * durs.length); b.writeUInt16LE(durs.length, 0); b[2] = loop; b.write(name, 8);
    return { b, durs };
  });
  let pos = off; const seqOff = []; recs.forEach(r => { seqOff.push(pos); pos += r.b.length; });
  const frameOff = []; const frames = [];
  recs.forEach((r, i) => r.durs.forEach((d, j) => { frameOff.push(pos); const f = Buffer.alloc(24); f.writeUInt32LE(pos + 24 * 0 + 24 * 0, 20); frames.push(f); r.b.writeUInt32LE(pos, 40 + 8 * j); r.b.writeUInt32LE(d, 44 + 8 * j); pos += 24; }));
  // frame data offset (word at 16) -> point at the end of file
  const total = pos + 16;
  frames.forEach((f, k) => f.writeUInt32LE(total - 16, 16));
  const head = Buffer.alloc(off); head.writeUInt32LE(0x10100, 0); head.writeUInt32LE(n, 4);
  seqOff.forEach((o, k) => head.writeUInt32LE(o, 12 + 4 * k));
  return Buffer.concat([head, ...recs.map(r => r.b), ...frames, Buffer.alloc(16)]);
}
function tdo() { // two nodes: root with child; root has 4 faces and 4 vertices
  const nodes = Buffer.alloc(52 * 2); const vs = Buffer.alloc(12 * 4); const fs_ = Buffer.alloc(32 * 4); const idx = Buffer.alloc(64);
  const names = Buffer.from('root\0kid\0\0\0\0');
  const ys = [10, 30, 20, 40];
  ys.forEach((y, i) => { vs.writeInt32LE(i + 1, 12 * i); vs.writeInt32LE(y, 12 * i + 4); vs.writeInt32LE(-(i + 1), 12 * i + 8); });
  const hs = [[0, 1], [2, 3], [1, 2], [0, 0]]; // faces: heights 20, 60/2=30, 25?, 10
  hs.forEach((h, i) => { fs_.writeInt32LE(0, 32 * i); fs_.writeInt32LE(2, 32 * i + 4); idx.writeUInt16LE(h[0], 8 * i); idx.writeUInt16LE(h[1], 8 * i + 2); });
  const L = { nodes: 0, names: 104, vs: 104 + names.length, fs: 104 + names.length + vs.length, idx: 104 + names.length + vs.length + fs_.length };
  hs.forEach((h, i) => fs_.writeInt32LE(L.idx + 8 * i, 32 * i + 12));
  const n0 = nodes; n0.writeInt32LE(4, 4); n0.writeInt32LE(4, 8); n0.writeInt32LE(2, 12); n0.writeInt32LE(5, 16); n0.writeInt32LE(6, 24);
  n0.writeInt32LE(L.names, 28); n0.writeInt32LE(L.vs, 36); n0.writeInt32LE(L.fs, 40); n0.writeInt32LE(0, 44); n0.writeInt32LE(52, 48);
  nodes.writeInt32LE(0, 52 + 4); nodes.writeInt32LE(0, 52 + 8); nodes.writeInt32LE(-1, 52 + 12); nodes.writeInt32LE(L.names + 5, 52 + 28); nodes.writeInt32LE(L.vs, 52 + 36); nodes.writeInt32LE(L.fs, 52 + 40);
  return Buffer.concat([nodes, Buffer.alloc(104 - 104), names, vs, fs_, idx]);
}
const tdf1 = `// metal
[IceMetal01] { /* c */ description = Metal Deposit; footprintx=3; footprintz = 3; filename = icemetal;
 seqname = metal01; seqnameshad=; metal=122; shadtrans=1; damage=32009; indestructible=1; Name=x; name=y; NAME=z; }
[IceMetal02] { filename=icemetal; seqname=metal02; seqnamedie=metal01; metal=76; footprintx=3;footprintz=3;indestructible=1; animating=1; sparktime = 0.5;
  [sub] { footprintx = 9; } }
[IceVent04] { animating=1; geothermal=1; indestructible=1; filename=icevents; seqname=vent04; footprintx=1; footprintz=1; }
[IceChunk02] { filename=icevents; seqname=vent04; featuredead = icechunk02scar; featureburnt = armack_dead; }
[IceChunk02Scar] { filename=icescars; seqname=chunk02scar; animtrans=1; reproducearea=6; featuredead=icechunk02scar; }
`;
const tdf2 = `[armack_dead] { object=armack_dead; description=Wreckage; footprintx=2; footprintz=2; damage=832; metal=240; height=20; blocking=1; reclaimable=1; }
[DragonsTeeth] { object=armack_dead; footprintx=1; footprintz=1; }`;
addFile('features\\ice\\METAL.TDF', tdf1, 0);
addFile('features\\Corpses\\arm_corpses.tdf', tdf2, 1);
addFile('features\\Corpses\\readme.txt', 'x', 1);
addFile('anims\\icemetal.GAF', gaf([['metal01', 1, [10, 11]], ['metal02', 1, [12]]]), 0);
addFile('anims\\icevents.GAF', gaf([['vent04', 1, [10]]]), 0);
addFile('anims\\icescars.GAF', gaf([['chunk02scar', 1, [7]]]), 0);
addFile('objects3d\\armack_dead.3DO', tdo(), 0);
const dirTree = { 'features': [['ice', 1], ['Corpses', 1]], 'features\\ice': [['METAL.TDF', 0, 0]], 'features\\corpses': [['arm_corpses.tdf', 0, 1], ['readme.txt', 0, 1], ['.', 1], ['..', 1]] };
// archive 0 holds features\ice; archive 1 holds features\Corpses
const archDirs = { 0: { 'features': ['ice'], 'features\\ice': ['METAL.TDF'] }, 1: { 'features': ['Corpses'], 'features\\corpses': ['arm_corpses.tdf', 'readme.txt'] } };
const searches = {}; let nextH = 1;
function entriesFor(path, state, rec) {
  const m = path.toLowerCase().match(/^(.*)\\\*$/); const dir = m[1];
  const out = [];
  const arches = state === -1 ? [] : rec ? [0, 1].filter(a => a >= state) : [[0, 1].find(a => a >= state && archDirs[a][dir])].filter(a => a !== undefined);
  for (const a of arches) { const d = archDirs[a][dir]; if (!d) continue; for (const nm of d) { const full = (dir + '\\' + nm).toLowerCase(); const isDir = archDirs[a][full] !== undefined; out.push({ name: nm, dir: isDir }); } }
  return out;
}
let fuelCalls = 0;
const log = [];
const L = (...a) => log.push(a.join(' '));
const imp = {
  env: { memory: mem, __indirect_function_table: table },
  files: {
    LengthByName: (p) => { const f = files[cstr(p).toLowerCase()]; return f ? f.data.length : 0; },
    ReadAt: (p, b, pos, size) => { const f = files[cstr(p).toLowerCase()]; if (!f) return 0; f.data.copy(u8, b, pos, pos + size); return b; },
    FindFirst: (p, fd, st, rec) => { const es = entriesFor(cstr(p), st, rec & 255); if (!es.length) return -1; const h = nextH++; searches[h] = { es, i: 0 }; fill(fd, es[0]); return h; },
    FindNext: (h, fd) => { const s = searches[h]; s.i++; if (s.i >= s.es.length) return -1; fill(fd, s.es[s.i]); return 0; },
    FindClose: (h) => { delete searches[h]; return 0; },
  },
  los_radar: { GetMapCell: (x, z) => (x < 0 || z < 0 || x >= W || z >= H) ? 0 : cells() + 13 * (z * W + x), SoundHeardMask: () => 0 },
  map: { GetCellMeanHeight: () => 0, GetGroundHeight: () => 65536 },
  mission: { GetGameType: () => 2, CountMissionFeatures: () => { L('Count'); return 2; }, GetMissionFeature: (i, rec) => { const nm = ['IceMetal02', 'IceVent04'][i]; const a = loadTop; loadTop += 32; put(a, nm); dv.setInt32(rec, a, true); dv.setInt32(rec + 4, 10 + 5 * i, true); dv.setInt32(rec + 8, 8, true); return 1; } },
  network: { SendFeatureHit() {}, SendFeatureKilled() {}, SendFeatureBurning() {}, SendFeatureReclaimed() {} },
  scripts: { ObjectStateSize: (o) => { L('ObjectStateSize', o.toString(16)); return 88; } },
  weapons: { FindWeaponByName: (p) => { L('FindWeaponByName', JSON.stringify(cstr(p))); return 0; } },
  services: {
    GameRand: () => 0, RandomInt: () => 0,
    SimAllocTagged: (t, n) => { const a = blockTop; blockTop += (n + 7) & ~7; L('SimAllocTagged', cstr(t), n, '=', (a - BB).toString(16)); return a; },
    SimRealloc: (p, n) => { const a = blockTop; blockTop += (n + 7) & ~7; if (p) u8.copyWithin(a, p, p + Math.min(n, 256 * 1000)); L('SimRealloc', p ? 'ptr' : 'null', n); return a; },
    LoadAlloc: (n) => { const a = loadTop; loadTop += (n + 7) & ~7; if (loadTop > LOADB + 60e6) throw new Error('region full'); return a; },
    FatalError: (m) => { throw new Error('FatalError ' + cstr(m)); },
    RecordSimEvent: (k, f, a, n) => L('RecordSimEvent', k, n),
    InitGafSequence() {}, StepGafSequence: () => 0, GetGafSequenceFrame: () => 0,
    Emit: (p, n) => L('Emit', Array.from({ length: n / 4 }, (_, i) => dv.getInt32(p + 4 * i, true)).join(',')),
  },
};
function fill(fd, e) { dv.setInt32(fd, e.dir ? 0x11 : 1, true); put(fd + 20, e.name); }
const cells = () => BB + dv.getInt32(GAME + O.cells, true) - 0 + 0 === 0 ? 0 : dv.getInt32(GAME + O.cells, true) + BB;
// the table functions reached by the module; stub
const wasmMod = new WebAssembly.Module(wasm);
const inst = new WebAssembly.Instance(wasmMod, imp);
const ex = inst.exports;
const g = (name) => new DataView(mem.buffer).setInt32(ex[name].value ? 0 : 0, 0);
// data words: exported globals holding the address of the word
const setWord = (name, v) => { dv.setInt32(ex[name].value, v, true); };
setWord('g_game', GAME); setWord('g_blockBase', BB);
// the block: Game, then cells
const CELLS = BB + 0x300000;
dv.setInt32(GAME + O.cells, CELLS - BB, true); dv.setInt32(GAME + O.width, W, true); dv.setInt32(GAME + O.height, H, true);
dv.setInt32(GAME + O.defs, 0x5555, true);
for (let i = 0; i < W * H; i++) { dv.setUint16(CELLS + 13 * i + 8, 0xffff, true); u8[CELLS + 13 * i + 12] = 80; u8[CELLS + 13 * i + 7] = 3; }
const t0 = Date.now();
ex.LoadFeatureFileList();
ex.NopAfterFeatureEnum();
ex.InitFeatureAnimPool(0);
const pool = GAME + O.pool;
console.log('pool entries', dv.getInt32(pool, true).toString(16), 'free', dv.getInt32(pool + 16, true), 'spot2047 prev/next', dv.getInt16(BB + dv.getInt32(pool, true) + 48 * 2047, true), dv.getInt16(BB + dv.getInt32(pool, true) + 48 * 2047 + 2, true));
function typ(i) { return BB + dv.getInt32(GAME + O.features, true) + 256 * i; }
const names = ['IceMetal01', 'IceMetal02', 'IceVent04', 'IceChunk02'];
for (const n of names) { const a = loadTop; loadTop += 32; put(a, n); console.log('LoadFeatureType', n, '=', ex.LoadFeatureType(a)); }
function dumpType(i) {
  const t = typ(i); const d = {};
  d.name = cstr(t); d.desc = cstr(t + 128); d.fp = [dv.getInt16(t + 148, true), dv.getInt16(t + 150, true)];
  d.filename = cstr(t + 152); d.anims = dv.getUint32(t + 168, true).toString(16);
  d.seq = ['seq', 'seqshad', 'burn', 'burnshad', 'die', 'dieshad', 'recl', 'reclshad'].map((n, k) => dv.getUint32(t + 172 + 4 * k, true).toString(16)).join(',');
  d.anim = [dv.getUint16(t + 204 + 2, true), u8[t + 204 + 4], dv.getUint32(t + 204 + 8, true).toString(16)];
  d.burnTime = dv.getUint16(t + 232, true); d.damage = dv.getUint16(t + 234, true); d.metal = dv.getFloat32(t + 240, true); d.energy = dv.getFloat32(t + 236, true);
  d.dead = [dv.getUint16(t + 244, true), dv.getUint16(t + 246, true), dv.getUint16(t + 248, true)];
  d.h = [u8[t + 250], u8[t + 251], u8[t + 252], u8[t + 253]]; d.flags = dv.getUint16(t + 254, true);
  return JSON.stringify(d);
}
const a1 = loadTop; loadTop += 32; put(a1, 'armack_dead');
console.log('FindOrLoad armack_dead', ex.FindOrLoadFeatureType(a1)); console.log('again', ex.FindOrLoadFeatureType(a1)); put(a1, 'iceVENT04'); console.log('find vent', ex.FindOrLoadFeatureType(a1));
ex.ResolveFeatureLinks();
const cnt = dv.getInt32(GAME + O.fcount, true); console.log('count', cnt);
for (let i = 0; i < cnt; i++) console.log(i, dumpType(i));
ex.PlaceMissionFeatures();
ex.StampFeatureMetal();
let metal = []; for (let i = 0; i < W * H; i++) if (u8[CELLS + 13 * i + 7] != 3) metal.push(i + ':' + u8[CELLS + 13 * i + 7]);
console.log('metal cells', metal.join(' '));
let fc = []; for (let i = 0; i < W * H; i++) { const f = dv.getUint16(CELLS + 13 * i + 8, true); if (f != 0xffff) fc.push(i + ':' + f.toString(16)); }
console.log('feature cells', fc.join(' '));
// the model
const m = dv.getUint32(typ(4) + 152, true);
console.log('model base', m.toString(16), 'n0 vs', dv.getUint32(m + 36, true).toString(16), 'faces', dv.getUint32(m + 40, true).toString(16), 'sib', dv.getUint32(m + 44, true), 'child', dv.getUint32(m + 48, true).toString(16), 'first', dv.getInt32(m + 12, true), 'box', dv.getInt32(m + 16, true), dv.getInt32(m + 24, true));
const fa = dv.getUint32(m + 40, true); const vsA = dv.getUint32(m + 36, true);
const hf = []; for (let i = 0; i < 4; i++) { const idx = dv.getUint32(fa + 32 * i + 12, true); const a = dv.getUint16(idx, true), b = dv.getUint16(idx + 2, true); hf.push(i + ':' + (dv.getInt32(vsA + 12 * a + 4, true) + dv.getInt32(vsA + 12 * b + 4, true)) / 2); }
console.log('face heights in order', hf.join(' '), 'vertex0', dv.getInt32(vsA, true), dv.getInt32(vsA + 8, true));
ex.FreeFeatureFileList();
console.log(log.join('\n'));
console.log('ms', Date.now() - t0);
