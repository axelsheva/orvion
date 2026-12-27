# ADR text rule, with parts (2 records each), directory entries, raising first-needed part and deletion.
import sys
BAD="bad"
# files: 0..5 record slots, 6 A, 7 B, 8..10 dir entries of parts
A,B,D=6,7,8
def put(t,i,v): return t[:i]+(v,)+t[i+1:]
def chain(c,x):
    n,cnt,first,prev,last=x
    for p in range(first,(cnt+1)//2):
        if c[D+p]!=1: return False
    for i in range(first*2,cnt):
        r=c[i]
        if r in (BAD,None) or r[0]!=i or r[2]!=prev: return False
        prev=r
    return prev==last
def decide(c):
    a,b=c[A],c[B]
    if a==BAD and b==BAD: return None
    if a==BAD: x=b
    elif b==BAD: x=a
    elif a==b: x=a
    elif a[0]==b[0]+1: x=a
    else: return None
    return x if chain(c,x) else None
def both(x,order=(A,B)): return [s for w in order for s in (("w",w,x),("s",(w,)))]
def program(x,var,G):
    n,cnt,first,prev,last=x
    q=[]
    if cnt>=G: return None
    p=cnt//2
    if cnt%2==0: q+=[("w",D+p,1),("w",cnt,None),("w",cnt+1,None),("s",(D+p,cnt,cnt+1))]
    rec=(cnt,var,last); y=(n+1,cnt+1,first,prev,rec)
    q+=[("w",cnt,rec),("s",(cnt,))]+both(y)+[("ans",y,cnt,rec)]
    if cnt%2==0 and p>first:     # summary is durable, raise first needed part, then delete
        z=(n+2,cnt+1,p,last,rec)
        q+=both(z)
        for k in range(first,p): q+=[("w",D+k,0)]
        q+=[("set",z)]
    return q
def run(kinds,limit,G=5,repair_on=True):
    Z=(0,0,0,None,None)
    init=(None,)*6+(Z,Z,0,0,0)
    start=(init,init,frozenset(),("boot",),(),0,0,frozenset())
    seen=set(); st=[start]; stats=dict(silent=0,stop=0,cleanstop=0); ex={}
    while st:
        s=st.pop()
        if s in seen: continue
        seen.add(s); c,d,dirty,pc,ans,var,nf,fk=s
        def nx(c2,d2,dy,pc2,ans2=ans,var2=var,nf2=nf,fk2=fk): st.append((c2,d2,frozenset(dy),pc2,ans2,var2,nf2,fk2))
        if nf<limit:
            if "power" in kinds:
                ds=[d]
                for i in dirty: ds=[put(x,i,v) for x in ds for v in ((x[i],c[i]) if i>=D else (x[i],c[i],BAD))]
                for x in ds: nx(x,x,(),("boot",),nf2=nf+1,fk2=fk|{"power"})
            if "kill" in kinds and pc[0]=="q": nx(c,d,dirty,("boot",),nf2=nf+1,fk2=fk|{"kill"})
            if "rot" in kinds and "rot" not in fk:
                for i in range(8):
                    if d[i] not in (None,BAD) and i not in dirty: nx(put(c,i,BAD),put(d,i,BAD),dirty,pc,nf2=nf+1,fk2=fk|{"rot"})
        if pc[0]=="boot":
            x=decide(c)
            if x is None:
                stats["stop"]+=1
                if not fk&{"rot","err"}: stats["cleanstop"]+=1; ex.setdefault("cleanstop",(c,d,fk))
                continue
            n,cnt,first=x[:3]
            if any(i>=cnt or (i>=first*2 and c[i]!=r) for i,r in ans):
                stats["silent"]+=1; ex.setdefault("silent",(c,d,fk,x,ans)); continue
            q=[]
            if repair_on:
                q.append(("s",tuple(range(8))))
                if c[A]==BAD: order=(A,B)
                elif c[B]==BAD: order=(B,A)
                elif c[A][0]==c[B][0]+1: order=(A,B)
                else: order=(B,A)
                q+=both(x,order)
            else:
                for w in (A,B):
                    if c[w]!=x: q+=both(x,(w,))
            q+=[("w",D+k,0) for k in range(first)]
            # what was accepted may be answered again
            q+=[("ansx",x)]
            nx(c,d,dirty,("q",tuple(q),x),var2=(var+1)%2)
        else:
            _,q,x=pc
            if not q:
                p=program(x,var,G)
                if p: nx(c,d,dirty,("q",tuple(p),x))
                continue
            op,q2=q[0],q[1:]
            def cont(x2=x): return ("q",q2,x2)
            if op[0]=="w": nx(put(c,op[1],op[2]),d,dirty|{op[1]},cont())
            elif op[0]=="s":
                mine=[i for i in op[1] if i in dirty]
                d2=d
                for i in mine: d2=put(d2,i,c[i])
                nx(c,d2,dirty-set(mine),cont())
                if "err" in kinds and nf<limit and mine:
                    ds=[d]
                    for i in mine: ds=[put(y,i,v) for y in ds for v in ((y[i],) if i>=D else (y[i],BAD))]
                    for y in ds: nx(c,y,dirty-set(mine),("boot",),nf2=nf+1,fk2=fk|{"err"})
            elif op[0]=="set": nx(c,d,dirty,cont(op[1]))
            elif op[0]=="ans":
                nx(c,d,dirty,cont(op[1]),ans2=ans+((op[2],op[3]),) if (op[2],op[3]) not in ans else ans)
            else:
                if x[1] and (x[1]-1,x[4]) not in ans:
                    nx(c,d,dirty,cont(),ans2=tuple(sorted(ans+((x[1]-1,x[4]),),key=repr)))
                else: nx(c,d,dirty,cont())
    return len(seen),stats,ex
lim=int(sys.argv[1]); G=int(sys.argv[2])
for rep in (True,False):
  for kinds in (("kill","power"),("kill","power","rot"),("kill","power","err"),("kill","power","err","rot")):
    n,s,ex=run(kinds,lim,G,rep)
    print("text" if rep else "old ",kinds,n,s,flush=True)
    if rep:
        for k,v in ex.items(): print("   ",k,v)
