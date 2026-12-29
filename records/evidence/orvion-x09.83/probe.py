"""Проба orvion-x09.83: цена создания части разных размеров и группы в часть из нулей и без них.

python3 probe.py <новый каталог на проверяемом диске> — около 20 секунд, каталог удаляет сам.
"""
import os,time,sys
d=sys.argv[1]; os.mkdir(d); os.chdir(d)
M=1<<20; ms=lambda t:f"{t*1000:.1f}"
def q(v): v=sorted(v); return f"p50 {ms(v[len(v)//2])} max {ms(v[-1])}"
print("load", open("/proc/loadavg").read().split()[:3], open("/proc/pressure/io").read().split("\n")[0])
dfd=os.open(".",os.O_RDONLY)
def create(n,zeros=True):
    t=time.perf_counter(); f=os.open("p",os.O_RDWR|os.O_CREAT|os.O_EXCL)
    if zeros: os.write(f,bytes(n))
    else: os.posix_fallocate(f,0,n)
    os.fsync(f); os.fsync(dfd); return f,time.perf_counter()-t
res={}
for _ in range(20):
    for n in (64,32,16,8):
        f,t=create(n*M); os.close(f); os.unlink("p"); res.setdefault(f"zeros {n}",[]).append(t)
for _ in range(20):
    f,t=create(64*M,False); os.close(f); os.unlink("p"); res.setdefault("fallocate 64",[]).append(t)
for n,v in res.items(): print(f"create {n} MiB:",q(v))
g=os.urandom(1208320)
for zeros in (True,False):
    f,t=create(64*M,zeros); v=[]
    for i in range(50):
        s=time.perf_counter(); os.pwrite(f,g,i*len(g)); os.fdatasync(f); v.append(time.perf_counter()-s)
    small=[]
    for i in range(300):
        s=time.perf_counter(); os.pwrite(f,g[:4096],50*len(g)+i*4096); os.fdatasync(f); small.append(time.perf_counter()-s)
    print("zeros" if zeros else "fallocate","create",ms(t),"| group 1.2 MB",q(v),"| 4 KiB",q(small)); os.close(f); os.unlink("p")
print("load", open("/proc/loadavg").read().split()[:3]); os.chdir("/"); os.rmdir(d)
