#!/usr/bin/env python3
# Worst call-chain depth of the shadow stack: the frame sizes of every function summed along the deepest call path.
#   stack_depth.py module.wasm [LIMIT] [-v] [ROOT]     (the arguments may come in any order; LIMIT is the number, ROOT a name part)
#   stack_depth.py --selftest                          (small WAT texts: renamed functions, both manglings, cycles; build.sh runs it)
# The graph holds every direct `call` and every `call_indirect` (an edge to each table entry whose type is the call's type).
# A call cycle is reported and fails the check, unless the function is in ALLOWED_RECURSION below: a self-recursion with a bound
# the source gives, counted as frame * bound. Nothing else is allowed to recurse. A function is named by its demangled path
# (`presentation::b::scan_tree`), so the legacy mangling (`_ZN12presentation1b9scan_tree17h<hash>E`, rustc 1.87.0) and the v0
# mangling (`_RNvNtC<crate hash>_12presentation1b9scan_tree`, rustc 1.99.1) are the same key. An entry the module does not hold is
# only a bound that nothing uses; a name that cannot be demangled never matches (a cycle through it fails). The bound is read from
# the source (src/b.rs, see source_bounds), not typed here: the check fails when the source does not say it.
# The parser skips nothing by the text of a name: imports are the `(import` items, and a line of a function that cannot be placed
# in a function, an unnamed function, a duplicate name, a call to an unknown name or to a number, or an unknown type fails the check.
#
# It also fails, naming the function, when a function that writes `__stack_pointer` has a frame of 0 or a prologue other than
# `global.get; i32.const N; i32.sub` (a dynamic subtraction included), when no function has a frame, when the global is not found by
# that name, and when a call_indirect has a type (numeric or named) that cannot be resolved.
#
# Re-entry (docs/module-abi.md 9.3 "Re-entry", 17): the figure is the chain of one slot call and is NOT summed with a second chain,
# because no import of this module can call a slot of this module while the module is suspended at it. The module's imports are the
# 75 of the five groups display, sound, interface, commands and files (+ env.memory/env.__indirect_function_table); section 17 says
# these are the only calls it can make into the engine, that it has no `services` import (no `Emit`, no `SchedPassDeliver`: the two
# imports 9.3 names as delivering to a module's own inbox), no import of another subsystem's slots and no inbox or outbox; the
# "interface group" 9.3 says can call back is a subsystem's interface (9.2), and presentation's `interface` group is the host's
# InterfaceCalls (Pause, Console, StartMatch, Speed, ... are requests to the driver and the core, logged by the host). Its slots
# Load, Frame, Shutdown are called by the host's driver only, outside the tick, never from another module or from an import
# (presentation-interface.md section 3). `Console` publishes sim events, but no module has a route to a presentation slot.
# Were it ever re-entered, the sum would be (chain to the import) + (chain of the slot) <= 2 * worst, and 2 * 1376 < 3584.
# The mods build is: its slot ClientTest is called from inside the imports of group client (specs/client-lua.md, section 2), so
# that sum is its depth, and its worst chain must stay below 3584 / 2.
import os,re,subprocess,sys,tempfile

# demangled path -> (source file in src/, function, what the bound counts); the bound comes from source_bounds()
ALLOWED_RECURSION={
    'presentation::b::scan_tree': ('b.rs','scan_tree'),
}

class Fail(Exception): pass

def source_bounds(srcdir):
    """bound (most frames of the function on one path) of each ALLOWED_RECURSION entry, read from the source"""
    out={}
    for key,(fname,fn) in ALLOWED_RECURSION.items():
        p=os.path.join(srcdir,fname)
        try: src=open(p).read()
        except OSError as e: raise Fail("cannot read %s for the bound of %s: %s"%(p,key,e))
        m=re.search(r'fn %s\b[^{]*\{(.*?)\n\}'%fn,src,re.S)
        if not m: raise Fail("%s: no function %s"%(p,fn))
        body=m.group(1)
        lim=re.search(r'if depth >= (\d+)\s*\{\s*return',body)
        rec=re.search(r'\b%s\([^;]*\bdepth \+ 1\)'%fn,body)
        if not lim or not rec: raise Fail("%s: %s no longer has `if depth >= N { return }` and a call with `depth + 1`; the bound of %s must be re-derived"%(p,fn,key))
        out[key]=int(lim.group(1))+1      # depth 0..N is N+1 frames
    return out

def demangle(name):
    """path components of a legacy (_ZN..E) or v0 (_R...) Rust symbol, or None when it is not a plain path"""
    s=name.lstrip('$')
    try:
        if s.startswith('_ZN'):
            i=3; parts=[]
            while i<len(s) and s[i].isdigit():
                j=i
                while s[j].isdigit(): j+=1
                n=int(s[i:j]); parts.append(s[j:j+n]); i=j+n
            if i>=len(s) or s[i]!='E' or not parts: return None
            if re.fullmatch(r'h[0-9a-f]{16}',parts[-1]): parts.pop()
            return parts
        if s.startswith('_R'):
            pos=[2]
            while s[pos[0]].isdigit(): pos[0]+=1
            def ident():
                i=pos[0]
                if s[i]=='s':
                    while s[i]!='_': i+=1
                    i+=1
                if s[i]=='u': i+=1
                j=i
                while s[j].isdigit(): j+=1
                n=int(s[i:j])
                if s[j]=='_': j+=1
                pos[0]=j+n
                return s[j:j+n]
            def path():
                c=s[pos[0]]
                if c=='C': pos[0]+=1; return [ident()]
                if c=='N': pos[0]+=2; p=path(); return p+[ident()]
                raise ValueError(c)
            return path()
    except (ValueError,IndexError): return None
    return None

def analyze(txt,bounds):
    """-> dict(worst, chain, funcs, ind, table, allowed, bad, depth); raises Fail"""
    types={}; funcs={}; imports=set(); table=[]; cur=None; multi=False   # multi: inside a custom section or data item
    lines=txt.split('\n')
    def resolve(ref,n,f):
        if ref not in types: raise Fail("line %d: %s has a type %s that cannot be resolved"%(n+1,f,ref))
        return types[ref]
    for n,line in enumerate(lines):
        if not line.strip(): continue
        if line.startswith('(') or line.startswith(')'): cur=None; continue          # the module's own lines
        item=re.match(r'  \((\S+)',line)
        if item:
            kind=item.group(1); cur=None; multi=kind.startswith('@') or kind=='data'
            if kind=='import': imports.add(re.sub(r'.*\(func (\$\S+).*',r'\1',line) if '(func $' in line else None)
            elif kind=='func':
                m=re.match(r'  \(func (\$[^\s)]+)',line)
                if not m: raise Fail("line %d: a function with no name: %s"%(n+1,line.strip()[:80]))
                cur=m.group(1)
                if cur in funcs: raise Fail("line %d: function %s twice"%(n+1,cur))
                funcs[cur]={'fr':0,'calls':set(),'ind':[],'ty':None,'sets':False,'rz':[],'body':[]}
                t=re.search(r'\(type (\S+?)\)',line)
                if t: funcs[cur]['ty']=resolve(t.group(1),n,cur)
            elif kind=='type':
                m=re.match(r'  \(type (?:(\$\S+) )?\(;(\d+);\) (\(func.*\))\)\s*$',line)
                if m:
                    types[m.group(2)]=m.group(3)
                    if m.group(1): types[m.group(1)]=m.group(3)
            elif kind=='elem':
                m=re.match(r'  \(elem .*?func (.*)\)\s*$',line)
                if m: table+=re.findall(r'\$\S+?(?=\s|\)|$)',m.group(1))
            continue
        if cur is None:
            if multi: continue
            if line.startswith('    '): raise Fail("line %d: a line outside any function: %s"%(n+1,line.strip()[:80]))
            raise Fail("line %d: cannot place: %s"%(n+1,line.strip()[:80]))
        d=funcs[cur]
        d['body'].append(line.strip())
        m=re.search(r'\b(?:return_)?call (\S+)',line)
        if m:
            if not m.group(1).startswith('$'): raise Fail("line %d: call by number in %s"%(n+1,cur))
            d['calls'].add(m.group(1))
        if re.search(r'\bcall_indirect\b',line):
            m=re.search(r'\(type (\S+?)\)',line)
            if not m: raise Fail("line %d: call_indirect with no type in %s"%(n+1,cur))
            d['ind'].append(resolve(m.group(1),n,cur))
        if 'global.set $__stack_pointer' in line: d['sets']=True
        if 'global.get $__stack_pointer' in line:
            # the one prologue shape read: get, i32.const N (N > 0), i32.sub (a tee or set may follow); anything else is a failure
            mm=re.fullmatch(r'\s*i32\.const (\d+)\s*',lines[n+1]) if n+1<len(lines) else None
            if mm and n+2<len(lines) and lines[n+2].strip()=='i32.sub' and int(mm.group(1))>0:
                d['fr']=max(d['fr'],int(mm.group(1)))
                continue
            # the other shape read: `local.set N` (a red-zone leaf copies the stack pointer to a local), checked once the function is complete
            ms=re.fullmatch(r'\s*local\.set (\S+)\s*',lines[n+1]) if n+1<len(lines) else None
            if not ms: raise Fail("%s reads __stack_pointer in a shape the tool cannot read as a frame (line %d; expected get, i32.const N>0, i32.sub, or get, local.set N)"%(cur,n+1))
            d['rz'].append((n+1,ms.group(1)))
    for f,d in funcs.items():
        if not d['rz']: continue
        # red zone (a self-update `local.get 0; i32.const N; i32.sub; local.tee 0` adds nothing to a local's offset): no write of __stack_pointer; the frame is the largest constant subtracted from the local or from a local derived from it
        if d['sets']: raise Fail("%s reads __stack_pointer into a local and also writes it: a shape the tool cannot read as a frame (line %d)"%(f,d['rz'][0][0]))
        off={loc:0 for _,loc in d['rz']}; b=d['body']
        for _ in range(16):
            ch=False
            for i in range(len(b)):
                m1=re.fullmatch(r'local\.get (\S+)',b[i])
                if not m1 or m1.group(1) not in off: continue
                a=off[m1.group(1)]; k=0
                if i+2<len(b) and re.fullmatch(r'i32\.const (\d+)',b[i+1]) and b[i+2]=='i32.sub':
                    k=int(b[i+1].split()[1]); j=i+3
                    if k>0: d['fr']=max(d['fr'],a+k)
                else: j=i+1
                m2=re.fullmatch(r'local\.(?:tee|set) (\S+)',b[j]) if j<len(b) else None
                if m2 and m2.group(1)!=m1.group(1) and off.get(m2.group(1),-1)<a+k: off[m2.group(1)]=a+k; ch=True
            if not ch: break
        else: raise Fail("%s: the locals derived from __stack_pointer do not settle (a subtraction in a loop); the tool cannot read the frame"%f)
        if d['fr']==0: raise Fail("%s reads __stack_pointer into a local and subtracts no constant from it or its copies: a shape the tool cannot read as a frame (line %d)"%(f,d['rz'][0][0]))
        if d['calls'] or d['ind']: raise Fail("%s uses the red zone (frame %d, no prologue) and has a call: the callee would overwrite its frame"%(f,d['fr']))
    if not re.search(r'\(global \$__stack_pointer\b',txt): raise Fail("no global named $__stack_pointer: the frames cannot be read")
    for f,d in funcs.items():
        if d['sets'] and d['fr']==0: raise Fail("%s writes __stack_pointer but has no frame the tool can read (0 or no prologue)"%f)
    if not any(d['fr'] for d in funcs.values()): raise Fail("no function has a frame: the depth would be 0")
    for f,d in funcs.items():
        for c in d['calls']:
            if c not in funcs and c not in imports: raise Fail("%s calls %s, which is neither a function nor an import"%(f,c))
    by_type={}
    for t in table:
        if t in funcs: by_type.setdefault(funcs[t]['ty'],[]).append(t)
    n_ind=0
    for f,d in funcs.items():
        for ty in d['ind']:
            n_ind+=1
            d['calls'].update(by_type.get(ty,[]))
    # the bound of a function: its demangled path is in the allow-list (an entry with no function in the module is not used)
    bound={}
    for f in funcs:
        p=demangle(f)
        if p and '::'.join(p) in bounds: bound[f]=bounds['::'.join(p)]
    # the cycles: strongly connected components of more than one function, or a function that calls itself
    sys.setrecursionlimit(100000)
    index={};low={};onst=set();st=[];sccs=[];cnt=[0]
    def tarjan(v):
        index[v]=low[v]=cnt[0]; cnt[0]+=1; st.append(v); onst.add(v)
        for w in funcs[v]['calls']:
            if w not in funcs: continue
            if w not in index:
                tarjan(w); low[v]=min(low[v],low[w])
            elif w in onst: low[v]=min(low[v],index[w])
        if low[v]==index[v]:
            comp=[]
            while True:
                w=st.pop(); onst.discard(w); comp.append(w)
                if w==v: break
            if len(comp)>1 or v in funcs[v]['calls']: sccs.append(comp)
    for f in funcs:
        if f not in index: tarjan(f)
    bad=[]; allowed=[]
    for comp in sccs:
        if len(comp)==1 and comp[0] in bound: allowed.append(comp[0])
        else: bad.append(comp)
    memo={}
    def depth(f,path=()):
        # (frames summed, chain); a function with an allowed bound counts its frame bound times
        if f in memo: return memo[f]
        if f in path or f not in funcs: return (0,[f])
        best=(0,[])
        for c in funcs[f]['calls']:
            if c==f: continue
            dd=depth(c,path+(f,))
            if dd[0]>best[0]: best=dd
        r=(funcs[f]['fr']*(bound[f] if f in allowed else 1)+best[0],[f]+best[1])
        if not any(f in c for c in bad): memo[f]=r   # a result that crossed a cut cycle may depend on the path
        return r
    res=sorted(((depth(f)[0],f) for f in funcs),reverse=True)
    return dict(funcs=funcs,table=table,n_ind=n_ind,bound=bound,allowed=allowed,bad=bad,depth=depth,worst=res[0][0] if res else 0,top=res[0][1] if res else None)

def short(f): return re.sub(r'17h[0-9a-f]{16}E?$','',f)

def selftest():
    """a few small modules, checked through wasm-tools like a real one"""
    def wat(fs,extra=''):
        out='(module\n (import "env" "ext" (func $ext))\n (global $__stack_pointer (mut i32) (i32.const 4096))\n'+extra
        for name,fr,calls in fs:
            out+=' (func $%s\n'%name
            if fr: out+='  global.get $__stack_pointer\n  i32.const %d\n  i32.sub\n  global.set $__stack_pointer\n'%fr
            for c in calls: out+='  call $%s\n'%c
            out+=' )\n'
        return out+')\n'
    def run(w,bounds):
        with tempfile.TemporaryDirectory(prefix='sdtest') as d:
            with open(d+'/t.wat','w') as fh: fh.write(w)
            subprocess.check_call([os.environ.get('WASM_TOOLS','wasm-tools'),'parse',d+'/t.wat','-o',d+'/t.wasm'])
            return analyze(subprocess.check_output([os.environ.get('WASM_TOOLS','wasm-tools'),'print',d+'/t.wasm']).decode(),bounds)
    ok=[]
    def check(what,cond):
        ok.append(cond); print("selftest %-62s %s"%(what,'ok' if cond else 'FAILED'))
    L='_ZN12presentation1b9scan_tree17h0123456789abcdefE'; V='_RNvNtCsa89RXQMgRTb_12presentation1b9scan_tree'
    check('demangle legacy',demangle('$'+L)==['presentation','b','scan_tree'])
    check('demangle v0',demangle('$'+V)==['presentation','b','scan_tree'])
    check('demangle other crate',demangle('_ZN5other1b9scan_tree17h0123456789abcdefE')==['other','b','scan_tree'])
    base=[('root',32,['mid']),('mid',64,['leaf']),('leaf',16,['ext'])]
    r=run(wat(base),{}); check('chain 32+64+16',r['worst']==112 and not r['bad'])
    for nm in ('reimport','import','mid_import_table','Import'):
        r=run(wat([('root',32,[nm]),(nm,64,['leaf']),('leaf',16,['ext'])]),{})
        check('function named %r keeps the figure'%nm,r['worst']==112 and len(r['funcs'])==3)
    b={'presentation::b::scan_tree':9}
    for tag,nm in (('legacy',L),('v0',V)):
        r=run(wat([('root',16,[nm]),(nm,32,[nm,'ext'])]),b)
        check('bounded recursion, %s name'%tag,r['worst']==16+32*9 and not r['bad'])
    r=run(wat([('root',16,['x']),('x',32,['x'])]),b); check('a cycle not on the list fails',len(r['bad'])==1)
    nm='_ZN5other1b9scan_tree17h0123456789abcdefE'
    r=run(wat([('root',16,[nm]),(nm,32,[nm])]),b); check('same name in another crate fails',len(r['bad'])==1)
    r=run(wat([('root',16,['a']),('a',32,['bb']),('bb',32,['a'])]),b); check('a cycle of two fails',len(r['bad'])==1)
    r=run(wat(base),b); check('allow-list entry the module lacks is not an error',r['worst']==112 and not r['bad'])
    for what,txt in (('a line outside a function',"(module\n  (global $g i32)\n    local.get 0\n)\n"),
                     ('an unnamed function',"(module\n  (func (;0;) (type 0)\n  )\n)\n"),
                     ('a call by number',"(module\n  (func $a (;0;) (type 0)\n    call 3\n  )\n)\n")):
        try: analyze(txt,{}); check(what+' fails',False)
        except Fail: check(what+' fails',True)
    def fails(what,w,word=None,raw=False):
        try: (analyze(w,{}) if raw else run(w,{})); check(what+' fails',False)
        except Fail as e: check(what+' fails',word is None or word in str(e))
    pro='  global.get $__stack_pointer\n'
    def one(body,glob=' (global $__stack_pointer (mut i32) (i32.const 4096))\n',extra=''):
        return '(module\n'+glob+extra+' (func $good\n'+pro+'  i32.const 16\n  i32.sub\n  global.set $__stack_pointer\n )\n (func $victim\n'+body+' )\n)\n'
    fails('a prologue with a tee between const and sub',one(pro+'  i32.const 96\n  local.tee 0\n  i32.sub\n  global.set $__stack_pointer\n').replace('(func $victim','(func $victim (local i32)'),'victim')
    fails('a dynamic subtraction',one(pro+'  local.get 0\n  i32.sub\n  global.set $__stack_pointer\n').replace('(func $victim','(func $victim (param i32)'),'victim')
    fails('a frame of 0',one(pro+'  i32.const 0\n  i32.sub\n  global.set $__stack_pointer\n'),'victim')
    fails('a write with no prologue',one('  i32.const 5\n  global.set $__stack_pointer\n'),'victim')
    fails('a module with no frame','(module\n (global $__stack_pointer (mut i32) (i32.const 4096))\n (func $a)\n (func $b)\n)\n','no function has a frame')
    fails('a stack pointer under another name',one(pro+'  i32.const 16\n  i32.sub\n  global.set $__stack_pointer\n').replace('$__stack_pointer','$sp'),'__stack_pointer')
    def rz(body,loc=' (local i32)\n'): return '(module\n (import "env" "ext" (func $ext))\n (global $__stack_pointer (mut i32) (i32.const 4096))\n (func $good\n'+pro+'  i32.const 16\n  i32.sub\n  global.set $__stack_pointer\n )\n (func $leaf'+loc+pro+'  local.set 0\n'+body+' )\n)\n'
    copy='  local.get 0\n  i32.const 112\n  i32.sub\n  local.tee 0\n  i32.const 8\n  i32.add\n  i32.const 0\n  i32.const 104\n  memory.copy\n  local.get 0\n  i32.const 8\n  i32.add\n  i32.const 0\n  i32.const 104\n  memory.copy\n'
    r=run(rz(copy),{}); check('a red-zone leaf has its frame (112)',r['worst']==112 and r['funcs']['$leaf']['fr']==112)
    r=run(rz('  local.get 0\n  local.set 1\n  local.get 1\n  i32.const 16\n  i32.sub\n  local.set 2\n  local.get 2\n  i32.const 48\n  i32.sub\n  drop\n',' (local i32 i32 i32)\n'),{}); check('a red-zone leaf through a copy: largest total (64)',r['funcs']['$leaf']['fr']==64)
    fails('a red-zone function that calls',rz(copy+'  call $ext\n'),'leaf')
    fails('a red-zone function that calls indirectly',rz(copy+'  i32.const 0\n  call_indirect\n').replace('(global','(table 1 funcref)\n (global',1),'leaf')
    fails('a read into a local with no subtraction',rz('  local.get 0\n  i32.load\n  drop\n'),'leaf')
    fails('an unreadable read (the value dropped)',rz('').replace(pro+'  local.set 0\n',pro+'  drop\n'),'leaf')
    cyc=' (type $t (func))\n (table 2 funcref)\n (elem (i32.const 0) func $a $b)\n'
    def ci(ty): return ' (func $a (type $t)\n'+pro+'  i32.const 16\n  i32.sub\n  global.set $__stack_pointer\n  i32.const 1\n  call_indirect (type %s)\n )\n (func $b (type $t)\n  i32.const 0\n  call_indirect (type %s)\n )\n'%(ty,ty)
    for tag,ty in (('named','$t'),('numeric','0')):
        r=run('(module\n (global $__stack_pointer (mut i32) (i32.const 4096))\n'+cyc+ci(ty)+')\n',{})
        check('a cycle through call_indirect (%s type) is found'%tag,len(r['bad'])==1 and r['n_ind']==2)
    base_txt="(module\n  (type (;0;) (func))\n  (global $__stack_pointer (;0;) (mut i32) i32.const 4096)\n"
    fails('a call_indirect with a numeric type not defined',base_txt+"  (func $a (;0;) (type 0)\n    call_indirect (type 7)\n  )\n)\n",'cannot be resolved',raw=True)
    fails('a call_indirect with a named type not defined',base_txt+"  (func $a (;0;) (type 0)\n    call_indirect (type $nope)\n  )\n)\n",'cannot be resolved',raw=True)
    fails('a call_indirect with no type',base_txt+"  (func $a (;0;) (type 0)\n    call_indirect\n  )\n)\n",'no type',raw=True)
    if not all(ok): sys.exit("selftest failed")

def main():
    args=sys.argv[1:]
    if '--selftest' in args: return selftest()
    verbose='-v' in args
    rest=[a for a in args if a!='-v']
    if not rest: sys.exit("usage: stack_depth.py module.wasm [LIMIT] [-v] [ROOT] | --selftest")
    path=rest[0]; limit=None; roots=[]
    for a in rest[1:]:
        if re.fullmatch(r'\d+',a) and limit is None: limit=int(a)
        else: roots.append(a)
    txt=subprocess.check_output([os.environ.get('WASM_TOOLS','wasm-tools'),'print',path]).decode()
    try:
        bounds=source_bounds(os.path.join(os.path.dirname(os.path.abspath(__file__)),'..','src'))
        R=analyze(txt,bounds)
    except Fail as e: sys.exit("stack_depth: "+str(e))
    funcs=R['funcs']; allowed=R['allowed']; bound=R['bound']; bad=R['bad']; depth=R['depth']; worst=R['worst']
    if roots:
        cand=[f for f in funcs if roots[0] in f]
        if not cand: sys.exit("no function matches %s"%roots[0])
        chain=max((depth(f) for f in cand),key=lambda d:d[0])
        print('chain of',roots[0],chain[0],file=sys.stderr); chain=chain[1]
    else: chain=depth(R['top'])[1]
    if verbose:
        for f in chain:
            k=bound[f] if f in allowed else None
            print("%5d %s%s"%(funcs[f]['fr'] if f in funcs else 0,short(f),' x%d'%k if k else ''),file=sys.stderr)
    print("%d functions, %d call_indirect sites, %d table entries"%(len(funcs),R['n_ind'],len(R['table'])),file=sys.stderr)
    for f in allowed:
        print("bounded recursion: %s x%d (%s, from src/%s)"%('::'.join(demangle(f)),bound[f],'if depth >= %d return'%(bound[f]-1),ALLOWED_RECURSION['::'.join(demangle(f))][0]),file=sys.stderr)
    for comp in bad:
        print("CALL CYCLE of %d function(s), no bound: %s%s"%(len(comp),', '.join(short(c) for c in comp[:6]),' ...' if len(comp)>6 else ''),file=sys.stderr)
    print("worst stack depth",worst)
    if bad: sys.exit("%d call cycle(s) without a bound; the depth above does not count them"%len(bad))
    if limit is not None and worst>limit:
        sys.exit("stack deeper than %s"%limit)

if __name__=='__main__': main()
