# Written from a14-t07-format.md + a14-economy.md only. Cn = a choice I had to make.
import re, sys
from fractions import Fraction
from math import floor

NUM = re.compile(r'(0|[1-9][0-9]{0,17})\Z')
NAME = re.compile(r'[A-Za-z0-9_-]{1,32}\Z')
PROF = ['unit','max','pool','batch','sample','alpha','beta','weight','minimum','price']
# C6: "words of this document" = input line kinds only
WORDS = {'orvion-economy','profile','launch','class','receipt','objection','stake','synced','years',
 'quota','state','accrued','charge','collect','collected','returned','seize','close','validator','worker','share','burned'}

class Refuse(Exception):
    def __init__(s, line, code, word): s.a=(line,code,word if word in WORDS or word=='end' else '?')

def num(f):
    if not NUM.match(f): raise KeyError
    return int(f)
def name(f):
    if not NAME.match(f): raise KeyError
    return f
def frac(f):
    p=f.split('/')
    if len(p)!=2: raise KeyError
    return (num(p[0]),num(p[1]))
def lst(f):
    if f=='-': return []
    l=[num(x) for x in f.split(',')]
    if any(a>=b for a,b in zip(l,l[1:])): raise KeyError  # C8: unsorted/dup list = FORM
    return l
def s0(f): return f if f=='launch' else num(f)

SPEC={'launch':[],'class':[name,num],'receipt':[name,name,num,lst,lst],'objection':[name,name,name,num,num],
 'stake':[name,num,name],'synced':[name],'years':[s0,num],'quota':[s0,num,num],'accrued':[name,num,num],
 'charge':[name,num,num],'collect':[name],'collected':[name],'returned':[name],'seize':[num],
 'close':[num,num,num],'validator':[name,num],'worker':[name,num],'share':[num,num,num],'burned':[num,num]}

def parse(f):
    w=f[0]
    if w=='orvion-economy':
        if f!=['orvion-economy','1']: raise KeyError  # C12 other version = FORM
        return []
    if w=='profile':
        if len(f)!=3 or f[1] not in PROF: raise KeyError
        return [f[1], (frac if f[1] in ('alpha','beta') else num)(f[2])]
    if w=='state':
        if f==['state','launch']: return ['launch']
        if len(f)!=10: raise KeyError
        return [num(x) for x in f[1:]]
    sp=SPEC[w]
    if len(f)-1!=len(sp): raise KeyError
    return [g(x) for g,x in zip(sp,f[1:])]

def read(data):
    lines=data.split(b'\n')
    lf = lines[-1]==b''
    if lf: lines.pop()
    P={}; MAX=None
    head=False; sec='pre'; lrank=0; has_launch=False
    classes={}; recs={}; acc=set(); vk=set(); wk=set(); wsum=0; C=0; inclose=None
    items=[]
    for i,raw in enumerate(lines,1):
        word=raw.split(b' ')[0].decode('latin1')
        def no(code): raise Refuse(i,code,word)
        if any(b>127 for b in raw): no('FORM')
        if not lf and i==len(lines): no('FORM')
        if raw==b'' or raw.startswith(b'#'): continue
        f=raw.decode().split(' ')
        try: a=parse(f)
        except KeyError: no('FORM')
        w=f[0]
        # ORDER
        if not head:
            if w!='orvion-economy': no('ORDER')
            head=True; continue
        if len(P)<10:
            if w!='profile' or a[0]!=PROF[len(P)]: no('ORDER')
        elif w in ('orvion-economy','profile'): no('ORDER')
        elif w=='launch':
            if sec!='pre': no('ORDER')
            sec='launch'; has_launch=True
        elif w in ('class','receipt','objection','stake','synced'):
            r=['class','receipt','objection','stake','synced'].index(w)
            if sec!='launch' or r<lrank: no('ORDER')
            lrank=r
        elif w in ('years','quota','share','burned'):
            if sec in ('state',): no('ORDER')
            sec='mid'
        elif w=='state':
            if sec=='state': no('ORDER')
            sec='state'; sub='accrued'
        elif w=='accrued':
            if sec!='state' or sub!='accrued': no('ORDER')   # C11: also after "state launch"
        elif w in ('charge','collect','collected','returned','seize','close'):
            if sec!='state': no('ORDER')
            sub='event'; inclose=None
        elif w=='validator':
            if sec!='state' or inclose!='v': no('ORDER')
        elif w=='worker':
            if sec!='state' or inclose not in ('v','w'): no('ORDER')
            inclose='w'
        # RANGE
        def chk(*ns):
            for n in ns:
                if n>MAX: no('RANGE')
        def pos(n):
            if n==0: no('RANGE')
        if w=='profile':
            k,v=a
            if k=='unit': pos(v)
            elif k=='max': pos(v); MAX=v
            elif k in ('alpha','beta'):
                chk(*v); pos(v[1])
                if v[0]>v[1]: no('RANGE')
            else:
                chk(v)
                if k in ('batch','sample','weight'): pos(v)
                if k=='sample' and v>P['batch']: no('RANGE')
                if k=='minimum' and v<P['weight']: no('RANGE')
            P[k]=v; continue
        if w=='class': chk(a[1]); pos(a[1])
        elif w=='receipt':
            chk(a[2],*a[3],*a[4]); pos(a[2])
            for u in a[3]+a[4]:
                if u==0 or u>P['batch']: no('RANGE')
            if len(a[3])!=P['sample']: no('RANGE')
        elif w=='objection':
            chk(a[3],a[4]); pos(a[3]); pos(a[4])
            if a[4]>P['batch']: no('RANGE')
        elif w=='stake': chk(a[1])
        elif w=='years':
            if a[0]!='launch': chk(a[0])
            chk(a[1])
        elif w=='quota':
            if a[0]!='launch': chk(a[0])
            chk(a[1],a[2])
            d,e=a[1],a[2]
            if d==0 or e==0 or d>7300 or e>7300 or e<d or (d-1)//365!=(e-1)//365: no('RANGE')
        elif w=='state':
            if a!=['launch']: chk(*a)
        elif w in ('accrued','charge'): chk(a[1],a[2])
        elif w=='seize': chk(a[0])
        elif w=='close': chk(*a)
        elif w=='validator': chk(a[1]); pos(a[1])
        elif w=='worker':
            chk(a[1]); pos(a[1])
            wsum+=a[1]
            if wsum>C: no('RANGE')
        elif w=='share': chk(*a)
        elif w=='burned':
            chk(*a)
            if a[1]>a[0]: no('RANGE')
        # REPEAT
        if w=='class':
            if a[0] in classes: no('REPEAT')
        elif w=='receipt':
            key=(a[0],a[1],a[2])
            if key in recs and recs[key]!=a[3]: no('REPEAT')
        elif w=='accrued':
            if a[0] in acc: no('REPEAT')
            acc.add(a[0])
        elif w=='validator':
            if a[0] in vk: no('REPEAT')
            vk.add(a[0])
        elif w=='worker':
            if a[0] in wk: no('REPEAT')
            wk.add(a[0])
        # REFERENCE
        if w=='class': classes[a[0]]=a[1]
        elif w=='receipt':
            if a[1] not in classes: no('REFERENCE')
            recs.setdefault((a[0],a[1],a[2]),a[3])
        elif w=='objection':
            if a[0]==a[1] or (a[1],a[2],a[3]) not in recs: no('REFERENCE')
        elif w in ('years','quota','state'):
            if a[0]=='launch' and not has_launch: no('REFERENCE')
        elif w in ('collect','collected','returned'):
            if a[0]=='registry': no('REFERENCE')
        elif w=='close':
            inclose='v'; vk=set(); wk=set(); wsum=0; C=a[2]
        items.append((i,w,a))
    if not head or len(P)<10: raise Refuse(len(lines)+1,'ORDER','end')  # C4
    return P,items

def rate(t): return max(Fraction(1,100), Fraction(5,100)*Fraction(85,100)**(t-1))

def calc(P,items):
    M=P['max']; out=[]; L=None
    def no(i,code,w): raise Refuse(i,code,w)
    n=len(items); idx=0
    while idx<n:
        i,w,a=items[idx]; idx+=1
        if w=='launch':
            classes={}; batches={}; order=[]; wrong={}; samp={}; objs=[]; stakes={}; synced=set()
            while idx<n and items[idx][1] in ('class','receipt','objection','stake','synced'):
                _,k,b=items[idx]; idx+=1
                if k=='class': classes[b[0]]=b[1]
                elif k=='receipt':
                    key=(b[0],b[1],b[2])
                    if key not in samp: samp[key]=b[3]; wrong[key]=set(b[4]); batches.setdefault(b[0],[]).append(key)
                elif k=='objection': objs.append(b)
                elif k=='stake': stakes.setdefault(b[0],(b[1],b[2]))
                else: synced.add(b[0])
            zero={k for k,l in batches.items() if any(wrong[x]&set(samp[x]) for x in l)}
            alive={k for k in batches if k not in zero}
            used={}; lost={}
            for who,key,cl,no_,u in objs:
                if who not in alive: continue
                used[who]=used.get(who,0)+1
                if used[who]>len(batches[who]): continue
                if u in wrong[(key,cl,no_)]: zero.add(key)
                else: lost[who]=lost.get(who,0)+1
            pts={}
            for k,l in batches.items():
                keep=l[:len(l)-lost.get(k,0)]
                pts[k]=0 if k in zero else sum(classes[x[1]]*P['batch'] for x in keep)
            B=sum(pts.values())
            if B>M: no(i,'OVERFLOW','launch')   # C13
            for k in sorted(pts): out.append(f'points {k} {pts[k]}')
            if B==0: out.append('launch none'); L={'none':True}; continue
            pay={k:P['pool']*v//B for k,v in pts.items()}
            for k in sorted(pay): out.append(f'payout {k} {pay[k]}')
            S0=sum(pay.values()); out.append(f'supply {S0} rest {P["pool"]-S0}')
            unit=P['unit']
            cand={k:(amt,op) for k,(amt,op) in stakes.items() if amt<=pay.get(k,0) and amt>=P['minimum']*unit and k in synced}
            wt={k:amt//(P['weight']*unit) for k,(amt,op) in cand.items()}
            W=sum(wt.values()); ops={}
            for k,(amt,op) in cand.items(): ops[op]=ops.get(op,0)+wt[k]
            comp=bool(cand) and all(5*v<=W for v in ops.values())
            L={'none':False,'S0':S0,'comp':comp,'stake':sum(c[0] for c in cand.values())}
            if comp:
                for k in sorted(cand): out.append(f'member {k} {cand[k][1]} {wt[k]}')
                out.append(f'members {len(cand)} {W}'); out.append('capture skipped'); out.append(f'price {P["price"]}')
            else: out.append('members none')
        elif w=='years':
            S,burn=a
            if S=='launch':
                if L['none']: no(i,'STATE',w)
                S=L['S0']
            for t in range(1,21):
                r=rate(t); iss=floor(S*r)
                if burn>S+iss: no(i,'STATE',w)
                S=S+iss-burn
                if S>M: no(i,'OVERFLOW',w)   # C14: only S after the year
                out.append(f'year {t} {r.numerator}/{r.denominator} {iss} {S}')
        elif w=='quota':
            S,d,e=a
            if S=='launch':
                if L['none']: no(i,'STATE',w)
                S=L['S0']
            t=(d-1)//365+1
            for y in range(1,t):
                S+=floor(S*rate(y))
                if S>M: no(i,'OVERFLOW',w)   # C15: only up to start of year t
            iss=floor(S*rate(t)); k=d-365*(t-1); ke=e-365*(t-1)
            out.append(f'quota {t} {k} {ke} {iss*ke//365-iss*(k-1)//365}')  # C16: numbers within year
        elif w=='share':
            x,y,z=a
            if x+y+z==0: out.append('share none')
            else:
                q=Fraction(x,x+y+z); out.append(f'share {q.numerator}/{q.denominator}')  # C17: zero = 0/1
        elif w=='burned': out.append(f'burned {a[0]-a[1]}')
        elif w=='state':
            if a==['launch']:
                if L['none'] or not L['comp']: no(i,'STATE',w)
                S=L['S0']; burn=0; free=S-L['stake']; locked=0; stake=L['stake']; vst=0; seized=0; wv=0; ww=0
            else: S,burn,free,locked,stake,vst,seized,wv,ww=a
            acc={}; open_={}
            while idx<n and items[idx][1]=='accrued':
                b=items[idx][2]; idx+=1; acc[b[0]]=[b[1],b[2]]
            def total(): return sum(x+y for x,y in acc.values())
            def line(): return f'state {S} {burn} {free} {locked} {stake} {vst} {seized} {total()} {wv} {ww}'
            def check(i,w):
                if S-burn != free+locked+stake+vst+seized+total()+wv+ww: no(i,'SUM',w)
            check(i,'state'); out.append(line())
            bn,bd=P['beta']; an,ad=P['alpha']
            while idx<n:
                i,w,a=items[idx]; idx+=1
                if w=='charge':
                    c,base,p=a
                    if base+p>free: no(i,'STATE',w)
                    half=base//2; free-=base+p; burn+=half
                    r=acc.setdefault(c,[0,0]); r[0]+=base-half; r[1]+=p
                    out.append(f'charged {base+p} {half} {base-half} {p}')
                elif w=='collect':
                    c=a[0]; r=acc.get(c,[0,0])
                    if c in open_ or r==[0,0]: no(i,'STATE',w)
                    open_[c]=r; acc[c]=[0,0]; locked+=sum(r)
                elif w in ('collected','returned'):
                    c=a[0]
                    if c not in open_: no(i,'STATE',w)
                    b,p=open_.pop(c)
                    if b+p>locked: no(i,'STATE',w)
                    locked-=b+p
                    if w=='collected': x=b*bn//bd; wv+=x+p; ww+=b-x
                    else: acc[c][0]+=b; acc[c][1]+=p
                elif w=='seize':
                    if a[0]>stake: no(i,'STATE',w)
                    stake-=a[0]; seized+=a[0]
                elif w=='close':
                    q,br,C=a; V_={}; K={}
                    while idx<n and items[idx][1] in ('validator','worker'):
                        _,k,b=items[idx]; idx+=1; (V_ if k=='validator' else K)[b[0]]=b[1]
                    if br>burn: no(i,'STATE',w)
                    W=sum(V_.values())
                    if W>M: no(i,'OVERFLOW',w)
                    S-=br; burn-=br
                    b,p=acc.get('registry',[0,0]); x=b*bn//bd; wv+=x+p; ww+=b-x
                    if 'registry' in acc: acc['registry']=[0,0]
                    V=q*an//ad; I=q-V; issued=0; Qv=wv; Qw=ww
                    for k in sorted(V_):
                        e=V*V_[k]//W; f=Qv*V_[k]//W; issued+=e; wv-=f; free+=e+f
                        out.append(f'paid validator {k} {e} {f}')
                    for k in sorted(K):
                        e=I*K[k]//C; f=Qw*K[k]//C; issued+=e; ww-=f; free+=e+f
                        out.append(f'paid worker {k} {e} {f}')
                    S+=issued
                    if S>M: no(i,'OVERFLOW',w)
                    out.append(f'issued {V} {I} {issued}')
                check(i,w); out.append(line())
    return out

def run(data):
    try:
        out=calc(*read(data))
        return ''.join(x+'\n' for x in out).encode(),0
    except Refuse as e:
        return ('refused %d %s %s\n'%e.a).encode(),1
if __name__=='__main__':
    o,c=run(sys.stdin.buffer.read()); sys.stdout.buffer.write(o); sys.exit(c)
