import random, subprocess, sys, collections
from multiprocessing import Pool
import ref, fuzz
def gen(seed):
    R=random.Random(seed)
    mx=999999999999999999 if R.random()<0.8 else R.choice([10**14,10**15,100000000000000])
    unit=R.choice([1,1000000]); weight=R.choice([1,1000]); minimum=weight*R.choice([1,1,2])
    batch=100; pool=R.choice([10**14,mx,10**12,99999999999999])
    P=[('unit',unit),('max',mx),('pool',min(pool,mx)),('batch',batch),('sample',2),('alpha',R.choice(['7/10','0/1','1/1','1/3'])),('beta',R.choice(['1/2','0/1','1/1','2/3'])),('weight',weight),('minimum',minimum),('price',170)]
    pool=P[2][1]
    L=['orvion-economy 1']+[f'profile {k} {v}' for k,v in P]+['launch',f'class cpu {R.choice([1,1,3])}','class gpu 7']
    nk=R.choice([5,6,7]); keys=[f'P{i}' for i in range(1,nk+1)]+R.choice([[],['F']])
    nb=R.choice([1,2,3]); rec=[]
    for j in range(1,nb+1):
        for k in keys:
            wr='50' if (k=='F' and R.random()<0.5) else ('1' if R.random()<0.02 else '-')
            c='cpu' if R.random()<0.95 else 'gpu'
            L.append(f'receipt {k} {c} {j} 1,2 {wr}'); rec.append((k,c,j,wr))
    for _ in range(R.choice([0,0,1,2,4])):
        t=R.choice(rec); w=R.choice([k for k in keys if k!=t[0]])
        u=t[3] if t[3]!='-' else R.choice(['1','50','99'])
        L.append(f'objection {w} {t[0]} {t[1]} {t[2]} {u}')
    base=R.choice([minimum*unit, pool//(len(keys)*3), weight*unit*5])
    ops=[f'O{i}' for i in range(1,len(keys)+1)]
    if R.random()<0.15: ops[1]=ops[0]
    for k,o in zip(keys,ops):
        a=base if R.random()<0.93 else base+R.choice([-1,1,weight*unit])
        L.append(f'stake {k} {max(0,min(a,mx))} {o}')
    for k in keys:
        if R.random()<0.97: L.append(f'synced {k}')
    if R.random()<0.3: L.append(f'quota launch {R.randrange(1,366)} 365'); 
    if R.random()<0.3: L.append(f'years launch {R.choice([0,10**12,pool//10,pool//2])}')
    L.append('state launch')
    coms=['registry','c1','c2','Z','a']
    if R.random()<0.3:
        for c in R.sample(coms,R.randrange(1,3)): L.append(f'accrued {c} {R.choice([0,0,0,1])} 0')
    openc={}; burned=0; acc=collections.Counter(); free=pool//2; stake=base*len(keys)
    for _ in range(R.randrange(1,20)):
        e=R.choice(['charge','charge','charge','collect','collected','returned','seize','close','close'])
        c=R.choice(coms)
        if e=='charge':
            b=R.choice([0,1,11,15,1001,free//100,free//3]); p=R.choice([0,1,3,7])
            L.append(f'charge {c} {b} {p}'); burned+=b//2; acc[c]+=b+p
        elif e=='collect':
            opts=[c for c in coms[1:] if acc[c] and c not in openc]
            c=R.choice(opts) if opts and R.random()<0.97 else R.choice(coms[1:])
            L.append(f'collect {c}'); openc[c]=1; acc[c]=0
        elif e in ('collected','returned'):
            c=R.choice(list(openc)) if openc and R.random()<0.97 else R.choice(coms[1:])
            L.append(f'{e} {c}'); openc.pop(c,None)
        elif e=='seize': L.append(f'seize {R.choice([0,1,base,7])}')
        else:
            br=R.choice([0,burned,burned//2,1 if burned else 0]); burned=max(0,burned-br)
            q=R.choice([0,1,1001,13698630136,10**6]); C=R.choice([0,2,4,100,3])
            L.append(f'close {q} {br} {C}')
            for v in R.sample(['v1','v2','v3','P1','a','Z','_'],R.choice([0,1,2,3,7])): L.append(f'validator {v} {R.choice([1,2,3,1000,10**17])}')
            left=C
            for v in R.sample(['v1','e1','e2','B','a'],R.choice([0,1,2,3])):
                if not left: break
                w=R.randrange(1,left+1); left-=w; L.append(f'worker {v} {w}')
    data=('\n'.join(L)+'\n').encode()
    if R.random()<0.1: data=fuzz.mutate(R,data,mx)
    return data
BIN=sys.argv[1]
def one(seed):
    d=gen(seed); o,c=ref.run(d)
    p=subprocess.run([BIN],input=d,capture_output=True,timeout=60)
    if p.stdout!=o or p.returncode!=c or p.stderr: return (seed,'DIFF')
    return (seed,o.split()[2].decode() if c else 'OK', collections.Counter(x.split()[0].decode() for x in o.splitlines()) if not c else {})
if __name__=='__main__':
    cnt=collections.Counter(); words=collections.Counter(); bad=[]; N=int(sys.argv[2])
    with Pool(8) as p:
        for r in p.imap_unordered(one,range(10**6,10**6+N),chunksize=50):
            if r[1]=='DIFF': bad.append(r[0])
            else: cnt[r[1]]+=1; words.update(r[2])
    print(N,dict(cnt),dict(words),'diffs',len(bad),sorted(bad)[:10])
