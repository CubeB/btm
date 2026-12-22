import json
named=['ADDBUILD','SUBBUILD','OPTIONS','PANEL','EXIT','MessageArrived','TREEBURN','Victory Condition','BGM','IMMEDIATEORDERS','SELECTSQUAD','SMALLBUTTON','SelectMultipleUnits','SKIRMISH','OKTOBUILD','CREATESQUAD','BIGBUTTON']
extra=['SPECIALORDERS','NOTOKTOBUILD','SETMOVEORDERS','SETFIREORDERS','ORDERSBUTTON','BUILDBUTTON','NEXTBUILDMENU','PREVIOUS','BIGBUTTON2','SMLBUTTON','CANCEL','MAPINFO']
names=named+extra
while len(names)<42: names.append('FILLERN%d'%len(names))
names=names[:42]
files={}
t=''
for n in names:
    t+='// c\n[%s]\n{\n\tsound=%s_f;\n\tvolume=1;\n}\n'%(n,n.lower().replace(' ','_'))
files['gamedata\\allsound.tdf']=t
spec="42 bombrel, 43 xplomed2, 46 rocklit3, 47 xplosml2, 48 torpedo1, 49 xplodep2, 51 torpedo2, 52 xplodep3, 53 armsml2, 54 lasrhit1, 55 armsml3, 57 lasrfir1, 58 lasrhit2, 59 disigun1, 60 xplomas2, 63 xplosml3, 65 lashit, 67 xplonuk3, 68 lasrlit1, 69 Rockhvy1, 70 xplomed4, 72 misicbm1, 73 rockhvy2, 75 canlite3, 76 cannon1, 77 xplomed3, 78 rocklit1, 79 xplomed1, 80 xplolrg4, 82 xplolrg3, 83 xplonuk4, 84 Lasrmas2, 85 cannhvy5, 86 lasrfir3, 87 lasrfast, 88 lasrlit3, 89 cannon2, 90 cannon3, 92 cannhvy1, 93 splshbig, 99 exmine1, 100 xplosml4"
m={}
for p in spec.split(', '):
    i,n=p.split(); m[int(i)]=n
t=''
for i in range(42,101):
    t+='[W%d]\n{\n\tsoundstart=%s;\n\tdamage { default=1; }\n}\n'%(i,m.get(i,'wfill%d'%i))
files['weapons\\w1.tdf']=t
kinds=["select","underattack","activate","deactivate","ok","arrived","cant","unitcomplete","build","repair","working","load","unload","cloak","uncloak","capture","count5","count4","count3","count2","count1","count0","canceldestruct"]
N=400
t=''
for d in range(1,N+1):
    t+='[CAT%d]\n{\n'%d
    for k in kinds: t+='\t%s=%s_%d;\n\t%stext=x;\n'%(k,k,d,k)
    t+='}\n'
files['gamedata\\sound.tdf']=t
for d in range(1,N+1):
    files['units\\u%03d.fbi'%d]='[UNITINFO]\n{\n\tName=U%d;\n\tBuilder=1;\n\tSoundCategory=CAT%d;\n}\n'%(d,d)
json.dump(files,open('files.json','w'))
