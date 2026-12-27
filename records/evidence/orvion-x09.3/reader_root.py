exec(open('reader_tree.py').read().split('def party')[0])
def party(o,free):
    s={("balance",o,"main",n):0 for n in ("free","reserved","order_reserved","pledged","accrued_fee")}
    s[("balance",o,"main","free")]=free; return s
A=party("A",75);A[("spent","A","main","K1")]="X";B=party("B",32)
SA={("burned","A"):0};SB={("burned","B"):0}
for n,s,sv in (("A",A,SA),("B",B,SB)):
    r=root(mk(s)); c=h(T(STATE),(1).to_bytes(4,"big"),h(T(RNG),enc(n,""),r),root(mk(sv)))
    print(n,r.hex()[:8],r.hex()[-6:],"committee",c.hex()[:8],c.hex()[-6:])
def sibs(L,key,d=0):
    if len(L)<=1: return [],(L[0] if L else None)
    i=sum(1 for x in L if x[0][d]=="0"); parts=(L[:i],L[i:]); b=int(key[d])
    s,e=sibs(parts[b],key,d+1); return [root(parts[1-b],d+1)]+s,e
def verify(r,kb,kp,end,sib,val=None):
    d=len(sib)
    if d>256: return False
    if val is None:
        if end is not None and (end[1]==kp or end[0][:d]!=kb[:d]): return False
    elif end is None or (end[1],end[2])!=(kp,val): return False
    x=bytes(32) if end is None else h(T(LEAF),end[1],end[2])
    for i in reversed(range(d)): x=h(T(NODE),sib[i],x) if kb[i]=="1" else h(T(NODE),x,sib[i])
    return x==r
rnd=random.Random(1); acc=tries=0
for st in (A,B,SA,{("burned",str(i)):i for i in range(40)}):
    L=mk(st); r=root(L)
    cands=[sibs(L,x[0]) for x in L]+[sibs(L,format(rnd.getrandbits(256),"0256b")) for _ in range(200)]
    for k in L:
        for sib,end in cands:
            for cut in range(len(sib)+1):
                for e in (end,None):
                    tries+=1; acc+=verify(r,k[0],k[1],e,sib[:cut])
        # internal node hash presented as emptiness handled by e=None above
print("absence forgeries of existing keys: tries",tries,"accepted",acc)
# service key "proved absent" through the range tree (if verifier allows row bounds for it)
L=mk(A); kp=h(T(KEY),enc("burned","A")); kb=bits(kp); s,e=sibs(L,kb)
print("burned absent via range tree verifies against range root:",verify(root(L),kb,kp,e,s))
