"""Опыт проверяющего: места свёртки, которых нет в опубликованных состояниях.
python3 edge_fold.py <папка копии>"""
import sys, os, json, importlib.util
root = os.path.abspath(sys.argv[1]); ev = root + "/records/evidence/orvion-x09.79"; sys.path.insert(0, ev); sys.dont_write_bytecode = True
def load(n, p):
    s = importlib.util.spec_from_file_location(n, p); m = importlib.util.module_from_spec(s); s.loader.exec_module(m); return m
A = load("author79", ev + "/author.py"); R = load("reader79", ev + "/reader.py")
name = {c: n for n, (c, _) in A.data.items()}
by, kinds = {}, {}
for n, s in json.load(open(root + "/docs/d2/format-votes-samples.json"))["образцы"].items():
    b = bytes.fromhex(s["hex"]); r = (b[12], b[13:-32])
    if n[0].isdigit(): by[int.from_bytes(b[4:12], "big")] = r
    kinds.setdefault(r[0], []).append((n, r))
def mod(r, f):
    v = R.read_rec(*r); v = f(v) or v; return r[0], R.write_rec(r[0], v)
S = by[1]
def height(r): return R.height_of(r[0], R.read_rec(*r))
def low(h): return mod(S, lambda v: v.update(первая=h))
def both(what, rs):
    a = A.told(A.fold([(name[k], A.read(A.Frame.data[name[k]], d)) for k, d in rs])); r = R.state_json(R.fold(rs).state())
    a = json.loads(json.dumps(a)); r = json.loads(json.dumps(r))
    print("РАВНО" if a == r else "РАЗНО", what, "| высота", r["высота"], "раунд", r["раунд"], "тел", len(r["тела"]), "кворум", (r["кворум"] or "нет")[:12])
    return r
q = kinds[22][0][1]; h = height(q)
def swap(v):
    v["блок"] = bytes(32) if "блок" in v else v.get("блок")
print("поля кворума", list(R.read_rec(*q)))
def other(v):
    k = "за" if "за" in v else "блок"; v[k] = bytes([7]) * 32
q2 = mod(q, other)
r1 = both("кворумы одного r: первый, второй", [low(h), q, q2]); r2 = both("кворумы одного r: обратный порядок", [low(h), q2, q])
assert r1["кворум"] != r2["кворум"]
q3 = mod(q2, lambda v: v.update(r=v["r"] + 1)); both("кворум с большим r раньше", [low(h), q3, q])
t = kinds[21][0][1]; h = height(t); assert len(both("тело дважды", [low(h), t, t])["тела"]) == 1
sg = by[5]; m = R.read_rec(*sg)["сообщение"][1]; c = kinds[23][0][1]; hc = height(c); rc = R.read_rec(*c)["r"]
def later(v):
    k, x = v["сообщение"]; v["сообщение"] = (k, {**x, "h": hc, "r": rc + 3})
x = both("раунд подписи больше сертификата", [low(hc), c, mod(sg, later)]); assert x["раунд"] == rc + 3
def early(v):
    k, y = v["сообщение"]; v["сообщение"] = (k, {**y, "h": hc, "r": 0})
both("раунд сертификата больше подписи", [low(hc), c, mod(sg, early)])
print("сертификат раунда r =", rc)
