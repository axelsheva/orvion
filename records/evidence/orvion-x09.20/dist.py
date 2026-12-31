import subprocess,time,re,threading,os,shutil,tempfile,sys,random
P=shutil.which("chronyd") or next(p for p in ("/usr/sbin/chronyd","/opt/homebrew/sbin/chronyd") if os.path.exists(p))
LOG=len(sys.argv)>1
res={}
def poll(s,limit):
    d=tempfile.mkdtemp()
    extra=[f"logdir {d}","log measurements"] if LOG else []
    a=time.monotonic()
    t=subprocess.run([P,"-Q","-t","10",*extra,f"server {s} iburst nts maxsamples 4",*limit],capture_output=True,text=True).stderr
    f=re.search(r"wrong by (\S+)",t)
    m=[]
    if LOG:
        try:
            for l in open(d+"/measurements.log"):
                c=l.split()
                if len(c)>14 and c[0][:2]=="20": m.append((c[11],c[12],c[13],c[14]))  # offset peer del, disp, root del
        except OSError: pass
    return f and float(f[1])*1000, time.monotonic()-a, m
def one(s):
    end=time.monotonic()+int(os.environ.get("SEC","95"))
    while time.monotonic()<end:
        for name,limit in random.sample([("0.09",["maxdistance 0.09"]),("3",[])],2):
            r=poll(s,limit); res.setdefault((s[:8],name),[]).append(r)
ts=[threading.Thread(target=one,args=(s,)) for s in ("ptbtime1.ptb.de","nts.netnod.se")]
[t.start() for t in ts];[t.join() for t in ts]
for k,v in sorted(res.items()):
    print(k,"отказов",sum(r[0] is None for r in v),"из",len(v)," ".join(f"{r[0]:+.0f}" if r[0] is not None else "НЕТ" for r in v))
    if LOG:
        for r in v: 
            if r[0] is None: print("   ",r[2])
