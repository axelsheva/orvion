# Written from a14-t07-format.md + a14-economy.md (base: the reader program of orvion-6yc.8). Where the text was
# silent, the choice was aligned with the t07 binary; see readings.txt.
# Cn and An label former choices of the reader.
import re, sys
from fractions import Fraction
from math import floor

NUM = re.compile(r'(0|[1-9][0-9]{0,17})\Z')
NAME = re.compile(r'[A-Za-z0-9_-]{1,32}\Z')
PROF = ['unit','max','pool','batch','sample','alpha','beta','weight','minimum','price']
BONDK = ['blocks','frozen','prepare','commit','assign','unassign','request','exit','done','abort',
 'violation','accusation','answered','expired','silent','released','verdict']
RIGHTK = ['pending','applied','used','shut','pay','receive','ask']
CALK = ['calendar','committee','list','work']
BLOCKK = ['closing','seat','claim','report','accepted','freeze','handover','cancel','restored']
WORDS = set(['orvion-economy','profile','launch','class','receipt','objection','stake','synced','years',
 'quota','state','accrued','charge','collect','collected','returned','seize','close','validator','worker',
 'share','burned','block','seal','boundary','bond','right']+BONDK+RIGHTK+CALK+BLOCKK)
DAY = 86400
PEEK = {}   # fuzz.py reads the live state to build meaningful inputs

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
    if any(a>=b for a,b in zip(l,l[1:])): raise KeyError
    return l
def s0(f): return f if f=='launch' else num(f)
def one(*ws):
    def g(f):
        if f not in ws: raise KeyError
        return f
    return g

SPEC={'launch':[],'class':[name,num],'receipt':[name,name,num,lst,lst],'objection':[name,name,name,num,num],
 'stake':[name,num,name],'synced':[name],'years':[s0,num],'quota':[s0,num,num],'accrued':[name,num,num],
 'charge':[name,num,num],'collect':[name],'collected':[name],'returned':[name],'seize':[num],
 'close':[num,num,num],'validator':[name,num],'worker':[name,num],'share':[num,num,num],'burned':[num,num],
 'calendar':[num,num,num,num,num],'committee':[name,num,num,num,num],'list':[name,num],'work':[name,name,num],
 'block':[num,num],'closing':[num],'seat':[name,num],'claim':[one('validator','worker'),name,num,num],
 'report':[name,num,num,num],'accepted':[name,name],'freeze':[],'handover':[],'cancel':[],'restored':[],
 'boundary':[name,name],
 'bond':[one('validator','verifier'),num],'blocks':[num,num],'frozen':[num,num],'prepare':[num],'commit':[num],
 'assign':[name],'unassign':[name],'request':[num],'exit':[num,num],'done':[num],'abort':[num],
 'accusation':[],'answered':[],'expired':[],'silent':[],'released':[],'verdict':[],
 'right':[one('user','service','purse'),num,num,num],'pending':[name],'applied':[name],'used':[name],
 'shut':[num,one('standard','economy','priority')],'pay':[num],'receive':[num],'ask':[name]}

def parse(f):
    w=f[0]
    if w=='orvion-economy':
        if f!=['orvion-economy','1']: raise KeyError
        return []
    if w=='profile':
        if len(f)!=3 or f[1] not in PROF: raise KeyError
        return [f[1], (frac if f[1] in ('alpha','beta') else num)(f[2])]
    if w=='state':
        if f==['state','launch']: return ['launch']
        if len(f)!=10: raise KeyError
        return [num(x) for x in f[1:]]
    if w=='violation':
        if len(f)>2: raise KeyError
        return [name(x) for x in f[1:]]
    if w=='seal':
        if len(f) not in (3,6): raise KeyError
        return [name(f[1])]+[num(x) for x in f[2:]]
    sp=SPEC[w]
    if len(f)-1!=len(sp): raise KeyError
    return [g(x) for g,x in zip(sp,f[1:])]

def read(data):
    lines=data.split(b'\n')
    lf = lines[-1]==b''
    if lf: lines.pop()
    P={}; MAX=None
    head=False; sec='pre'; lrank=0; has_launch=False; sub=None
    classes={}; recs={}; acc=set(); vk=set(); wk=set(); wsum=0; C=0; inclose=None
    cal=False; coms=set(); lists={}; curlist=None; inblock=None; bh=None; bt=None; seats=set()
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
        elif w in ('bond','right'):
            sec=w; inclose=None; inblock=None
        elif w in BONDK:
            if sec!='bond': no('ORDER')
        elif w in RIGHTK:
            if sec!='right': no('ORDER')
        elif sec in ('bond','right'): no('ORDER')
        elif w=='launch':
            if sec!='pre': no('ORDER')
            sec='launch'; has_launch=True
        elif w in ('class','receipt','objection','stake','synced'):
            r=['class','receipt','objection','stake','synced'].index(w)
            if sec!='launch' or r<lrank: no('ORDER')
            lrank=r
        elif w in ('years','quota','share','burned'):
            if sec=='state': no('ORDER')
            sec='mid'
        elif w=='state':
            if sec=='state': no('ORDER')
            sec='state'; sub='accrued'
        elif sec!='state': no('ORDER')
        elif w=='accrued':
            if sub!='accrued': no('ORDER')
        elif w=='calendar':
            if sub!='accrued': no('ORDER')   # A1: calendar is the first calendar line; a second one = ORDER
            sub='cal'; cal=True; curlist=None
        elif w=='committee':
            if sub!='cal' or lists: no('ORDER')   # all committees before the first list
        elif w=='list':
            if sub!='cal': no('ORDER')
        elif w=='work':
            if sub!='cal' or curlist is None: no('ORDER')  # A3: work follows its list
        elif w in ('charge','collect','collected','returned','seize','close'):
            sub='event'; inclose=None; inblock=None
        elif w=='validator':
            if inclose!='v': no('ORDER')
        elif w=='worker':
            if inclose not in ('v','w'): no('ORDER')
            inclose='w'
        elif w in ('block','seal','boundary'):
            sub='event'; inclose=None; inblock='new' if w=='block' else None
        elif w=='closing':
            if inblock!='new': no('ORDER')
            inblock='seat'
        elif w in ('seat','claim'):
            if inblock!='seat': no('ORDER')  # A5: seats and claims of a closing in any order
        elif w in BLOCKK:
            if inblock is None: no('ORDER')
            inblock='rec'
        else: no('ORDER')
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
        elif w=='calendar':
            chk(*a)
            if not 1<=a[3]<=7300: no('RANGE')
            bh,bt=a[0],a[1]
        elif w=='committee': chk(*a[1:])
        elif w=='list': chk(a[1])
        elif w=='work': chk(a[2]); pos(a[2])
        elif w=='block':
            chk(*a)
            pass                             # A6: "height and time above earlier blocks" is checked in calc, STATE
        elif w=='closing': chk(*a); pos(a[0]); seats=set()   # A17
        elif w=='seat': chk(a[1]); pos(a[1])
        elif w=='claim': chk(a[2],a[3])
        elif w=='report': chk(*a[1:])
        elif w=='seal': chk(*a[1:])
        elif w=='bond': chk(a[1]); pos(a[1])                    # A17: zero refused (text does not list it)
        elif w in ('blocks','frozen'): chk(*a); pos(a[0])          # A17
        elif w=='exit': chk(*a)
        elif w=='request': chk(a[0]); pos(a[0])                    # A17
        elif w in ('prepare','commit','done','abort','pay','receive'): chk(a[0])
        elif w=='right': chk(*a[1:])
        elif w=='shut': chk(a[0])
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
        elif w=='committee':
            if a[0] in coms: no('REPEAT')
        elif w=='list':
            if a[0] in lists: no('REPEAT')
        elif w=='work':
            if a[0] in lists[curlist]: no('REPEAT')
        elif w=='seat':
            if a[0] in seats: no('REPEAT')
            seats.add(a[0])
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
        elif w=='committee':
            if a[0]=='registry': no('REFERENCE')    # A7
            coms.add(a[0])
        elif w=='list': lists[a[0]]=set(); curlist=a[0]
        elif w=='work': lists[curlist].add(a[0])
        elif w=='block':
            if not cal: no('REFERENCE')
        elif w in ('report','seal'):
            if a[0] not in coms: no('REFERENCE')    # A8
        elif w=='boundary':
            if a[0] not in coms or a[1] not in coms: no('REFERENCE')   # A8
        elif w=='accepted':
            if a[0] not in lists or a[1] not in lists[a[0]]: no('REFERENCE')
        items.append((i,w,a))
    if not head or len(P)<10: raise Refuse(len(lines)+1,'ORDER','end')
    return P,items

def rate(t): return max(Fraction(1,100), Fraction(5,100)*Fraction(85,100)**(t-1))

class Bond:
    def __init__(s,P,kind,term,no):
        s.ver = kind=='verifier'; s.term=term; s.no=no
        s.M=P['max']; s.minimum=P['minimum']*P['unit']; s.wunit=P['weight']*P['unit']
        s.st='none'; s.stake=0; s.free=0; s.seized=0; s.clock=None
        s.coms=set(); s.deps=[]; s.req=0; s.open_req=False; s.block=0; s.reqblock=None
        s.ex=None; s.accus=False; s.had=False
        s.snap()
    def snap(s): s.before=(s.st,s.stake)
    def passed(s): return s.clock is not None and s.clock>=s.term
    def line(s,ans):
        return f'bond {s.st} {s.stake} {s.free} {s.seized} {s.clock or 0} {ans}'
    def voters(s): return ','.join(sorted(s.coms)) or '-'
    def seize_all(s):
        s.seized+=s.stake; s.stake=0; s.st='seized'; s.ex=None
        if s.seized>s.M: s.no('OVERFLOW')
    def do(s,w,a):
        if w in ('blocks','frozen'):
            n,step=a
            if n:
                s.snap(); s.block+=n
                if w=='blocks' and s.clock is not None:
                    s.clock+=n*min(step,60)
                    if s.clock>s.M: s.no('OVERFLOW')
            return 'ok'
        if w=='prepare':
            if s.st in ('none','candidate','assigned'): s.deps.append(a[0]); return 'prepared'
            return 'RECIPIENT'
        if w=='commit':
            if a[0] not in s.deps: return 'impossible'
            s.deps.remove(a[0])
            if s.st=='seized':
                s.free+=a[0]
                if s.free>s.M: s.no('OVERFLOW')
                return 'free'
            s.stake+=a[0]
            if s.stake>s.M: s.no('OVERFLOW')
            if s.st=='none': s.st='candidate'
            return 'committed'
        if w=='assign':
            if s.ver: return 'impossible'
            bst,bstake=s.before
            if bstake<s.minimum or bst not in ('candidate','assigned'): return 'invalid'
            s.coms.add(a[0])
            s.clock=None; s.had=True            # a plan that names the key resets the clock, also after a seizure
            if s.st!='seized': s.st='leaving' if s.open_req else 'assigned'
            return f'planned {bstake//s.wunit}'
        if w=='unassign':
            if a[0] not in s.coms: return 'impossible'
            s.coms.remove(a[0])
            if not s.coms and s.st in ('assigned','leaving'):
                s.st='candidate' if s.st=='assigned' else 'waiting'; s.clock=0
            return 'ok'
        if w=='request':
            n=a[0]
            if 1<=n<=s.req: return 'previous'
            if s.st in ('none','seized'): return 'refused'
            if s.open_req: return 'EXIT_OPEN'
            if n!=s.req+1: return 'refused'
            s.req=n; s.open_req=True; s.reqblock=s.block
            if s.ver or s.st=='assigned': s.st='leaving'
            else: s.st='waiting'
            return 'recorded'
        if w=='exit':
            m,fee=a
            ok=(s.st=='waiting' and s.reqblock!=s.block and not s.deps and not s.accus
                and (s.passed() or (not s.ver and not s.had)) and m+fee==s.stake and s.ex is None)   # A9: one prepared exit
            if not ok: return 'NOT_READY'
            s.ex=(m,fee); return 'prepared'
        if w=='done':
            if s.ex is None or s.accus or a[0]>s.ex[1]: return 'impossible'
            s.free+=s.ex[1]-a[0]
            if s.free>s.M: s.no('OVERFLOW')
            s.stake=0; s.ex=None; s.st='none'; s.open_req=False; s.had=False   # A10: assignments belong to one stake
            return 'paid'
        if w=='abort':
            if s.ex is None or a[0]>s.ex[1]: return 'impossible'
            s.stake-=a[0]; s.ex=None
            return 'aborted'
        if w=='violation':
            if s.passed(): return 'late'
            if s.st=='none': return 'impossible'
            if a: s.coms.discard(a[0])
            if s.st=='seized': return 'repeat '+s.voters()
            s.seize_all(); return 'seized '+s.voters()
        if w=='accusation':
            if s.passed(): return 'late'
            if s.st=='none': return 'impossible'
            if s.st=='seized': return 'refused'
            s.accus=True; return 'recorded'
        if w=='answered':
            if not s.accus: return 'impossible'
            s.accus=False; return 'answered'
        if w=='expired':
            if not s.accus: return 'impossible'
            s.accus=False
            if s.st=='seized': return 'repeat '+s.voters()
            s.seize_all(); return 'seized '+s.voters()
        if w=='silent': return 'ok'
        if w=='released':
            if not s.ver or s.st!='leaving': return 'impossible'
            s.st='waiting'; s.clock=0; return 'released'
        if w=='verdict':
            if not s.ver: return 'impossible'
            if s.passed(): return 'late'          # A24: late before "no stake" when both hold
            if not s.stake: return 'impossible'
            part=s.stake//10; s.stake-=part; s.seized+=part; s.ex=None
            if s.seized>s.M: s.no('OVERFLOW')
            return 'seized'
        raise AssertionError(w)

class Right:
    def __init__(s,P,kind,free,stake,locked,no):
        s.kind=kind; s.free=free; s.stake=stake; s.locked=locked; s.closed=False
        s.M=P['max']; s.no=no; s.pend=set(); s.used=set()
    def line(s,ans): return f'right {"closed" if s.closed else "open"} {s.free} {ans}'
    def do(s,w,a):
        if w=='pending':
            if s.closed: return 'RECIPIENT'
            s.pend.add(a[0]); return 'ok'
        if w=='applied':
            if a[0] not in s.pend: return 'impossible'
            s.pend.remove(a[0]); return 'ok'
        if w=='used':
            if s.closed: return 'INSUFFICIENT'
            s.used.add(a[0]); return 'ok'
        if w=='ask':
            return 'closed' if s.closed else 'spent' if a[0] in s.used else 'free'
        if w=='shut':
            base,cl=a
            if cl=='priority': return 'FORM'      # A12: FORM before the state of the right
            if s.kind!='user': return 'REFUSED'
            if s.closed: return 'INSUFFICIENT'
            if s.pend or s.stake or s.locked or s.free>base: return 'NOT_READY'
            c=s.free; s.free=0; s.closed=True; return f'charged {c}'
        if w=='pay':
            if s.closed or a[0]>s.free: return 'INSUFFICIENT'
            s.free-=a[0]; return 'ok'
        if w=='receive':
            if s.closed or s.kind=='purse': return 'RECIPIENT'
            if s.free+a[0]>s.M: s.no('OVERFLOW')
            s.free+=a[0]; return 'ok'
        raise AssertionError(w)

def calc(P,items):
    M=P['max']; out=[]; L=None
    def no(i,code,w): raise Refuse(i,code,w)
    n=len(items); idx=0
    while idx<n:
        i,w,a=items[idx]; idx+=1
        if w=='launch':
            classes={}; batches={}; wrong={}; samp={}; objs=[]; stakes={}; synced=set()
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
                keep=l[:max(0,len(l)-lost.get(k,0))]
                pts[k]=0 if k in zero else sum(classes[x[1]]*P['batch'] for x in keep)
            B=sum(pts.values())
            if B>M: no(i,'OVERFLOW','launch')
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
                if S>M: no(i,'OVERFLOW',w)
                out.append(f'year {t} {r.numerator}/{r.denominator} {iss} {S}')
        elif w=='quota':
            S,d,e=a
            if S=='launch':
                if L['none']: no(i,'STATE',w)
                S=L['S0']
            t=(d-1)//365+1
            for y in range(1,t):
                S+=floor(S*rate(y))
                if S>M: no(i,'OVERFLOW',w)
            iss=floor(S*rate(t)); k=d-365*(t-1); ke=e-365*(t-1)
            out.append(f'quota {t} {k} {ke} {iss*ke//365-iss*(k-1)//365}')
        elif w=='share':
            x,y,z=a
            if x+y+z==0: out.append('share none')
            else:
                q=Fraction(x,x+y+z); out.append(f'share {q.numerator}/{q.denominator}')
        elif w=='burned': out.append(f'burned {a[0]-a[1]}')
        elif w in ('bond','right'):
            cur=[i,w]
            def bno(code,cur=cur): raise Refuse(cur[0],code,cur[1])
            obj = Bond(P,a[0],a[1],bno) if w=='bond' else Right(P,a[0],a[1],a[2],a[3],bno)
            out.append(obj.line('ok'))
            while idx<n and items[idx][1] not in ('bond','right'):
                j,k,b=items[idx]; idx+=1; cur[0],cur[1]=j,k
                ans=obj.do(k,b); out.append(obj.line(ans))
        elif w=='state':
            if a==['launch']:
                if L['none'] or not L['comp']: no(i,'STATE',w)
                S=L['S0']; burn=0; free=S-L['stake']; locked=0; stake=L['stake']; vst=0; seized=0; wv=0; ww=0
            else: S,burn,free,locked,stake,vst,seized,wv,ww=a
            acc={}; open_={}
            while idx<n and items[idx][1]=='accrued':
                b=items[idx][2]; idx+=1; acc[b[0]]=[b[1],b[2]]
            cal=None; coms={}; lists={}; curl=None
            while idx<n and items[idx][1] in CALK:
                _,k,b=items[idx]; idx+=1
                if k=='calendar': cal=dict(gone={},h=b[0],T=b[1],Sy=b[2],first=b[3],wait=b[4],pend=0,reg=0,frozen=False)
                elif k=='committee': coms[b[0]]=dict(start=b[1],nr=b[2],dr=b[3],nc=b[2],dc=b[3],burn=b[4])
                elif k=='list':
                    curl=b[0]; lists[curl]=dict(dl=b[1],works={},acc=set(),first=None,done=False)
                else: lists[curl]['works'][b[0]]=(b[1],b[2])
            if cal:
                for l in lists.values():
                    if cal['T']>=l['dl']: l['first']=cal['h']
            def total(): return sum(x+y for x,y in acc.values())
            def line(): return f'state {S} {burn} {free} {locked} {stake} {vst} {seized} {total()} {wv} {ww}'
            def check(i,w):
                if S-burn != free+locked+stake+vst+seized+total()+wv+ww: no(i,'SUM',w)
            check(i,'state'); out.append(line())
            PEEK.clear(); PEEK.update(cal=cal, coms=coms, lists=lists, open=open_, acc=acc)
            bn,bd=P['beta']; an,ad=P['alpha']
            def open_collect(c):
                nonlocal locked
                r=acc.get(c,[0,0]); open_[c]=r; acc[c]=[0,0]; locked+=sum(r)
            def do_close(i,w,q,br,C,V_,K):
                nonlocal S,burn,free,wv,ww
                res=[]; claims=set()
                if br>burn: no(i,'STATE',w)
                W=sum(V_.values())
                if W>M or C>M: no(i,'OVERFLOW',w)
                S-=br; burn-=br
                b,p=acc.get('registry',[0,0]); x=b*bn//bd; wv+=x+p; ww+=b-x
                if 'registry' in acc: acc['registry']=[0,0]
                V=q*an//ad; I=q-V; issued=0; Qv=wv; Qw=ww
                for k in sorted(V_):
                    e=V*V_[k]//W; f=Qv*V_[k]//W; issued+=e; wv-=f; free+=e+f
                    res.append(f'paid validator {k} {e} {f}'); claims.add(('validator',k,e,f))
                for k in sorted(K):
                    e=I*K[k]//C; f=Qw*K[k]//C; issued+=e; ww-=f; free+=e+f
                    res.append(f'paid worker {k} {e} {f}'); claims.add(('worker',k,e,f))
                S+=issued
                if S>M: no(i,'OVERFLOW',w)
                res.append(f'issued {V} {I} {issued}')
                return res,claims
            while idx<n and items[idx][1] not in ('bond','right'):
                i,w,a=items[idx]; idx+=1
                if w=='charge':
                    c,base,p=a
                    if base+p>free: no(i,'STATE',w)
                    half=base//2; free-=base+p; burn+=half
                    r=acc.setdefault(c,[0,0]); r[0]+=base-half; r[1]+=p
                    if cal:
                        if c=='registry': cal['reg']+=half
                        elif c in coms: coms[c]['burn']+=half
                    out.append(f'charged {base+p} {half} {base-half} {p}')
                elif w=='collect':
                    c=a[0]; r=acc.get(c,[0,0])
                    if c in open_ or r==[0,0]: no(i,'STATE',w)
                    open_collect(c)
                elif w in ('collected','returned'):
                    c=a[0]
                    if c not in open_: no(i,'STATE',w)
                    b,p=open_.pop(c)
                    if b+p>locked: no(i,'STATE',w)
                    locked-=b+p
                    if w=='collected': x=b*bn//bd; wv+=x+p; ww+=b-x
                    else: r=acc.setdefault(c,[0,0]); r[0]+=b; r[1]+=p
                elif w=='seize':
                    if a[0]>stake: no(i,'STATE',w)
                    stake-=a[0]; seized+=a[0]
                elif w=='close':
                    q,br,C=a; V_={}; K={}
                    while idx<n and items[idx][1] in ('validator','worker'):
                        _,k,b=items[idx]; idx+=1; (V_ if k=='validator' else K)[b[0]]=b[1]
                    res,_=do_close(i,w,q,br,C,V_,K); out+=res
                elif w=='block':
                    H,T=a; recs=[]
                    while idx<n and items[idx][1] in BLOCKK:
                        recs.append(items[idx]); idx+=1
                    kinds=[r[1] for r in recs]
                    if H<=cal['h'] or T<=cal['T']: no(i,'STATE',w)   # A6: against the last valid block
                    frozen=cal['frozen'] and 'restored' not in kinds
                    # readiness from earlier blocks
                    e=None; d=cal['first']; yr=(d-1)//365
                    while d<=7300 and (d-1)//365==yr and DAY*d<=T and all(c['dr']>=d or T>=DAY*d+DAY or c['start']>=DAY*d for c in coms.values()):
                        e=d; d+=1
                    closing=next((r for r in recs if r[1]=='closing'),None)
                    why=None; done=None
                    saved=(S,burn,free,wv,ww,dict((k,list(v)) for k,v in acc.items()))
                    if closing:
                        if frozen: why='FROZEN'
                        elif e is None or closing[2][0]!=e: why='DAYS'
                        else:
                            s=cal['first']; t=(s-1)//365+1; iss=floor(cal['Sy']*rate(t))
                            q=iss*(e-365*(t-1))//365-iss*(s-365*(t-1)-1)//365
                            br=cal['pend']+cal['reg']
                            V_={r[2][0]:r[2][1] for r in recs if r[1]=='seat'}
                            entering=[]; K={}; C=0
                            for nm,l in lists.items():
                                first=l['first'] if l['first'] is not None else (H if T>=l['dl'] else None)
                                if not l['done'] and first is not None and H>=first+cal['wait']:
                                    entering.append(nm)
                                    for wn,(ex,pts) in l['works'].items():
                                        C+=pts
                                        if wn in l['acc']: K[ex]=K.get(ex,0)+pts
                            res,paid=do_close(i,w,q,br,C,V_,K)   # the text does not say which line a calendar closing error names; block line
                            done=[f'closed {s} {e} {q} {br}']+res
                            if any(tuple(r[2]) not in paid for r in recs if r[1]=='claim'):
                                why='SUM'
                                S,burn,free,wv,ww,acc_=saved; acc.clear(); acc.update(acc_)
                            else:
                                for nm in entering: lists[nm]['done']=True
                                cal['pend']=0; cal['reg']=0; cal['first']=e+1
                                if e%365==0: cal['Sy']=S
                    elif e is not None and not frozen: why='CLOSE'
                    if why:
                        out.append(f'block {H} invalid {why}')
                    else:
                        if done: out+=done
                        cal['h'],cal['T']=H,T
                        if 'restored' in kinds: cal['frozen']=False
                        for l in lists.values():
                            if l['first'] is None and T>=l['dl']: l['first']=H
                        for j,k,b in recs:
                            if k=='report':
                                c=coms.get(b[0]) or cal['gone'][b[0]]   # A15: a departed committee still reports
                                nm,num_,day,br_=b
                                if num_==c['nr']+1:
                                    c['nr']=num_; c['dr']=max(c['dr'],day); cal['pend']+=br_; ans='taken'
                                elif num_<=c['nr']: ans='recorded'
                                else: ans=f'need {c["nr"]+1}'
                                out.append(f'report {nm} {num_} {ans}')
                            elif k=='accepted': lists[b[0]]['acc'].add(b[1])
                        if 'freeze' in kinds: cal['frozen']=True                  # A18: freeze wins over handover/cancel of the same block
                        elif 'handover' in kinds or 'cancel' in kinds: cal['frozen']=False
                        out.append(f'block {H} ok {cal["first"]} {T//DAY}')
                elif w=='seal':
                    nm,t=a[0],a[1]; c=coms.get(nm)
                    ok=False
                    if c:
                        fin=t//DAY
                        after=DAY*fin>c['start']      # A19: A14 "days that ended after its start"; also for an extraordinary report
                        must=fin>c['dc'] and after
                        if len(a)==2: ok=not must
                        else:
                            ok= after and fin>=c['dc'] and a[2]==c['nc']+1 and a[3]==fin and a[4]==c['burn']
                            if ok:
                                c['nc']=a[2]; c['dc']=a[3]; c['burn']=0
                                if nm not in open_ and acc.get(nm,[0,0])!=[0,0]: open_collect(nm)
                    out.append(f'seal {nm} {"ok" if ok else "invalid"}')
                elif w=='boundary':
                    g,r=a; c=coms.get(g)
                    ok=bool(c) and r in coms and r!=g and c['burn']==0 and acc.get(g,[0,0])==[0,0] and g not in open_ and c['nr']==c['nc']   # A16: registry number equal, not just not behind
                    if ok: cal['gone'][g]=coms.pop(g)
                    out.append(f'boundary {g} {r} {"ok" if ok else "invalid"}')
                else: raise AssertionError(w)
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
