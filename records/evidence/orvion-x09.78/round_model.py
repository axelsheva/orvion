"""Модель раундов A08 после правок: четыре валидатора, одна высота, три набора весов.

Сначала хаос: сообщения теряются и приходят в любом порядке, таймеры срабатывают, узлы перезапускаются,
подпись предложения иногда отказывает, четвёртый валидатор нарушает правила.
Затем связь есть у трёх честных. Нарушитель молчит или, через раз, продолжает слать разное разным.
Проверяют: двух решений нет никогда; после возврата связи честные решают высоту.
Журнал хранит только то, что требует A08. Случайный поиск с номером, а не полный перебор.
Упрощено: все блоки верны и своевременны, запрос и ответ после возврата связи доходят, эпохи не меняются.
"""
import random, sys

N, LIMIT = 4, 10
WEIGHTS = ((1, 1, 1, 1), (40, 20, 20, 20), (30, 30, 21, 19))    # у нарушителя всегда меньше трети
W = list(WEIGHTS[0])
ORDER = []

def weights(w):
    """Очередь ведущих по правилу A08 для W шагов подряд."""
    W[:] = w
    pr = [0] * N
    ORDER.clear()
    for _ in range(sum(w)):
        pr = [a + b for a, b in zip(pr, w)]
        k = max(range(N), key=lambda i: (pr[i], -i))
        ORDER.append(k)
        pr[k] -= sum(w)

def leader(r):
    return ORDER[r % len(ORDER)]

def quorum(who):
    return 3 * sum(W[i] for i in set(who)) > 2 * sum(W)

def third(who):
    return 3 * sum(W[i] for i in set(who)) > sum(W)
HONEST = (0, 1, 2)
NIL = "пусто"

class Node:
    def __init__(self, i, rules):
        self.i, self.rules = i, rules
        self.sent, self.lock, self.valid = {}, None, None        # журнал: свои сообщения, блокировка, решение
        self.polka, self.entry, self.decided = {}, (), None      # кворумы предголосов, сертификат входа
        self.disk_r, self.bodies = 0, set()                     # тела своих и сохранённых блоков
        self.refuse = False                                      # подпись предложения отказывает
        self.restart()

    def restart(self):
        self.r = self.disk_r
        self.votes = {}                                          # (вид, раунд) -> {валидатор: значение}
        self.props, self.seen = {}, set(self.bodies)
        self.timers, self.asked, self.known, self.mute = set(), set(), set(), set()
        for (kind, r), v in self.sent.items():
            self.store(self.i, kind, r, v)
        for r, (v, who) in self.polka.items():
            for w in who:
                self.store(w, "предголос", r, v)
        for m in self.entry:
            self.store(*m)
        if ("предложение", self.r) not in self.sent and leader(self.r) != self.i:
            self.timers.add(("предложение", self.r))

    def store(self, who, kind, r, v):
        if kind == "предложение":
            self.props.setdefault(r, v)
            self.seen.add(v[0])
        else:
            self.votes.setdefault((kind, r), {}).setdefault(who, v)

    def quorum(self, kind, r):
        """Значение с кворумом, True для кворума за разное, иначе None."""
        got = self.votes.get((kind, r), {})
        for v in set(got.values()):
            if quorum(w for w, x in got.items() if x == v):
                return v
        return True if quorum(got) else None

    def say(self, out, kind, r, v):
        """Правило подписи: одно сообщение на раунд и вид, журнал раньше отправки."""
        if (kind, r) in self.sent or r < self.disk_r:
            return
        self.disk_r = r
        self.sent[kind, r] = v
        self.store(self.i, kind, r, v)
        out.append(((self.i, kind, r, v),))

    def enter(self, out, r, cert):
        self.r = r
        self.entry = tuple(cert)
        self.timers = {("предложение", r)} if leader(r) != self.i else set()
        if self.rules["сертификат"]:
            out.append(self.entry)

    def receive(self, bundle, out):
        """Один голос или набор. Предел r + 10 только у отдельных сообщений."""
        if bundle in self.known:
            return                                               # то же сообщение второй раз ничего не меняет
        whole = {(kind, r, v) for _, kind, r, v in bundle}
        one_value = len(whole) == 1 and bundle[0][3] != NIL and quorum(m[0] for m in bundle)
        if len(bundle) > 1 and one_value and self.rules["замена"]:
            for who, kind, r, v in bundle:                       # кворум за один блок считают целиком
                self.votes.setdefault((kind, r), {})[who] = v
        for who, kind, r, v in bundle:
            if kind == "тело":
                self.seen.add(v)
                continue
            if kind == "запрос" and r == "тело":
                if v in self.seen:
                    out.append(((self.i, "тело", 0, v),))
                continue
            if kind == "запрос":
                if r in self.polka:
                    v, voters = self.polka[r]
                    out.append(tuple((w, "предголос", r, v) for w in voters))
                continue
            if len(bundle) == 1 and r > self.r + LIMIT:
                return
            self.store(who, kind, r, v)
            self.known.add(bundle)
        self.step(out)

    def step(self, out):
        while self.decided is None and self.once(out):
            pass

    def once(self, out):
        r = self.r
        for (kind, q) in list(self.votes):
            v = self.quorum("голос", q)
            if v not in (None, True, NIL):
                if v in self.seen:
                    self.decided = (v, q)
                    return False
                self.ask(out, "тело", v)
        later = {}
        for (kind, q), got in self.votes.items():
            if q > r:
                later.setdefault(q, {}).update({(w, kind): (w, kind, q, v) for w, v in got.items()})
        for q, (v, _) in self.props.items():
            if q > r and self.rules["предложение в счёт"]:
                later.setdefault(q, {})[q % N, "предложение"] = (q % N, "предложение", q, (v, _))
        for q in sorted(later, reverse=True):
            one = {}
            for (w, _), m in later[q].items():
                one.setdefault(w, m)                             # по одному голосу валидатора
            if third(one):
                self.enter(out, q, one.values())
                return True
        if leader(r) == self.i and r not in self.mute and ("предложение", r) not in self.timers and ("предложение", r) not in self.sent and ("предголос", r) not in self.sent:
            if self.refuse:
                self.refuse = False
                if self.rules["таймер при отказе"]:
                    self.timers.add(("предложение", r))
                    return False
                self.mute.add(r)                                 # раунд ведущего без таймера
                return False
            v = self.valid or (f"B{self.i}.{r}", None)
            self.bodies.add(v[0])
            self.say(out, "предложение", r, v)
            return True
        if r in self.props and ("предголос", r) not in self.sent:
            v, vr = self.props[r]
            if vr is None:
                ok = self.lock is None or self.lock[0] == v
            elif vr < r and self.quorum("предголос", vr) == v:
                ok = self.lock is None or self.lock[1] <= vr or self.lock[0] == v
            else:
                ok = None
                self.ask(out, vr, None)
            if ok is not None:
                self.say(out, "предголос", r, v if ok else NIL)
                return True
        for (kind, q) in list(self.votes):
            v = self.quorum("предголос", q) if kind == "предголос" else None
            if v not in (None, True, NIL) and q not in self.polka and q <= r:
                if q == r and ("предголос", r) not in self.sent:
                    continue
                if q == r and v not in self.seen:
                    self.ask(out, "тело", v)
                    self.timers |= {("предголоса", r)} if ("голос", r) not in self.sent else set()
                    continue
                if v in self.seen:
                    self.bodies.add(v)
                who = [w for w, x in self.votes["предголос", q].items() if x == v]
                self.polka[q] = (v, who)
                out.append(tuple((w, "предголос", q, v) for w in who))
                if q == r or self.rules["ранний кворум"] and (self.valid is None or q > self.valid[1]):
                    self.valid = (v, q)                          # после правки меняет только текущий раунд
                if q == r:
                    if ("голос", r) not in self.sent:
                        self.lock = (v, r)
                        self.say(out, "голос", r, v)
                return True
        if ("предголос", r) in self.sent and ("голос", r) not in self.sent:
            v = self.quorum("предголос", r)
            if v == NIL:
                self.say(out, "голос", r, NIL)
                return True
            if v is not None:
                self.timers.add(("предголоса", r))
        if self.quorum("голос", r) is not None:
            self.timers.add(("голоса", r))
        return False

    def ask(self, out, what, v):
        if (what, v) not in self.asked:
            self.asked.add((what, v))
            out.append(((self.i, "запрос", what, v),))

    def fire(self, timer, out):
        self.timers.discard(timer)
        kind, r = timer
        if r != self.r or self.decided:
            return
        if kind == "предложение":
            self.say(out, "предголос", r, NIL)
        elif kind == "предголоса":
            self.say(out, "голос", r, NIL)
        else:
            self.enter(out, r + 1, [(w, "голос", r, v) for w, v in self.votes["голос", r].items()])
        self.step(out)

    def repeat(self):
        sent = self.sent.items()
        if self.rules["повтор"] == "последние":
            sent = [x for x in sent if x[0][1] == self.r]
        out = [((self.i, kind, r, v),) for (kind, r), v in sent]
        out += [((self.i, "запрос", q, v),) for q, v in sorted(self.asked, key=str)]
        if self.polka:
            q = max(self.polka)
            v, who = self.polka[q]
            out.append(tuple((w, "предголос", q, v) for w in who))
        if self.rules["сертификат"] and self.entry:
            out.append(self.entry)
        return out

def run(seed, rules, chaos):
    rnd = random.Random(seed)
    weights(WEIGHTS[seed % 3])
    nodes = [Node(i, rules) for i in HONEST]
    net = []
    def post(src, bundles):
        net.extend((dst, b) for b in bundles for dst in HONEST if dst != src)
    for n in nodes:
        out = []; n.step(out); post(n.i, out)
    cut = rnd.choice((None, 0, 1, 2))                            # один честный отрезан надолго
    drop = rnd.choice((0.05, 0.3, 0.6))
    crash = rnd.choice((0.0, 0.01, 0.05))
    hurry = 0.30 if seed % 4 else 0.60                           # чаще таймеры — длиннее разрыв
    if seed % 4 == 0:
        cut, drop = seed // 4 % 3, 0.05
    for _ in range(chaos):
        x = rnd.random()
        if x < crash:
            rnd.choice(nodes).restart()
        elif x < crash + 0.12:                                   # нарушитель: любой голос любому
            r = max(n.r for n in nodes) + rnd.choice((-1, 0, 0, 0, 1))
            known = [p[0] for n in nodes for p in n.props.values()] + [NIL, NIL]
            m = (3, rnd.choice(("предголос", "голос")), max(r, 0), rnd.choice(known))
            net.append((rnd.choice(HONEST), (m,)))
            if leader(r) == 3:
                net.append((rnd.choice(HONEST), ((3, "предложение", r, (rnd.choice("XY"), None)),)))
        elif x < crash + 0.13:
            rnd.choice(nodes).refuse = True
        elif x < crash + hurry or not net:
            ready = [(n, t) for n in nodes if n.i != cut for t in sorted(n.timers)]
            if ready:
                n, t = rnd.choice(ready)
                out = []; n.fire(t, out); post(n.i, out)
        else:
            dst, b = net.pop(rnd.randrange(len(net)))
            if dst != cut and rnd.random() > drop:
                out = []; nodes[dst].receive(b, out); post(dst, out)
        if len({n.decided[0] for n in nodes if n.decided}) > 1:
            return "два решения", nodes, 0
    gap = max(n.r for n in nodes) - min(n.r for n in nodes)
    if rules["перезапуск"]:
        for n in nodes:
            n.restart()
    net.clear()
    for n in nodes:
        n.refuse = seed // 24 % 2 == 1                           # первая подпись предложения откажет
    for _ in range(60):                                          # связь есть, три честных на ней
        for n in nodes:
            out = []; n.step(out); post(n.i, out + n.repeat())
        if seed // 12 % 2:                                       # нарушитель продолжает
            for q in range(min(n.r for n in nodes), max(n.r for n in nodes) + 1):
                known = [n.props[q][0] for n in nodes if q in n.props] + [NIL]
                for dst in HONEST:
                    for kind in ("предголос", "голос"):
                        net.insert(rnd.randrange(len(net) + 1), (dst, ((3, kind, q, rnd.choice(known)),)))
        while net:
            dst, b = net.pop(0)
            out = []; nodes[dst].receive(b, out); post(dst, out)
        done = [n for n in nodes if n.decided]
        if len({n.decided[0] for n in done}) > 1:
            return "два решения", nodes, gap
        if done:                                                 # остальным отправят сертификат высоты
            return "решено", nodes, gap
        for n in nodes:                                          # таймеры длиннее доставки, срабатывают у всех
            for t in sorted(n.timers):
                out = []; n.fire(t, out); post(n.i, out)
    return "стоит", nodes, gap

runs = int(sys.argv[1]) if len(sys.argv) > 1 else 900
first = int(sys.argv[2]) if len(sys.argv) > 2 else 0          # номер первого прогона
NEW = dict(сертификат=True, повтор="все", перезапуск=True, замена=True)
NEW["таймер при отказе"] = True
NEW["ранний кворум"] = NEW["предложение в счёт"] = False
CASES = {
    "A08 после правок": NEW,
    "A08 до правок": {**NEW, "сертификат": False, "замена": False, "ранний кворум": True, "предложение в счёт": True},
    "после правок, но без сертификата раунда": {**NEW, "сертификат": False},
    "после правок, но первый голос автора остаётся": {**NEW, "замена": False},
    "после правок, но без таймера при отказе подписи": {**NEW, "таймер при отказе": False},
    "без сертификата, повтор только последних сообщений": {**NEW, "сертификат": False, "повтор": "последние"},
}
for name, rules in CASES.items():
    total, far, stuck = {}, 0, []
    for seed in range(first, first + runs):
        what, nodes, gap = run(seed, rules, 200 + seed % 5 * 400)
        total[what] = total.get(what, 0) + 1
        far += gap > LIMIT
        if what == "стоит":
            stuck.append((gap, seed, [n.r for n in nodes]))
    print(f"{name}: {total}; разрыв больше {LIMIT} раундов: {far}; первый случай остановки (разрыв, номер, раунды): {min(stuck, default=None)}")
    if rules is NEW:
        assert set(total) == {"решено"}
    assert "два решения" not in total
