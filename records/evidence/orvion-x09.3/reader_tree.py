import hashlib,random
h=lambda *p: hashlib.sha256(b"".join(p)).digest()
def enc(*f): return b"".join(len(str(x).encode()).to_bytes(2,"big")+str(x).encode() for x in f)
T=lambda i:bytes([i]); LEAF,NODE,KEY,VAL,RNG,STATE=range(6)
def bits(p): return format(int.from_bytes(p,"big"),"0256b")
def mk(st): return sorted((bits(h(T(KEY),enc(*k))),h(T(KEY),enc(*k)),h(T(VAL),enc(v))) for k,v in st.items())
def root(L,d=0):
    if not L: return bytes(32)
    if len(L)==1: return h(T(LEAF),L[0][1],L[0][2])
    i=sum(1 for x in L if x[0][d]=="0")
    return h(T(NODE),root(L[:i],d+1),root(L[i:],d+1))
def party(o,free,burn=True):
    s={("balance",o,"main",n):0 for n in ("free","reserved","order_reserved","pledged","accrued_fee")}
    s[("balance",o,"main","free")]=free
    if burn: s[("burned",o)]=0
    return s
A=party("A",75);A[("spent","A","main","K1")]="X";B=party("B",32)
ra,rb=root(mk(A)),root(mk(B)); print("A",ra.hex()[:8],ra.hex()[-6:],"B",rb.hex()[:8],rb.hex()[-6:])
c=h(T(STATE),(2).to_bytes(4,"big"),h(T(RNG),enc("A","B"),ra),h(T(RNG),enc("B",""),rb));print("committee",c.hex()[:16])
A2=party("A",75,False);A2[("spent","A","main","K1")]="X"
print("A without burned (as ADR table says)",root(mk(A2)).hex()[:8],"B",root(mk(party("B",32,False))).hex()[:8])
# forgery: verifier that takes directions from the presented leaf path and checks only ADR's listed items
L=mk(A)
def sibs(L,key,d=0):
    if len(L)<=1: return []
    i=sum(1 for x in L if x[0][d]=="0")
    parts=(L[:i],L[i:]); b=int(key[d])
    return [root(parts[1-b],d+1)]+sibs(parts[b],key,d+1)
def verify(r,K,end,sib,dirs):
    x=h(T(LEAF),end[1],end[2])
    for i in reversed(range(len(sib))):
        x=h(T(NODE),sib[i],x) if dirs[i]=="1" else h(T(NODE),x,sib[i])
    return x==r
K=L[0]  # existing key
other=L[-1]
print("forge absence of existing key, dirs from other leaf:",verify(ra,K,other,sibs(L,other[0]),other[0]),
      "; dirs from K:",verify(ra,K,other,sibs(L,other[0]),K[0]))
