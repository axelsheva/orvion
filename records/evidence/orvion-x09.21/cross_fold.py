"""Опыт проверяющего: обе программы orvion-x09.79 на одних и тех же неверных и верных журналах.
python3 cross_fold.py <папка копии>"""
import sys, os, json, io, contextlib
root = os.path.abspath(sys.argv[1]); ev = root + "/records/evidence/orvion-x09.79"
sys.path.insert(0, ev); sys.dont_write_bytecode = True
import importlib.util
def load(name, p):
    s = importlib.util.spec_from_file_location(name, p); m = importlib.util.module_from_spec(s); s.loader.exec_module(m); return m
A = load("author79", ev + "/author.py"); R = load("reader79", ev + "/reader.py")
code = {n: c for n, (c, _) in A.data.items()}; name = {c: n for n, c in code.items()}
rows = []
def author_state(rs):
    try:
        es = [(name[k], A.read(A.Frame.data[name[k]], d)) for k, d in rs]
        return A.told(A.fold(es)) if es else A.told(A.fold([]))
    except (A.Lost, A.Refuse) as e: return "утрачен: " + str(e)
def reader_state(rs):
    try: return R.state_json(REAL(rs).state())
    except R.Lost as e: return "утрачен: " + str(e)
REAL = R.fold; pend = []
def spy(rs):
    rs = list(rs); pend.append(rs); return REAL(rs)
def label(c, what, old=R.check):
    global pend
    for rs in pend: rows.append(("reader", what, rs))
    pend = []; old(c, what)
norm = lambda s: s if isinstance(s, str) else json.loads(json.dumps(s))
S = json.load(open(root + "/docs/d2/format-votes-samples.json"))
byno = {}
for n, s in S["образцы"].items():
    b = bytes.fromhex(s["hex"])
    if n[0].isdigit(): byno[int.from_bytes(b[4:12], "big")] = (int.from_bytes(b[4:12], "big"), b[12], b[13:-32])
R.fold = spy; R.check = label
R.nelzya(byno)
# журналы автора: перехватываем fold в его check
R.fold = REAL
aj = []; orig = A.fold
def afold(es):
    es = list(es); aj.append(es); return orig(es)
A.fold = afold
with contextlib.redirect_stdout(io.StringIO()): A.check()
A.fold = orig
for i, es in enumerate(aj): rows.append(("author", str(i), [(code[k], A.Frame.data[k].put(d)) for k, d in es]))
diff = 0; lost = 0
for who, what, rs in rows:
    a, r = norm(author_state(rs)), norm(reader_state(rs))
    same = (isinstance(a, str) and isinstance(r, str)) or a == r
    lost += isinstance(a, str); diff += not same
    if who == "reader" or not same or isinstance(a, str):
        print("РАВНО" if same else "РАЗНО", who, what, "|", a if isinstance(a, str) else "состояние", "|", r if isinstance(r, str) else "состояние")
print("журналов", len(rows), "из reader", sum(w == "reader" for w, *_ in rows), "из author", len(aj), "утрачен у обеих или у первой", lost, "различий", diff)
