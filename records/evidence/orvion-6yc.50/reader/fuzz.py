# Random inputs for the calendar, bond and right parts: compares ref.py with a t07 binary.
# usage: python3 fuzz.py <path to t07> [count] [first seed]
import collections, copy, random, subprocess, sys
from multiprocessing import Pool
sys.dont_write_bytecode = True
import ref

M18 = 999999999999999999
DAY = 86400

def profile(R):
    mx = M18 if R.random() < 0.85 else R.choice([1000, 10**6, 10**9, 10**12])
    unit = R.choice([1, 1, 10, 1000000 if mx >= 10**6 else 1])
    weight = R.choice([1, 2, 10, 1000 if mx >= 1000 else 1])
    minimum = weight * R.choice([1, 1, 1, 2, 3])
    pool = min(mx, 10**14)
    P = dict(unit=unit, max=mx, pool=pool, batch=min(100, mx), sample=2 if mx >= 2 else 1,
             alpha=R.choice(['7/10', '7/10', '0/1', '1/1', '1/3']), beta=R.choice(['1/2', '1/2', '0/1', '1/1', '2/3']),
             weight=weight, minimum=minimum, price=min(170, mx))
    return P, ['orvion-economy 1'] + [f'profile {k} {v}' for k, v in P.items()]

def runs(L):
    return ref.run(('\n'.join(L) + '\n').encode())

def take(R, L, new, keep=0.03):
    """append new lines; a refused prefix is kept rarely (and then ends the input)"""
    o, c = runs(L + new)
    if c == 0:
        L += new
        return True, False
    if R.random() < keep:
        L += new
        return True, True
    return False, False

def gen_calendar(R, P, L):
    mx = P['max']
    cap = lambda v: max(0, min(v, mx))
    first = R.choice([1, 1, 2, 5, 5, 363, 364, 365, 366, 730, 731, 7298, 7299, 7300, R.randrange(1, 7301)])
    end = DAY * first
    T0 = max(0, end + R.choice([-DAY, -100, -2, -1, 0, 1, 100, DAY - 2, DAY - 1, DAY, DAY + 1, 3 * DAY]))
    h0 = R.choice([0, 1, 100])
    wait = R.choice([0, 0, 1, 2, 5, 600, 600])
    Sy = cap(R.choice([10**14, 10**14, 10**14, 0, 7299, 7300, 10**6, M18, 10**17, R.randrange(0, 10**15)]))
    T0, h0 = cap(T0), cap(h0)
    cal = [f'calendar {h0} {T0} {Sy} {first} {wait}']
    names = R.sample(['X', 'Y', 'Z'], R.choice([0, 1, 1, 2, 2, 3]))
    cb = {}
    for c in names:
        start = cap(max(0, R.choice([0, 0, 0, end - 1, end, end + 1, end + DAY - 1, end + DAY, end + DAY + 1, T0, end - DAY])))
        dr = cap(max(0, R.choice([0, first - 1, first - 1, first, first + 1])))
        num = R.choice([0, 0, 1, 4])
        cb[c] = cap(R.choice([0, 0, 5, 40, 1000]))
        cal.append(f'committee {c} {start} {num} {dr} {cb[c]}')
    lnames = R.sample(['L1', 'L2', 'm'], R.choice([0, 1, 1, 2, 3]))
    works = []
    for l in lnames:
        dl = cap(R.choice([0, T0, T0 + 1, max(0, T0 - 1), end, end + 1, T0 + 100, T0 + DAY, end + 2 * DAY]))
        cal.append(f'list {l} {dl}')
        for w in R.sample(['a', 'b', 'c'], R.choice([0, 1, 2, 3])):
            works.append((l, w))
            cal.append(f'work {w} {R.choice(["e1", "e2", "e3", "E"])} {cap(R.choice([1, 1, 2, 3, 7, 1000, mx if R.random() < .05 else 1]))}')
    if names and R.random() < .3:  # committee lines after lists
        i = next((i for i, x in enumerate(cal) if x.startswith('committee')), None)
        cal.append(cal.pop(i))
        if any(x.startswith('list') for x in cal) and cal[-2].startswith('list'):
            cal[-1], cal[-2] = cal[-2], cal[-1]
    burn = cap(sum(cb.values()) + R.choice([0, 0, 0, 7, 10**6]))
    if R.random() < .03:
        burn = R.choice([0, max(0, burn - 1)])
    free = cap(R.choice([10**14, 10**14, 1000, 14, 0, mx // 2]))
    wv, ww = cap(R.choice([0, 0, 1, 100, 10**9])), cap(R.choice([0, 0, 1, 50, 10**9]))
    stake = cap(R.choice([0, 100]))
    acc = []
    for c in R.sample(names + ['registry', 'Q'], R.choice([0, 0, 1, 2])):
        acc.append((c, cap(R.choice([0, 7, 6, 100])), cap(R.choice([0, 3, 9]))))
    tot = burn + free + stake + wv + ww + sum(b + p for _, b, p in acc)
    if tot > mx:
        free = max(0, free - (tot - mx))
        tot = burn + free + stake + wv + ww + sum(b + p for _, b, p in acc)
    state = f'state {tot} {burn} {free} 0 {stake} 0 0 {wv} {ww}'
    L.append(state)
    L += [f'accrued {c} {b} {p}' for c, b, p in acc]
    L += cal
    o, c = runs(L)
    if c:
        return

    h, T = h0, T0
    sent = []  # reports the committees sealed: (name, num, day, burn)
    for _ in range(R.choice([2, 4, 6, 10, 16, 24])):
        pk = dict(ref.PEEK) if runs(L)[1] == 0 else None
        if pk is None:
            return
        cl, coms = pk['cal'], pk['coms']
        kind = R.choice(['block'] * 7 + ['charge'] * 3 + ['seal'] * 3 + ['collect', 'collected', 'returned', 'boundary', 'close', 'seize'])
        for attempt in range(6):
            sealed = None
            if kind == 'charge':
                c = R.choice(names + ['registry', 'registry', 'Q'])
                b = cap(R.choice([0, 1, 2, 11, 10**6, R.randrange(0, 1000)]))
                new = [f'charge {c} {b} {cap(R.choice([0, 3, 100]))}']
            elif kind == 'seal':
                if not names:
                    break
                c = R.choice(names)
                d = coms.get(c) or dict(start=0, nc=0, dc=0, burn=0)
                fin = R.choice([T // DAY, T // DAY, T // DAY, T // DAY + 1, max(0, T // DAY - 1), d['dc'] + 1, d['dc']])
                t = cap(fin * DAY + R.choice([0, 0, 1, DAY - 1]))
                if R.random() < .25:
                    new = [f'seal {c} {t}']
                else:
                    sealed = (c, d['nc'] + R.choice([1] * 12 + [0, 2]), t // DAY if R.random() < .93 else cap(t // DAY + 1),
                              cap(d['burn'] + R.choice([0] * 14 + [1])))
                    new = [f'seal {c} {t} {sealed[1]} {sealed[2]} {sealed[3]}']
            elif kind in ('collect', 'collected', 'returned'):
                c = R.choice(sorted(pk['open']) if pk['open'] and kind != 'collect' and R.random() < .9 else names + ['Q', 'c'])
                new = [f'{kind} {c}']
            elif kind == 'boundary':
                if not names:
                    break
                new = [f'boundary {R.choice(names)} {R.choice(names)}']
            elif kind == 'seize':
                new = [f'seize {R.choice([0, 1, 100])}']
            elif kind == 'close':
                new = [f'close {cap(R.choice([1001, 0, 100]))} {R.choice([0, 0, 5])} {cap(4)}', f'validator v1 2', f'worker e1 {cap(1)}']
            else:  # block
                dh = R.choice([1, 1, 1, 2, max(1, wait - 1), max(1, wait), wait + 1, 600])
                nxt = (T // DAY + 1) * DAY
                t2 = R.choice([T + 1, T + 2, T + 60, nxt - 1, nxt, nxt + 1, nxt + DAY - 1, nxt + DAY, nxt + DAY + 1, nxt + 3 * DAY])
                if cl['first'] <= 7300 and R.random() < .25:
                    t2 = DAY * cl['first'] + R.choice([-1, 0, 1, DAY - 1, DAY, DAY + 1])
                h2, t2 = h + dh, max(T + 1, t2)
                if h2 > mx or t2 > mx:
                    break
                new = [f'block {h2} {t2}']
                e, d, yr = None, cl['first'], (cl['first'] - 1) // 365
                while d <= 7300 and (d - 1) // 365 == yr and DAY * d <= t2 and all(
                        c['dr'] >= d or t2 >= DAY * d + DAY or c['start'] >= DAY * d for c in coms.values()):
                    e, d = d, d + 1
                recs = []
                for c, v in coms.items():
                    if R.random() < .4:
                        mine = [s for s in sent if s[0] == c and s[1] == v['nr'] + 1]
                        if mine and R.random() < .8:
                            s = mine[-1]
                        else:
                            s = (c, cap(max(0, v['nr'] + R.choice([1, 1, 1, 0, -1, 2]))), cap(R.choice([first, t2 // DAY, v['dr'] + 1, e or 0])),
                                 cap(R.choice([0, 0, 5, 40] + ([10**12] if R.random() < .05 else []))))
                        recs.append(f'report {s[0]} {s[1]} {s[2]} {s[3]}')
                if works and R.random() < .5:
                    for l, w in R.sample(works, R.randrange(1, len(works) + 1)):
                        recs.append(f'accepted {l} {w}')
                for k, p in (('freeze', .08), ('handover', .08), ('cancel', .05), ('restored', .05)):
                    if R.random() < p:
                        recs.append(k)
                R.shuffle(recs)
                close = []
                frozen = cl['frozen'] and 'restored' not in recs
                if R.random() < (.93 if e is not None and not frozen else .08):
                    day = e if e is not None and R.random() < .93 else cap(R.choice(([0] if R.random() < .1 else []) + [first, max(1, (e or first) - 1), (e or first) + 1, 7301]))
                    close = [f'closing {max(0, day)}']
                    for v in R.sample(['v1', 'v2', 'v3', 'registry'], R.choice([0, 1, 2, 3, 3])):
                        close.append(f'seat {v} {cap(R.choice([1, 1, 2, 3, 100, mx if R.random() < .03 else 5]))}')
                    o, c = runs(L + new + close + recs)
                    paid = [x.split()[1:] for x in o.decode().splitlines() if x.startswith('paid ')] if not c else []
                    # only the paid lines of this block are the last ones
                    paid = paid[-6:] if paid else []
                    claims = []
                    if paid and R.random() < .7:
                        o0 = runs(L)[0].decode().count('\npaid ')
                        allp = [x.split()[1:] for x in o.decode().splitlines() if x.startswith('paid ')][o0:]
                        for x in R.sample(allp, R.randrange(0, len(allp) + 1)):
                            x = list(x)
                            if R.random() < .06:
                                j = R.choice([2, 3])
                                x[j] = str(cap(int(x[j]) + 1))
                            claims.append('claim ' + ' '.join(x))
                            if R.random() < .03:
                                claims.append(claims[-1])
                    close += claims
                new += close + recs
            ok, stop = take(R, L, new)
            if stop:
                return
            if ok:
                if kind == 'block':
                    h, T = h2, t2
                if sealed and runs(L)[0].decode().rstrip().split('\n')[-2].endswith(' ok'):
                    sent.append(sealed)
                break

BOND_BAD = ('impossible', 'NOT_READY', 'invalid', 'refused', 'RECIPIENT', 'late', 'EXIT_OPEN')

def gen_bond(R, P, L):
    mx = P['max']
    cap = lambda v: max(0, min(v, mx))
    kind = R.choice(['validator', 'validator', 'verifier'])
    term = cap(R.choice([0] if R.random() < .02 else [1, 59, 60, 61, 120, 180, 1814400, 1814400, 1814400]))
    L.append(f'bond {kind} {term}')
    def no(code):
        raise ref.Refuse(0, code, 'bond')
    b = ref.Bond(P, kind, term, no)
    mn = P['minimum'] * P['unit']
    wu = P['weight'] * P['unit']
    amounts = [mn, mn, mn, mn - 1, mn + 1, 2 * mn + wu - 1, 3 * wu, 0, 1, 9, 10, 25 * wu]
    def random_op():
        w = R.choice(['blocks'] * 8 + ['prepare'] * 4 + ['commit'] * 4 + ['assign'] * 5 + ['unassign'] * 5 +
                     ['request'] * 4 + ['exit'] * 5 + ['done'] * 3 + ['abort'] * 2 + ['violation'] * 2 +
                     ['accusation'] * 2 + ['answered', 'expired', 'silent', 'released', 'released', 'released', 'verdict', 'verdict', 'frozen'])
        if w in ('blocks', 'frozen'):
            step = R.choice([60, 60, 60, 59, 61, 1, 0, 100000])
            left = max(0, term - (b.clock or 0))
            per = min(step, 60) or 60
            n = R.choice([1, 1, 1, 2, max(1, left // per - 1), max(1, left // per), left // per + 1, max(1, -(-left // per))])
            if R.random() < .005:
                n = 0
            if R.random() < .004:
                n = mx
                step = R.choice([60, mx])
            return w, [cap(n), cap(step)]
        if w == 'prepare':
            return w, [cap(R.choice(amounts + [mx if R.random() < .1 else mn]))]
        if w == 'commit':
            return w, [R.choice(b.deps)] if b.deps and R.random() < .95 else [cap(mn)]
        if w in ('assign', 'unassign'):
            pool = sorted(b.coms) if w == 'unassign' and b.coms and R.random() < .93 else ['X', 'Y', 'Z', 'a']
            return w, [R.choice(pool)]
        if w == 'request':
            return w, [cap(max(0, R.choice([b.req + 1] * 6 + [b.req, b.req + 2, 1] + ([0] if R.random() < .05 else []))))]
        if w == 'exit':
            fee = cap(R.choice([0, 1, 100, 100, b.stake, max(0, b.stake - 1), b.stake // 2]))
            m = cap(max(0, b.stake - fee + R.choice([0] * 10 + [1, -1])))
            return w, [m, fee]
        if w in ('done', 'abort'):
            fee = b.ex[1] if b.ex else 1
            return w, [cap(max(0, R.choice([0, 1, fee, fee, fee - 1, fee + 1, fee // 2])))]
        if w == 'violation':
            return w, [R.choice(sorted(b.coms) or ['X'])] if R.random() < .4 else []
        return w, []
    def forward():
        """the next step of a normal life of the stake: deposit, assign, request, release, wait, exit, done"""
        left = max(0, term - (b.clock or 0))
        if b.ex is not None:
            fee = b.ex[1]
            return R.choice(['done', 'done', 'abort']), [cap(max(0, R.choice([0, fee, fee // 2, fee - 1])))]
        if b.deps:
            return 'commit', [R.choice(b.deps)]
        if b.st == 'none':
            return 'prepare', [cap(R.choice([mn, 2 * mn + 1, 25 * wu]))]
        if b.st == 'candidate' and not b.had and not b.ver and R.random() < .7:
            if b.before[0] != 'candidate':
                return 'blocks', [1, 60]
            return 'assign', [R.choice(['X', 'Y'])]
        if b.st in ('candidate', 'assigned') and not b.open_req:
            return 'request', [b.req + 1]
        if b.coms and b.st != 'seized':
            return 'unassign', [sorted(b.coms)[0]]
        if b.st == 'leaving':
            return 'released', []
        if b.st == 'waiting':
            if (b.clock is not None and left) or b.block == b.reqblock:
                return 'blocks', [cap(max(1, -(-left // 60) - R.choice([0, 0, 0, 1]))), 60]
            fee = cap(R.choice([0, 1, 100, b.stake // 2, b.stake]))
            return 'exit', [cap(max(0, b.stake - fee)), fee]
        return random_op()
    steady = R.choice([0, 0.4, 0.8])
    for _ in range(R.choice([3, 6, 10, 20, 30, 45])):
        for attempt in range(8):
            w, a = forward() if R.random() < steady else random_op()
            t = copy.deepcopy(b)
            try:
                ans = t.do(w, a)
            except ref.Refuse:
                if R.random() < .2:
                    L.append(' '.join([w] + [str(x) for x in a]))
                    return
                continue
            if ans.split()[0] in BOND_BAD and R.random() < .75:
                continue
            b = t
            L.append(' '.join([w] + [str(x) for x in a]))
            break

def gen_right(R, P, L):
    mx = P['max']
    cap = lambda v: max(0, min(v, mx))
    base = cap(R.choice([0, 1, 10, 1000]))
    kind = R.choice(['user'] * 6 + ['service'] * 2 + ['purse'])
    free = cap(R.choice([0, 1, base, base, base + 1, max(0, base - 1), mx, 1000]))
    L.append(f'right {kind} {free} {cap(R.choice([0] * 8 + [1]))} {cap(R.choice([0] * 8 + [1]))}')
    ids = ['x1', 'x2', 'k1']
    for _ in range(R.choice([1, 4, 8, 14])):
        w = R.choice(['pending', 'applied', 'used', 'shut', 'shut', 'pay', 'receive', 'ask'])
        if w in ('pending', 'applied', 'used', 'ask'):
            L.append(f'{w} {R.choice(ids)}')
        elif w == 'shut':
            L.append(f'shut {cap(R.choice([base, base, max(0, base - 1), base + 1, 0, mx]))} {R.choice(["standard", "standard", "economy", "priority"])}')
        else:
            L.append(f'{w} {cap(R.choice([0, 1, base, free, free + 1, mx if R.random() < .1 else 2]))}')

TOK = ['0', '1', '2', '00', '-1', '', '-', 'X', 'registry', '999999999999999999', '1000000000000000000', 'a' * 33, 'a.b',
       'validator', 'worker', 'verifier', 'user', 'service', 'purse', 'standard', 'priority', '7300', '7301', '86400']
FIRST = ['launch', 'years', 'share', 'state', 'accrued', 'charge', 'collect', 'close', 'validator', 'worker', 'calendar', 'committee',
         'list', 'work', 'block', 'closing', 'seat', 'claim', 'report', 'accepted', 'freeze', 'handover', 'cancel', 'restored',
         'seal', 'boundary', 'bond', 'blocks', 'frozen', 'prepare', 'commit', 'assign', 'unassign', 'request', 'exit', 'done',
         'abort', 'violation', 'accusation', 'answered', 'expired', 'silent', 'released', 'verdict', 'right', 'pending',
         'applied', 'used', 'shut', 'pay', 'receive', 'ask', 'paid', 'end', 'seize', 'foo', '']
EXTRA = [b'freeze', b'restored', b'closing 1', b'seat v1 1', b'claim worker e1 0 0', b'block 100000 100000000',
         b'calendar 0 0 0 1 0', b'committee X 0 0 0 0', b'list L1 0', b'work a e 1', b'bond validator 0', b'right user 0 0 0',
         b'silent', b'report X 1 1 1', b'seal X 1', b'seal X 1 1', b'boundary X Y', b'accepted L1 a', b'years 1 0',
         b'share 1 1 1', b'violation', b'violation X Y', b'commit 1', b'state 0 0 0 0 0 0 0 0 0', b'accrued X 0 0']

def mutate(R, data, mx):
    L = data.split(b'\n')[:-1]
    i = R.randrange(11, len(L)) if len(L) > 11 and R.random() < .95 else R.randrange(len(L))
    k = R.randrange(10)
    f = L[i].split(b' ')
    t = R.choice(TOK + [str(mx), str(mx + 1)]).encode()
    if k == 0:
        del L[i]
    elif k == 1:
        L.insert(i, L[i])
    elif k == 2:
        j = R.randrange(11, len(L)) if len(L) > 11 else 0
        L[i], L[j] = L[j], L[i]
    elif k in (3, 4):
        j = R.randrange(len(f))
        f[j] = t
        L[i] = b' '.join(f)
    elif k == 5:
        f[0] = R.choice(FIRST).encode()
        L[i] = b' '.join(f)
    elif k == 6:
        f.insert(R.randrange(len(f) + 1), t)
        L[i] = b' '.join(f)
    elif k == 7:
        f.pop(R.randrange(len(f)))
        L[i] = b' '.join(f)
    else:
        L.insert(R.randrange(11, len(L) + 1) if len(L) >= 11 else 0, R.choice(EXTRA))
    return b'\n'.join(L) + b'\n'

def gen(seed):
    R = random.Random(seed)
    P, L = profile(R)
    P = dict(P)
    shape = R.choice(['cal'] * 11 + ['bond'] * 7 + ['right'] * 2)
    if shape == 'cal':
        gen_calendar(R, P, L)
        if R.random() < .08:
            gen_bond(R, P, L)
    else:
        for _ in range(R.choice([1, 1, 1, 2, 3])):
            (gen_bond if shape == 'bond' else gen_right)(R, P, L)
            if R.random() < .15:
                gen_right(R, P, L)
    data = ('\n'.join(L) + '\n').encode()
    if R.random() < .15:
        for _ in range(R.choice([1, 1, 2])):
            data = mutate(R, data, P['max'])
    return data

BIN = None

def init(b):
    global BIN
    BIN = b

def one(seed):
    try:
        d = gen(seed)
        o, c = ref.run(d)
    except Exception as e:
        import traceback
        return (seed, 'REFCRASH', repr(e) + traceback.format_exc()[-300:], None)
    try:
        p = subprocess.run([BIN], input=d, capture_output=True, timeout=30)
    except subprocess.TimeoutExpired:
        return (seed, 'DIFF', 'timeout', None)
    cnt = collections.Counter()
    for x in p.stdout.decode('latin1').splitlines():
        f = x.split()
        if not f:
            continue
        if f[0] in ('bond', 'right'):
            cnt[f[0] + ':' + f[-2 if f[-2] in ('seized', 'repeat', 'planned', 'charged') else -1]] += 1
        elif f[0] == 'block':
            cnt['block:' + f[2] + (':' + f[3] if f[2] == 'invalid' else '')] += 1
        elif f[0] in ('seal', 'boundary', 'report'):
            cnt[f[0] + ':' + (f[-2] if f[-2] == 'need' else f[-1])] += 1
        elif f[0] in ('closed', 'paid'):
            cnt[f[0]] += 1
        elif f[0] == 'refused':
            cnt['refused:' + f[2]] += 1
    if p.stdout != o or p.returncode != c or p.stderr:
        a, b = o.decode('latin1').splitlines(), p.stdout.decode('latin1').splitlines()
        k = next((k for k in range(min(len(a), len(b))) if a[k] != b[k]), min(len(a), len(b)))
        return (seed, 'DIFF', (c, a[k] if k < len(a) else '<end>', p.returncode, b[k] if k < len(b) else '<end>', p.stderr[-300:]), None)
    return (seed, 'OK', cnt, c)

if __name__ == '__main__':
    N = int(sys.argv[2]) if len(sys.argv) > 2 else 30000
    S = int(sys.argv[3]) if len(sys.argv) > 3 else 0
    total = collections.Counter()
    codes = collections.Counter()
    diffs = []
    with Pool(2, init, (sys.argv[1],)) as pool:  # two workers: the host is shared; run under nice -n 10
        for seed, k, info, c in pool.imap_unordered(one, range(S, S + N), chunksize=20):
            if k == 'OK':
                total.update(info)
                codes[c] += 1
            else:
                diffs.append((seed, k, info))
    print('inputs', N, 'agree', sum(codes.values()), 'exit codes', dict(codes), 'differ', len(diffs))
    print(sorted(total.items()))
    groups = collections.defaultdict(list)
    for seed, k, info in sorted(diffs):
        if isinstance(info, tuple):
            key = (k, info[0], ' '.join(info[1].split()[:1]), info[1].split()[-1:] and info[1].split()[-1], info[2], ' '.join(info[3].split()[:1]), info[3].split()[-1:] and info[3].split()[-1], bool(info[4]))
        else:
            key = (k, str(info)[:200])
        groups[str(key)].append((seed, info))
    for key, v in sorted(groups.items(), key=lambda x: -len(x[1]))[:40]:
        print(len(v), key, [s for s, _ in v[:5]], '\n    ', v[0][1])
