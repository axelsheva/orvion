"""Ручной пример корня для A и B из C1. Запись байтов учебная, настоящую задаёт orvion-x09.5."""
import hashlib, random, time

def H(tag, *parts):
    h = hashlib.sha256(bytes([tag]))
    for p in parts:
        h.update(p)
    return h.digest()

def enc(*fields):  # учебная запись: длина и байты каждого поля
    return b"".join(len(b).to_bytes(2, "big") + b for b in (str(f).encode() for f in fields))

EMPTY = bytes(32)
LEAF, NODE, KEY, VALUE, RANGE, STATE = range(6)

def leaves(state):
    return {H(KEY, enc(*k)): H(VALUE, enc(v)) for k, v in state.items()}

def bit(path, i):
    return path[i // 8] >> (7 - i % 8) & 1

def tree(ls, d=0):
    if not ls:
        return EMPTY
    if len(ls) == 1:
        (p, v), = ls.items()
        return H(LEAF, p, v)
    side = ({}, {})
    for p, v in ls.items():
        side[bit(p, d)][p] = v
    return H(NODE, tree(side[0], d + 1), tree(side[1], d + 1))

def prove(ls, path, d=0):
    """Соседи сверху вниз и то, чем кончается путь: пусто или один лист."""
    if len(ls) <= 1:
        return [], next(iter(ls.items()), None)
    side = ({}, {})
    for p, v in ls.items():
        side[bit(p, d)][p] = v
    b = bit(path, d)
    sib, end = prove(side[b], path, d + 1)
    return [tree(side[1 - b], d + 1)] + sib, end

def check(root, path, value, proof):
    """value=None: доказательство отсутствия. path — путь искомого ключа, а не найденного листа."""
    sib, end = proof
    if len(sib) > 256:
        return False
    if value is not None:
        if end != (path, value):
            return False
    elif end is not None and (end[0] == path or any(bit(end[0], i) != bit(path, i) for i in range(len(sib)))):
        return False
    h = EMPTY if end is None else H(LEAF, *end)
    for i in reversed(range(len(sib))):
        h = H(NODE, sib[i], h) if bit(path, i) else H(NODE, h, sib[i])
    return h == root

def state_root(ranges, service):
    """Корень комитета: диапазоны по возрастанию начала, под каждым своё дерево, затем служебное дерево."""
    return H(STATE, len(ranges).to_bytes(4, "big"),
             *(H(RANGE, enc(start, end), tree(leaves(s))) for start, end, s in sorted(ranges, key=lambda r: r[0])),
             tree(leaves(service)))

NAMES = ("free", "reserved", "order_reserved", "pledged", "accrued_fee")
def party(owner, free):
    s = {("balance", owner, "main", n): 0 for n in NAMES}
    s["balance", owner, "main", "free"] = free
    return s

A = party("A", 75); A["spent", "A", "main", "K1"] = "X"
B = party("B", 32)
SA, SB = {("burned", "A"): 0}, {("burned", "B"): 0}  # сжигание ведёт комитет, а не диапазон

def shape(ls, name, d=0, pre=""):
    if len(ls) <= 1:
        print(f"  {pre or '-':<6} {'/'.join(name[next(iter(ls))]) if ls else 'пусто'}")
        return
    for b in (0, 1):
        shape({p: v for p, v in ls.items() if bit(p, d) == b}, name, d + 1, pre + str(b))

for who, s in (("A", A), ("B", B)):
    ls = leaves(s); root = tree(ls)
    print(who, "пар", len(s), "корень дерева", root.hex())
    shape(ls, {H(KEY, enc(*k)): k for k in s})
    for _ in range(100):  # порядок записи не влияет
        items = list(s.items()); random.shuffle(items)
        assert tree(leaves(dict(items))) == root
    for k, v in s.items():  # каждый ключ доказан, замена значения меняет корень
        p, val = H(KEY, enc(*k)), H(VALUE, enc(v))
        proof = prove(ls, p)
        assert check(root, p, val, proof) and not check(root, p, None, proof)
        assert not check(root, p, H(VALUE, enc("другое")), proof)
        assert tree(leaves({**s, k: "другое"})) != root
    for i in range(1000):  # отсутствие доказано и не выдаёт себя за наличие
        p = H(KEY, enc("spent", who, "main", f"нет{i}")); proof = prove(ls, p)
        assert check(root, p, None, proof) and not check(root, p, H(VALUE, enc("X")), proof)
    missing = H(KEY, enc("spent", who, "main", "K2")); sib, end = prove(ls, missing)
    print("  нет ключа K2: соседей", len(sib), "конец пути", "пусто" if end is None else "чужой лист")
for who, s, sv in (("A", A, SA), ("B", B, SB)):
    root = state_root([(who, "", s)], sv)
    print("корень комитета", who, root.hex())
    assert state_root([(who, "", s)], {("burned", who): 1}) != root       # сжигание входит в корень
two = [("A", "B", A), ("B", "", B)]                                       # комитет с двумя диапазонами
assert state_root(two, SA) == state_root(two[::-1], SA)

# Подделка: выдать существующий ключ за отсутствующий, показав честный путь к чужому листу.
ls = leaves(A); root = tree(ls); forged = 0
for p in ls:
    for q in ls:
        if p != q:
            assert not check(root, p, None, prove(ls, q)); forged += 1
print("подделок отсутствия отвергнуто", forged)
for n in (10_000, 100_000):
    ls = leaves({("balance", str(i), "main", "free"): i for i in range(n)})
    t = time.perf_counter(); tree(ls); dt = time.perf_counter() - t
    print(f"полный пересчёт {n} пар на Python: {dt:.2f} с; наибольшее число соседей в 200 путях:",
          max(len(prove(ls, p)[0]) for p in random.Random(1).sample(sorted(ls), 200)) if n == 10_000 else "не считали")
print("все проверки прошли")
