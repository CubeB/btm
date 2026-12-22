import sys, re
sys.path.insert(0,'/data/tools')
import displaylog as dl
pre=sys.argv[1]; scen=sys.argv[2]; frames_wanted=[int(x) for x in sys.argv[3:]]
text=open(pre+'.display.txt').read()
frames={}; cur=None
for l in text.split('\n'):
    if l.startswith('frame '):
        cur=int(l.split()[1]); frames[cur]=[l]
    elif cur is not None and l and not l.startswith('picture '):
        frames[cur].append(l)
REAL_PAL='dfd25ad73b99a38e'
import os
def PALF(f):
    if os.environ.get('SCEN')=='end':
        return '8421ae126c7ced25' if f<3 else (REAL_PAL if f<=272 else ('28d82e7e3b99a38e' if f<=332 else ('1931539588da8b6f' if f<=423 else REAL_PAL)))
    return '8421ae126c7ced25' if f<3 else (REAL_PAL if f<=272 else '28d82e7e3b99a38e')
HASH=('8effc523437128c2','33a8fc8b4d4e91d2')
def patch(l):
    if l.startswith('frame '):
        p=l.split(' '); f=int(p[1]); p[4]=PALF(f); return ' '.join(p)
    if l.startswith('line '):
        p=l.split(' ')
        if p[-1]=='201': p[-1]='2'
        elif p[-1]=='90': p[-1]='0'
        return ' '.join(p)
    if l.startswith('fill ') and l.split(' ')[1].startswith('SELMAP') and l.endswith(' 238'):
        return l[:-3]+'85'
    l=re.sub(r'(@bitmaps\\FrontendX.PCX:640x480:)[0-9a-f]{16}', r'\g<1>21d912604037bad6', l)
    l=re.sub(r'(@bitmaps\\singlebg.PCX:640x480:)[0-9a-f]{16}', r'\g<1>eb879bc57f8f1697', l)
    l=re.sub(r'(@bitmaps\\[Oo]utcome0.PCX:640x480:)[0-9a-f]{16}', r'\g<1>d66d6cfba2c99de6', l)
    t,o=HASH
    l=re.sub(r'(@RADARPIC:252x252:|@TEMP%20RADAR%20PIC:252x252:)[0-9a-f]{16}', r'\g<1>'+t, l)
    l=re.sub(r'(@RADARPIC:125x125:)[0-9a-f]{16}', r'\g<1>'+o, l)
    return l
def dig(f):
    global CNT172
    CNT172=0
    global HASH
    HASH=('8effc523437128c2','33a8fc8b4d4e91d2') if f<172 else (('459a07658ec912d9','33a8fc8b4d4e91d2') if f==172 else ('459a07658ec912d9','8e779bc73dbf608c'))
    t='bt-display 1.2\n'+'\n'.join(patch(l) for l in frames[f])+'\n'
    return dl.digest_text(t).strip().split('\n')[-1]
st={}
for l in open('/data/reference/display/%s.txt'%scen):
    p=l.split()
    if p and p[0].isdigit(): st[int(p[0])]=p
for f in frames_wanted:
    d=dig(f).split()
    s=st[f]
    print(f,'mine',d[2:],'stored',s[2:],'EQUAL' if d[2:]==s[2:] else 'differs')
