import re,sys
rows=[]
for l in open(sys.argv[1]):
    l=l.strip().replace('"" (Ready)','""')
    m=re.match(r'\| (\d+) \| "(.*?)" \| "(.*?)" \| 0x([0-9a-f]+) \| \[(\d+)\] \| (\d+) \| (\d+) \|$',l)
    if m: rows.append(m.groups())
assert len(rows)==68 and [int(r[0]) for r in rows]==list(range(68))
out="//! The order type table of the spec's section 3: (value, name, flags, notify word, drawMask, markerAnim).\n\npub static TABLE: [(&[u8], &[u8], u32, u32, u32, u32); 68] = [\n"
for k,n,v,f,j,dm,ma in rows:
    out+='    (b"%s\\0", b"%s\\0", 0x%s, %d, %s, %s),\n'%(v,n,f,int(j)+1,dm,ma)
out+="];\n"
open(sys.argv[2],'w').write(out)
