const fs=require('fs');
const [,, wasmPath, binPath, filesPath]=process.argv;
const opts=process.argv.slice(5);
const nospeech=opts.includes('--nospeech');
const files=JSON.parse(fs.readFileSync(filesPath));
const fmap=new Map(); const order=[];
for(const [k,v] of Object.entries(files)){ fmap.set(k.toLowerCase(),Buffer.from(v)); order.push(k); }
const exp=JSON.parse(fs.readFileSync(binPath+'.json'));
const bin=fs.readFileSync(binPath);
const mod=new WebAssembly.Module(fs.readFileSync(wasmPath));
const memory=new WebAssembly.Memory({initial:6426,maximum:6426});
const table=new WebAssembly.Table({initial:560,element:'anyfunc'});
const SPHI=+require('child_process').execSync(`wasm-tools print ${process.argv[2]} | grep -o '__stack_pointer (;0;) (mut i32) i32.const [0-9]*' | grep -o '[0-9]*$'`).toString().trim(), SPLO=SPHI-4096;
const mem8=()=>new Uint8Array(memory.buffer);
const dv=()=>new DataView(memory.buffer);
function cstr(p){const m=mem8();let e=p;while(m[e])e++;return Buffer.from(m.subarray(p,e)).toString('latin1');}
let curTick=0,curFrame=0; const log=[]; const frameCount=[];
function emit(s){log.push({tick:curTick,frame:curFrame,text:s});}
const handles=new Map(); let nextH=1; const finds=new Map(); let nextF=1;
const stat={reads:0};
function wild(p){return new RegExp('^'+p.toLowerCase().replace(/[.+^${}()|[\]\\]/g,'\\$&').replace(/\*/g,'.*').replace(/\?/g,'.')+'$');}
function setfd(fd,name){const m=mem8();for(let i=0;i<400;i++)m[fd+i]=0;for(let i=0;i<name.length;i++)m[fd+44+i]=name.charCodeAt(i);}
const impl={
 sound:{
  Play:(n,v,h,x,y,z)=>emit(`play ${cstr(n)} ${v} ${h?`${x} ${y} ${z}`:'- - -'}`),
  Loop:(n,v,h,x,y,z)=>emit(`loop ${cstr(n)} ${v} ${h?`${x} ${y} ${z}`:'- - -'}`),
  PlayFile:(n,v)=>emit(`play_file ${cstr(n)} ${v} - - -`),
  StopAll:()=>emit('stop_all - - - - -'), Wav:(n)=>emit('wav '+n+' - - - -'),
  StopStream:()=>emit('stop_stream - - - - -'),
 },
 files:{
  OpenRead:(p)=>{const k=cstr(p).toLowerCase();if(!fmap.has(k))return 0;const h=nextH++;handles.set(h,{b:fmap.get(k),pos:0});return h;},
  Close:(h)=>{handles.delete(h);return 0;},
  Read:(h,buf,n)=>{const f=handles.get(h);if(!f)return -1;const c=Math.min(n,f.b.length-f.pos);mem8().set(f.b.subarray(f.pos,f.pos+c),buf);f.pos+=c;stat.reads++;return c;},
  Length:(h)=>handles.get(h).b.length,
  LengthByName:(p)=>{const k=cstr(p).toLowerCase();return fmap.has(k)?fmap.get(k).length:0;},
  FindFirst:(p,fd,st,rec)=>{const path=cstr(p).toLowerCase();const i=path.lastIndexOf('\\');const dir=path.slice(0,i+1);const re=wild(path.slice(i+1));
     const list=order.filter(k=>{const kl=k.toLowerCase();return kl.startsWith(dir)&&!kl.slice(dir.length).includes('\\')&&re.test(kl.slice(dir.length));}).map(k=>k.slice(dir.length));
     if(!list.length)return -1;const h=nextF++;finds.set(h,{list,i:0});setfd(fd,list[0]);return h;},
  FindNext:(h,fd)=>{const f=finds.get(h);f.i++;if(f.i>=f.list.length)return -1;setfd(fd,f.list[f.i]);return 0;},
  FindClose:(h)=>{finds.delete(h);return 0;},
 }
};
const imports={env:{memory,__indirect_function_table:table}};
for(const im of WebAssembly.Module.imports(mod)){
  if(im.module==='env')continue;
  imports[im.module]=imports[im.module]||{};
  imports[im.module][im.name]=(impl[im.module]&&impl[im.module][im.name])||(()=>0);
}
const inst=new WebAssembly.Instance(mod,imports);
const ex=inst.exports;
if(ex.__fuel_set) ex.__fuel_set(2147483647n);
const SCR=0xF0000, VIEW=0x14100000;
let off=0; const seed=bin.readUInt32LE(0); off=4;
dv().setUint32(SCR,seed,true); dv().setInt32(SCR+4,640,true); dv().setInt32(SCR+8,480,true);

// map (byte 28) is empty only for a menus session (--menus) (spec 4.8)
if(!opts.includes('--menus')) mem8().set(Buffer.from('map\0'),SCR+28);
if(ex.Load(SCR)!==0) throw new Error('load');
let fuelMax=0n;
while(off<bin.length){
  const [frame,tick,steps,me,nin,nev,vlen]=[0,1,2,3,4,5,6].map(i=>bin.readUInt32LE(off+4*i)); off+=28;
  const inp=bin.subarray(off,off+12*nin); off+=12*nin;
  const evs=bin.subarray(off,off+32*nev); off+=32*nev;
  const view=bin.subarray(off,off+vlen); off+=vlen;
  curTick=tick;curFrame=frame;
  const m=mem8();
  if(vlen){ const n=new DataView(view.buffer,view.byteOffset).getUint32(52,true); const un=1144+84*n; m.set(view.subarray(0,un),VIEW);
    const oc=new DataView(view.buffer,view.byteOffset).getUint32(un,true); m.set(view.subarray(un+4,un+4+24*oc),VIEW+3042668); }
  const IN=SCR+64, EV=IN+12*nin+16;
  m.set(inp,IN); m.set(evs,EV);
  const d=dv();
  [frame,tick,steps,nin,IN,nev,EV,vlen?VIEW:0,me].forEach((v,i)=>d.setInt32(SCR+4*i,v,true));
  const before=log.length;
  if(ex.__fuel_set) ex.__fuel_set(2147483647n);
  ex.Frame(SCR);
  if(ex.__fuel_get){const used=2147483647n-ex.__fuel_get(); if(used>fuelMax)fuelMax=used;}
  frameCount[frame]=log.length-before;
}
if(opts.includes('--dump')){for(const l of log)console.log(l.tick,l.frame,l.text);}
// compare
const norm=s=>s.replace(/^(\d+ )?(play_file) \S+ /,(m,t,k)=>(t||'')+'play_file F ');
if(nospeech){for(let i=log.length-1;i>=0;i--)if(log[i].text.startsWith('play_file'))log.splice(i,1);}
const mine=log.map(l=>l.text);
const tot=exp.sc.reduce((a,b)=>a+b,0)+exp.tail;
const expl=exp.exp.slice(0,tot).map(l=>{const sp=l.indexOf(' ');return {tick:+l.slice(0,sp),text:l.slice(sp+1)};});
let bad=0;
if(nospeech){for(let i=expl.length-1;i>=0;i--)if(expl[i].text.startsWith('play_file'))expl.splice(i,1);}
const n=Math.max(mine.length,expl.length);
const rawNorm=s=>s.replace(/^play_file \S+ /,'play_file F ');
const showFiles=opts.includes('--files');
for(let i=0;i<n;i++){
  const a=log[i],b=expl[i];
  const ta=a?(showFiles?a.text:rawNorm(a.text)):'<none>', tb=b?(showFiles?b.text:rawNorm(b.text)):'<none>';
  const tickOk=a&&b&&(a.tick===b.tick||a.tick-1===b.tick||a.tick===b.tick-1);
  if(ta!==tb||!tickOk){ if(bad<8) console.log(`line ${i+2}: mine [${a?a.tick:'-'} ${ta}] expected [${b?b.tick:'-'} ${tb}]`); bad++; }
}
let fbad=0;
for(let f=1;f<=exp.frames&&!nospeech;f++){ if((frameCount[f]||0)!==(exp.sc[f-1]||0)){ if(fbad<5) console.log(`frame ${f}: mine ${frameCount[f]||0} expected ${exp.sc[f-1]}`); fbad++; } }
console.log(`${binPath}: lines ${mine.length}/${expl.length} diffs ${bad}, frame-count diffs ${fbad}, fuelMax ${fuelMax}, reads ${stat.reads}`);
