import random, subprocess, sys, collections
from multiprocessing import Pool
import ref
M18=999999999999999999
def gen(seed):
    R=random.Random(seed)
    big = R.random()<0.25
    mx = M18 if R.random()<0.7 else R.choice([1,2,100,1000,10**6,10**9,10**14, 10**15])
    unit=R.choice([1,1,10,1000000,M18])
    pool=R.choice([0,1,2,100,10**6,10**9,10**14,10**14,10**14,mx, min(mx,R.randrange(1,10**18))])
    batch=R.choice([1,2,3,100,100,100,mx if R.random()<0.3 else 5])
    sample=min(R.choice([1,1,2,2,3]),batch)
    def fr():
        d=R.choice([1,2,3,10,mx,7]); n=R.choice([0,1,d,d//2,R.randrange(0,d+1)]); return f'{n}/{d}'
    weight=R.choice([1,1,10,1000,mx if R.random()<0.2 else 2])
    minimum=weight if R.random()<0.7 else weight+R.choice([0,1,1000])
    price=R.choice([0,1,170,mx])
    P=[('unit',unit),('max',mx),('pool',min(pool,mx)),('batch',min(batch,mx)),('sample',min(sample,mx)),('alpha','7/10' if R.random()<0.5 else fr()),('beta','1/2' if R.random()<0.5 else fr()),('weight',min(weight,mx)),('minimum',min(minimum,mx)),('price',min(price,mx))]
    batch=P[3][1]; sample=P[4][1]; pool=P[2][1]; weight=P[7][1]; minimum=P[8][1]
    def n(lo=0):
        c=[0,1,2,3,7,11,15,100,1000,10**6,10**12,mx,mx-1,R.randrange(0,mx+1),M18,10**17]
        v=R.choice(c) if big or R.random()<0.15 else R.choice([0,1,2,3,7,11,15,20,100])
        return max(lo,min(v,mx))
    L=['orvion-economy 1']+[f'profile {k} {v}' for k,v in P]
    keys=['P1','P2','P3','P4','P5','P6','p1','Z_-','a'*32][:R.choice([2,4,6,6,9])]
    classes=['cpu','gpu','x'][:R.choice([1,1,2])]
    units=lambda: list(range(1,min(batch,8)+1))+([batch] if batch>8 else [])
    ops=['O1','O2','O3','O4','O5','O6','o']
    has_l = R.random()<0.75
    if has_l:
        L.append('launch')
        for c in classes: L.append(f'class {c} {max(1,n(1)) if big else R.choice([1,1,2,5])}')
        recs=[]; samples={}
        even=R.random()<0.45
        nk={k:(3 if even else R.randrange(0,4)) for k in keys}
        rl=[]
        for k in keys:
            for j in range(1,nk[k]+1):
                c=R.choice(classes); rl.append((k,c,j))
        R.shuffle(rl)
        if rl:
            for _ in range(R.choice([0,0,1,2,3])): rl.insert(R.randrange(len(rl)+1),R.choice(rl))
        for k,c,j in rl:
            u=units()
            if (k,c,j) not in samples or R.random()<0.02:
                samples[(k,c,j)]=sorted(R.sample(u,min(sample,len(u))))
            wr=sorted(R.sample(u,R.choice([0]*8+[1,1,2])%(len(u)+1)))
            L.append(f'receipt {k} {c} {j} {",".join(map(str,samples[(k,c,j)])) or "-"} {",".join(map(str,wr)) or "-"}')
            recs.append((k,c,j,wr))
        if recs:
            for _ in range(R.choice([0,0,1,2,3,5,8])):
                t=R.choice(recs); who=R.choice(keys+['q'] if R.random()<0.9 else [t[0]])
                if who==t[0] and R.random()<0.9: who='q'
                u=R.choice(t[3]) if t[3] and R.random()<0.5 else R.choice(units())
                line=f'objection {who} {t[0]} {t[1]} {t[2]} {u}'
                for _ in range(R.choice([1,1,1,2,4])): L.append(line)
        sk=R.sample(keys,len(keys)) if even else R.choices(keys+['q'],k=R.randrange(0,9))
        total_pts=sum(nk.values()) or 1
        same = R.choice([minimum*unit, max(1,pool//total_pts*R.choice([1,2,3])), (pool//max(1,len(keys)))//2])
        sl=[]
        for i,k in enumerate(sk):
            a= same if even and R.random()<0.9 else R.choice([minimum*unit,minimum*unit-1,minimum*unit+1,pool//total_pts, pool//total_pts+1,pool,0,same,weight*unit*R.randrange(1,9)])
            a=max(0,min(a,mx))
            sl.append(f'stake {k} {a} {ops[i%len(ops)] if even else R.choice(ops[:3])}')
        if sl:
            for _ in range(R.choice([0,0,1,2])): sl.insert(R.randrange(len(sl)+1), R.choice(sl) if R.random()<0.5 else f'stake {R.choice(keys)} {n()} O1')
        L+=sl
        for k in (keys if R.random()<0.7 else R.sample(keys,R.randrange(len(keys)+1))):
            L.append(f'synced {k}')
            if R.random()<0.1: L.append(f'synced {k}')
    def s0():
        if has_l and R.random()<0.5: return 'launch'
        if R.random()<0.02: return 'launch'
        return str(R.choice([0,1,19,20,21,pool,mx,min(mx,10**14),n(),mx//2, mx*2//5]))
    for _ in range(R.choice([0,0,1,2,3,4])):
        t=R.choice(['years','quota','share','burned'])
        if t=='years': L.append(f'years {s0()} {R.choice([0,0,1,10**12 if mx>=10**12 else 1,n()])}')
        elif t=='quota':
            y=R.choice([1,1,2,10,11,20,R.randrange(1,21)]); a=365*(y-1)+R.choice([1,1,2,365,R.randrange(1,366)])
            b=a if R.random()<0.3 else R.choice([365*y, R.randrange(a,365*y+1)])
            if R.random()<0.05: a,b=R.choice([(0,1),(7300,7301),(365,366),(b,a),(1,0),(7301,7301),(7300,7300)])
            L.append(f'quota {s0()} {a} {b}')
        elif t=='share': L.append(f'share {n() if R.random()<0.7 else 0} {n() if R.random()<0.7 else 0} {n() if R.random()<0.7 else 0}')
        else:
            x,y=n(),n()
            if x<y and R.random()<0.95: x,y=y,x
            L.append(f'burned {x} {y}')
    if R.random()<0.75:
        coms=['registry','c1','c2','C','a']
        S=free=0
        if has_l and R.random()<0.35:
            L.append('state launch'); free=pool//2; stake=pool//4
        else:
            vals=[n() if R.random()<0.6 else 0 for _ in range(9)]
            burn,free,locked,stake,vst,seized,_,wv,ww=vals
            free=max(free,R.choice([0,100,1000,10**6 if mx>=10**6 else mx]))
            vals=[0,burn,free,locked,stake,vst,seized,wv,ww]
            L_state_idx=len(L); L.append(None)
        acc=[]
        for c in R.sample(coms,R.choice([0,0,1,2,3])):
            b,p=n(),n(); acc.append((b,p)); L.append(f'accrued {c} {b} {p}')
        if 'burn' in dir() or L[-1] is None or None in L:
            tot=vals[1]+sum(vals[2:7])+vals[7]+vals[8]+sum(a+b for a,b in acc)
            Sv=tot
            if Sv>mx:
                # shrink
                if R.random()<0.9:
                    for j in (8,7,6,5,4,3,1,2):
                        over=Sv-mx
                        if over<=0: break
                        d=min(over,vals[j]); vals[j]-=d; Sv-=d
            if R.random()<0.2 and mx>0: 
                extra=mx-Sv
                if extra>0: vals[2]+=extra; Sv=mx
            if R.random()<0.04: Sv+=R.choice([1,-1])
            Sv=max(0,min(Sv,mx)); vals[0]=Sv; free=vals[2]; stake=vals[4]
            L[L.index(None)]='state '+' '.join(map(str,vals))
        burned=0
        openc=set()
        have={c for c in coms}
        for _ in range(R.choice([0,1,2,4,6,10,15])):
            e=R.choice(['charge','charge','charge','collect','collected','returned','seize','close','close'])
            c=R.choice(coms[:R.choice([2,3,5])])
            if e=='charge':
                b=R.choice([0,1,11,15,free//2,free,free+1 if R.random()<0.2 else 1, n()]); p=R.choice([0,0,1,3,max(0,free-b)])
                b=max(0,min(b,mx)); p=min(p,mx); L.append(f'charge {c} {b} {p}'); 
                if b+p<=free: free-=b+p; burned+=b//2
            elif e in ('collect','collected','returned'):
                if e!='collect' and openc and R.random()<0.85: c=R.choice(sorted(openc))
                if c=='registry' and R.random()<0.9: c='c1'
                L.append(f'{e} {c}')
                if e=='collect': openc.add(c)
                else: openc.discard(c)
            elif e=='seize':
                L.append(f'seize {R.choice([0,1,stake//2,stake if R.random()<0.3 else 0,stake+1 if R.random()<0.2 else 0,n() if R.random()<0.2 else 1]) if stake>0 or R.random()<0.2 else 0}')
            else:
                q=R.choice([0,1,1001,100,n(), 10**6 if mx>=10**6 else 1,mx if R.random()<0.3 else 3])
                br=R.choice([0,burned,burned//2,burned+1 if R.random()<0.2 else 0])
                C=R.choice([0,1,2,4,100,n()])
                q=min(q,mx); br=min(br,mx); C=min(C,mx)
                L.append(f'close {q} {br} {C}'); burned=max(0,burned-br)
                vk=['v1','v2','v3','P1','registry']
                for v in R.sample(vk,R.choice([0,0,1,2,3,4])):
                    L.append(f'validator {v} {max(1,n(1)) if R.random()<0.2 else R.randrange(1,5)}')
                left=C
                for v in R.sample(vk+['e1'],R.choice([0,0,1,2,3])):
                    if left==0 and R.random()<0.95: break
                    w=R.choice([1,left,max(1,left//2),left+1 if R.random()<0.1 else 1]) or 1
                    w=min(w,mx); left=max(0,left-w); L.append(f'worker {v} {w}')
    # comments/blank
    if R.random()<0.2:
        for _ in range(R.randrange(1,4)): L.insert(R.randrange(len(L)+1), R.choice(['','# c','#','#  two  spaces\t']))
    data=('\n'.join(L)+'\n').encode()
    mode=R.random()
    if mode<0.45:
        for _ in range(R.choice([1,1,1,2,2,3])): data=mutate(R,data,mx)
    return data
TOK=['0','1','2','00','01','-1','+1','','-','1/0','0/1','2/1','1/1','x','launch','registry','1,1','2,1','1,2','1,','0,1','999999999999999999','1000000000000000000','9999999999999999999','a'*32,'a'*33,'a.b','profile','state','end','points','unit','max','foo','é','#','\r','\t','101','7300','7301','365','366','3,57','cpu','P1','c1','q','price']
FIRST=['launch','class','receipt','objection','stake','synced','years','quota','state','accrued','charge','collect','collected','returned','seize','close','validator','worker','share','burned','profile','orvion-economy','end','points','foo','','é','#','year','members','refused']
def mutate(R,data,mx):
    L=data.split(b'\n')[:-1] if data.endswith(b'\n') else data.split(b'\n')
    if not L: return data
    i=R.randrange(len(L)); k=R.randrange(14)
    f=L[i].split(b' ')
    t=R.choice(TOK+[str(mx),str(mx+1),str(mx)]).encode()
    if k==0: del L[i]
    elif k==1: L.insert(R.randrange(len(L)+1),L[i])
    elif k==2: j=R.randrange(len(L)); L[i],L[j]=L[j],L[i]
    elif k in (3,4,5): 
        j=R.randrange(len(f)); f[j]=t; L[i]=b' '.join(f)
    elif k==6: f[0]=R.choice(FIRST).encode(); L[i]=b' '.join(f)
    elif k==7: f.insert(R.randrange(len(f)+1),t); L[i]=b' '.join(f)
    elif k==8: f.pop(R.randrange(len(f))); L[i]=b' '.join(f)
    elif k==9: return b'\n'.join(L)+(b'\n' if R.random()<0.3 else b'')
    elif k==10: return b'\n'.join(L[:i])+(b'\n' if i and R.random()<0.9 else b'')
    elif k==11:
        p=R.randrange(len(L[i])+1); L[i]=L[i][:p]+R.choice([b' ',b'\r',b'\xc3\xa9',b'\x00',b'\t',b'#'])+L[i][p:]
    elif k==12: L.insert(i, R.choice([b'launch',b'class cpu 1',b'state launch',b'share 0 0 0',b'years launch 0',b'quota launch 1 1',b'accrued c1 1 1',b'worker e 1',b'validator v 1',b'collect registry',b'profile price 1',b'orvion-economy 1']))
    else:
        j=R.randrange(len(f))
        try: v=int(f[j]); f[j]=str(max(0,v+R.choice([-1,1,v,10**12]))).encode(); L[i]=b' '.join(f)
        except ValueError: pass
    return b'\n'.join(L)+b'\n'
BIN=sys.argv[1] if len(sys.argv)>1 else './t07.dbg'
def one(seed):
    d=gen(seed)
    try: o,c=ref.run(d)
    except Exception as e: return (seed,'REFCRASH '+repr(e),None,None)
    p=subprocess.run([BIN],input=d,capture_output=True,timeout=60)
    cat = o.split()[2].decode() if c else 'OK'
    if p.stdout!=o or p.returncode!=c or p.stderr:
        return (seed,'DIFF',(c,o[-600:]),(p.returncode,p.stdout[-600:],p.stderr[-600:]))
    ev=collections.Counter(x.split()[0].decode() for x in o.splitlines() if x) if not c else {}
    extra=[b'members none' in o,b'members ' in o and b'members none' not in o,b'paid ' in o,b'launch none' in o]
    return (seed,cat,extra,None)
if __name__=='__main__':
    N=int(sys.argv[2]) if len(sys.argv)>2 else 60000
    cnt=collections.Counter(); ex=collections.Counter(); diffs=[]
    with Pool(8) as p:
        for r in p.imap_unordered(one,range(1000,1000+N),chunksize=50):
            if r[1]=='DIFF' or r[1].startswith('REFCRASH'): diffs.append(r)
            else:
                cnt[r[1]]+=1
                for n,v in zip(['members_none','members','paid','launch_none'],r[2]): ex[n]+=v
    print(N,dict(cnt),dict(ex),'diffs',len(diffs))
    diffs.sort()
    sig=collections.defaultdict(list)
    for s,k,a,b in diffs:
        if a: sig[(a[1].split(b'\n')[-2][:80].split(b' ',2)[-1] if a[0] else b'ok', b[1].split(b'\n')[-2][:80].split(b' ',2)[-1] if b[0]==1 else b'rc%d'%b[0])].append(s)
        else: sig[k].append(s)
    for k,v in sorted(sig.items(),key=lambda x:-len(x[1]))[:30]: print(k,len(v),v[:4])
