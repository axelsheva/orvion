"""Эталон WINDOW из crates/integration-tests/src/measure/tests.rs, посчитанный без кода Rust.

Вход — папка с файлами 1.txt … 6.txt: вывод `p0 seed Y1 1000001` … `1000006`.
Очередь: событие ждёт с шага `cause_ref`, который его поставил, до своего шага.
Журнал: записи строятся заново по видам из хода и правилам A10, трасса их содержания не хранит.
"""
import hashlib, sys, math
D = sys.argv[1] + "/%d.txt"
def f(line): return dict(w.split("=", 1) for w in line.split() if "=" in w)
def run(n):
    raw = open(D % n, encoding="utf-8").read()
    body = raw[:raw.rindex("sha256=")]
    assert hashlib.sha256(body.encode()).hexdigest() == raw.split("sha256=")[-1].strip()
    lines = body.splitlines()
    ops = {f(l)["X"]: f(l) for l in lines if l.startswith("op ")}
    s0 = f([l for l in lines if l.startswith("start ")][0])
    steps = [f(l) for l in lines if l.startswith("step=")]
    # очередь: событие ждёт от шага, который его поставил, до своего шага
    last = len(steps); diff = [0] * (last + 2)
    for s in steps:
        c = 0 if s["cause_ref"] == "input" else int(s["cause_ref"])
        diff[c] += 1; diff[int(s["step"])] -= 1
    size = best = 0
    for d in diff: size += d; best = max(best, size)
    assert size == 0
    bal = {r: dict(free=int(s0[r]), res=0, pend=0) for r in "AB"}
    keys, why = set(), {}
    prep, result, cnt, total, h = {}, {}, dict(A=0, B=0, D=0), 0, int(s0["h"])
    def intent(o): return "/".join(["N", "1", "TRANSFER", o["from"], o["to"], o["m"], o["T"], o["replay_key"], "0", "Standard", "MODEL", "1"])
    def bound(x): return f"{x}/{intent(ops[x])}/1/2/5/2/A/B/D/0/0"
    for s in steps:
        kind, x, r = s["record"], s["X"], s["target"]
        if kind == "-": continue
        cnt[r] += 1; o = ops.get(x)
        if kind == "BIND": t = f"N/W/SUBMIT/R{x}/{x}/" + bound(x).split("/", 1)[1]
        elif kind == "HEIGHT": t = f"{h}/{h+1}/2"; h += 1
        elif kind == "PREPARE":
            m = int(o["m"]); prep[r, x] = m
            if o["from"] == r: keys.add((r, o["replay_key"]))
            if o["from"] == r: bal[r]["free"] -= m; bal[r]["res"] += m; t = bound(x) + f"/RESERVE/{m}"; assert bal[r]["free"] >= 0
            else: bal[r]["pend"] += m; t = bound(x) + f"/CREDIT/{m}"
        elif kind == "REFUSE":
            b = bal[r]; assert o["from"] == r
            why[x] = "REPLAY" if (r, o["replay_key"]) in keys else "INSUFFICIENT"
            assert why[x] == "REPLAY" or b["free"] < int(o["m"])
            t = bound(x) + f"/{why[x]}/{b['free']}/{b['res']}/{b['pend']}/0/0"
        elif kind == "EVIDENCE":
            t = f"{x}/A/" + ("PREPARED" if s["event"] == "PREPARED" else why[x]) + f"/{h}"
            if s["event"] == "REFUSED": result[x] = "REFUSAL/A"
        elif kind == "RESULT":
            if x not in result: result[x] = "COMPLETE" if "COMMIT:" in s["sent"] else "DEADLINE"
            t = f"{x}/{result[x]}/{h}"; result[x, "said"] = 1
        elif kind == "READ":
            st = "PENDING" if (x, "said") not in result else ("COMMIT" if result[x] == "COMPLETE" else "ABORT")
            t = f"N/W/STATUS/S_{x}_1/{x}/{o['T']}/{cnt['D']-1}/{h}/{st}"
        elif kind == "APPLY":
            m = prep.get((r, x)); b = bal[r]
            if m is None: p = "NOTHING"
            elif s["event"] == "COMMIT":
                if o["from"] == r: b["res"] -= m; p = f"DEBIT/{m}/0/0"
                else: b["pend"] -= m; b["free"] += m; p = f"CREDIT/{m}"
            else:
                if o["from"] == r: b["res"] -= m; b["free"] += m; p = f"RETURN/{m}"
                else: b["pend"] -= m; p = f"CANCEL/{m}"
            t = f"{x}/{p}"
        else: raise SystemExit(kind)
        total += len(f"1/{r}/{cnt[r]}/{cnt[r]-1}/{kind}/{t}")
    return dict(body=body, steps=last, ticks=int(steps[-1]["tick"]), queue=best, journal=total, last=lines[-1])
R = [run(n) for n in range(1, 7)]
W, T = R[:5], R[5]
def pct(v): v = sorted(v); at = lambda p: v[max(math.ceil(len(v)*p/100), 1)-1]; return f"p50={at(50)} p95={at(95)} max={v[-1]}"
out = ["window profile=I3 first=1000001 warmup_s=2 window_s=6 mark=2", "warmup cycles=2 failed=0"]
ch = ""
for i, r in enumerate(W, 1):
    ch = hashlib.sha256(f"{ch} 0 {hashlib.sha256(r['body'].encode()).hexdigest()}".encode()).hexdigest()
    if i % 2 == 0: out.append(f"mark cycles={i} sha256={ch}")
mem = [10 + (2 + i) / 2 for i in range(1, 6)]
S = sum(r["steps"] for r in W)
out += [f"minute=1 samples=5 memory_mib={sum(mem)/5:.1f}", f"torn seed=1000006 {T['last']}", "cycles whole=5 torn=1",
 "verdicts passed=5 violation=0 incomplete=0 invalid=0", f"events_per_second={S/6:.1f}",
 "steps " + pct([r["steps"] for r in W]), "ticks " + pct([r["ticks"] for r in W]), "queue_events " + pct([r["queue"] for r in W]),
 f"cpu_ms_per_1000_steps={6*250*1000/(S+T['steps']):.3f}", "memory_peak_mib=300.0", f"journal_bytes_per_x={sum(r['journal'] for r in W)/15:.1f}",
 "stable=- growth_mib=-", "exit=0 Окно действительно."]
print("\n".join(out)); print([(r["steps"], r["ticks"], r["queue"], r["journal"]) for r in R], file=sys.stderr)
