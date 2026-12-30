"""Входы автора второй программы: каждый вид строки формата и каждый код отказа (AC-5).

Имя случая -> байты входа. Ответ второй программы на них записан в expected.txt.
"""
import pathlib

ROOT = pathlib.Path(__file__).resolve().parents[3]
T07 = ROOT / "docs/d3/a14-t07.txt"
G1 = dict(unit=1000000, max=999999999999999999, pool=100000000000000, batch=100, sample=2,
          alpha="7/10", beta="1/2", weight=1000, minimum=1000, price=170)


def head(**changes):
    profile = {**G1, **changes}
    return "orvion-economy 1\n" + "".join(f"profile {name} {value}\n" for name, value in profile.items())


HEAD = head()
ORV = 1000000


def launch(keys, batches=1, operator=None, stake=1000 * ORV, synced=True):
    """Запуск: у каждого ключа свои партии, заявка и запись о синхронизации."""
    text = "launch\nclass cpu 1\n"
    text += "".join(f"receipt {k} cpu {n} 1,2 -\n" for k in keys for n in range(1, batches + 1))
    text += "".join(f"stake {k} {stake} {operator or 'O-' + k}\n" for k in keys)
    if synced:
        text += "".join(f"synced {k}\n" for k in keys)
    return text


FIVE = ["a", "B", "c_1", "d-2", "E5"]
# Подделка в выборке, верное и ошибочное возражение, повторы, лишние возражения, два класса.
JOURNAL = (
    "launch\nclass cpu 1\nclass gpu 7\n"
    "receipt p1 cpu 1 1,2 -\nreceipt p1 gpu 2 1,2 -\nreceipt p1 cpu 3 1,2 -\n"
    "receipt p2 cpu 1 3,4 4\nreceipt p2 cpu 2 3,4 -\n"
    "receipt p3 gpu 1 5,6 7\nreceipt p3 gpu 1 5,6 6\nreceipt p3 cpu 2 5,6 -\n"
    "receipt p4 gpu 1 5,6 6\nreceipt p4 gpu 1 5,6 -\nreceipt p5 cpu 1 99,100 1,2,3\n"
    "objection p1 p3 gpu 1 7\nobjection p1 p3 cpu 2 1\nobjection p1 p3 cpu 2 1\nobjection p1 p5 cpu 1 1\n"
    "objection p2 p1 cpu 1 1\nobjection p9 p1 cpu 1 1\nobjection p5 p2 cpu 2 9\n"
    "stake p1 5000000000 op\nstake p1 1 op2\nstake p2 1000000000 op\nstake p9 1000000000 op9\nsynced p1\nsynced p1\nsynced p9\n"
)
EVENTS = (
    "state 100000 500 62924 1000 20000 7 3 5000 2000\n"
    "accrued registry 100 1\naccrued c1 70 3\naccrued c2 8000 390\n# comment\n\naccrued c3 1 1\n"
    "charge c1 11 3\ncharge registry 15 1\ncollect c1\ncharge c1 9 0\nreturned c1\ncollect c1\ncollect c2\n"
    "collected c1\ncollected c2\nseize 4000\nclose 10001 400 4\nvalidator v2 1\nvalidator v1 2\n"
    "worker e2 1\nworker e1 2\nclose 7 0 0\nvalidator z 3\nclose 1000000 0 5\nworker e1 5\ncharge c3 1 0\n"
)

CASES = {
    "t07": T07.read_bytes(),
    "example-launch": HEAD + "launch\nclass cpu 1\nreceipt P1 cpu 1 3,57 -\nreceipt P2 cpu 1 14,15 14\n"
    "quota 100000000000000 1 1\nshare 300 600 100\nstate 1000 40 700 50 150 0 20 20 10\naccrued c1 7 3\n"
    "charge c1 11 3\ncollect c1\ncollected c1\nclose 1001 45 4\nvalidator v1 2\nvalidator v2 1\nworker e1 1\n",
    "years-1e14": HEAD + "years 100000000000000 0\nyears 100000000000000 1000000000000\n",
    "quota": HEAD + launch(FIVE) + "years launch 0\nquota launch 1 1\nshare 0 0 0\nquota launch 366 730\n"
    "burned 10 3\nquota 100000000000000 6936 7300\nshare 7 0 0\nyears 1 0\nyears 0 0\n",
    "journal": HEAD + JOURNAL,
    "members": HEAD + launch(FIVE, batches=3) + "state launch\ncharge c1 11 3\ncharge c1 15 0\ncollect c1\ncollected c1\n"
    "close 100 0 0\nvalidator a 1\n",
    "members-operator": HEAD + launch(FIVE, operator="one"),
    "members-unsynced": HEAD + launch(FIVE, synced=False),
    "members-over-payout": HEAD + launch(FIVE, stake=100000000 * ORV),
    "members-small-stake": HEAD + launch(FIVE, stake=1000 * ORV - 1),
    "launch-none": HEAD + "launch\nclass cpu 1\nreceipt b cpu 1 1,2 2\nreceipt a cpu 1 1,2 1\nsynced a\n",
    "launch-empty": HEAD + "launch\n",
    "launch-zero-pool": head(pool=0) + launch(FIVE),
    "events": HEAD + EVENTS,
    "events-alpha": head(alpha="0/1", beta="1/1") + EVENTS,
    "no-parts": HEAD,
    "comments": "#\n\n" + HEAD + "# end of file\n",
    "price-zero": head(price=0) + launch(FIVE),
    "quota-big": head(max=1000, pool=1000) + "quota 1000 366 366\n",
    "quota-big-year1": head(max=1000, pool=1000) + "quota 1000 1 365\n",
}

SMALL = dict(weight=1, minimum=1, price=1, batch=10)
# Границы, на которые указал независимый читатель: (вход, строки ответа, посчитанные вручную).
def receipts(*rows):
    return HEAD + "launch\nclass a 1\nclass b 5\nclass c 7\n" + "".join(row + "\n" for row in rows)


SIX = ["a", "b", "c", "d", "e", "f"]
BOUNDARIES = {
    "objection-limit": (
        receipts("receipt K a 1 1,2 -", "receipt L a 1 1,2 5", "objection K L a 1 9", "objection K L a 1 5"),
        ["points K 0", "points L 100"]),
    "void-from-last": (
        receipts("receipt K a 1 1,2 -", "receipt K b 1 1,2 -", "receipt K c 1 1,2 -", "receipt L a 1 1,2 -",
                 "objection K L a 1 9"),
        ["points K 600", "points L 100"]),
    "objector-without-points": (
        receipts("receipt M a 1 1,2 2", "receipt N a 1 1,2 7", "objection M N a 1 7"),
        ["points M 0", "points N 100"]),
    "first-stake-wins": (
        HEAD + launch(SIX).replace("stake a ", "stake a 100000000000000 O-a\nstake a "),
        ["member b O-b 1", "members 5 5"]),
    "stake-is-payout": (
        HEAD + launch(FIVE, stake=20000000000000),
        ["members 5 100000"]),
    "charge-and-seize-all": (
        HEAD + "state 100 0 60 0 40 0 0 0 0\ncharge c 60 0\nseize 40\n",
        ["charged 60 30 30 0", "state 100 30 0 0 40 0 0 30 0 0", "state 100 30 0 0 0 0 40 30 0 0"]),
    "burned-all": (HEAD + "burned 5 5\n", ["burned 0"]),
    "quota-mid-year": (HEAD + "quota 100000000000000 100 200\n", ["quota 1 100 200 1383561643836"]),
    "share-no-orders": (HEAD + "share 0 5 5\n", ["share 0/1"]),
    "year-at-max": (head(max=135, pool=0, unit=1, **SMALL) + "years 100 0\n", ["year 20 1/100 1 135"]),
}


# Отказы по кодам: test.py проверяет, что вторая программа отвечает именно этим кодом.
BASE = HEAD + "launch\nclass cpu 1\nreceipt P1 cpu 1 1,2 -\n"
STATE0 = HEAD + "state 1000 0 1000 0 0 0 0 0 0\n"
REFUSALS = {
    "FORM": [
        ("read-first", STATE0 + "charge c 2000 0\nbad\n"),  # чтение раньше расчёта
        ("empty-space", HEAD + " \n"), ("double-space", HEAD + "share  1 2\n"), ("trailing-space", HEAD + "launch \n"),
        ("leading-space", HEAD + " launch\n"), ("unknown", HEAD + "points P1 1\n"), ("end-word", HEAD + "end x\n"),
        ("no-lf", HEAD + "launch"), ("no-lf-comment", HEAD + "# x"), ("non-ascii", HEAD + "# х\n"),
        ("non-ascii-word", HEAD + "share 1 2 х\n"), ("crlf", HEAD + "launch\r\n"), ("tab", HEAD + "share\t1 2 3\n"),
        ("leading-zero", HEAD + "share 01 2 3\n"), ("19-digits", HEAD + "share 1000000000000000000 2 3\n"),
        ("sign", HEAD + "share -1 2 3\n"), ("fields", HEAD + "share 1 2\n"), ("name-long", BASE + "synced " + "a" * 33 + "\n"),
        ("name-char", BASE + "synced a.b\n"), ("list-order", BASE + "receipt P1 cpu 2 2,1 -\n"),
        ("list-repeat", BASE + "receipt P1 cpu 2 1,1 -\n"), ("list-empty", BASE + "receipt P1 cpu 2 1,2 \n"),
        ("header-2", "orvion-economy 2\n"), ("state-fields", HEAD + "state 1 2\n"), ("fraction-form", head(alpha="1")),
        ("profile-name", "orvion-economy 1\nprofile x 1\n"),
    ], "ORDER": [
        ("empty-file", ""), ("only-comment", "# a\n"), ("short-profile", "orvion-economy 1\nprofile unit 1\n"),
        ("no-header", "profile unit 1\n"), ("profile-order", "orvion-economy 1\nprofile max 1\n"),
        ("profile-11", HEAD + "profile price 1\n"), ("header-twice", HEAD + "orvion-economy 1\n"),
        ("launch-twice", HEAD + "launch\nlaunch\n"), ("class-after-receipt", BASE + "class gpu 1\n"),
        ("class-outside", HEAD + "class cpu 1\n"), ("launch-after-years", HEAD + "share 1 1 1\nlaunch\n"),
        ("class-after-years", HEAD + "launch\nshare 1 1 1\nclass cpu 1\n"), ("state-twice", STATE0 + "state launch\n"),
        ("years-after-state", STATE0 + "years 1 0\n"), ("accrued-late", STATE0 + "seize 0\naccrued c 1 1\n"),
        ("charge-before-state", HEAD + "charge c 1 1\n"), ("validator-alone", STATE0 + "validator v 1\n"),
        ("validator-after-worker", STATE0 + "close 0 0 1\nworker w 1\nvalidator v 1\n"),
    ], "RANGE": [
        ("over-max", head(max=10, pool=10, **SMALL) + "share 11 0 0\n"), ("pool-over-max", head(max=10)), ("unit-zero", head(unit=0)),
        ("max-zero", head(max=0)), ("batch-zero", head(batch=0)), ("sample-zero", head(sample=0)),
        ("sample-over", head(sample=101)), ("alpha-over", head(alpha="8/7")), ("beta-zero", head(beta="1/0")),
        ("weight-zero", head(weight=0)), ("minimum-low", head(minimum=999)), ("class-zero", HEAD + "launch\nclass cpu 0\n"),
        ("number-zero", BASE + "receipt P1 cpu 0 1,2 -\n"), ("sample-short", BASE + "receipt P1 cpu 2 1 -\n"),
        ("sample-dash", BASE + "receipt P1 cpu 2 - -\n"), ("unit-101", BASE + "receipt P1 cpu 2 1,101 -\n"),
        ("unit-0", BASE + "receipt P1 cpu 2 0,1 -\n"), ("wrong-101", BASE + "receipt P1 cpu 2 1,2 101\n"),
        ("objection-unit", BASE + "objection P2 P1 cpu 1 101\n"), ("objection-number", BASE + "objection P2 P1 cpu 0 1\n"),
        ("quota-zero", HEAD + "quota 1 0 1\n"), ("quota-7301", HEAD + "quota 1 7300 7301\n"),
        ("quota-years", HEAD + "quota 1 365 366\n"), ("quota-reverse", HEAD + "quota 1 2 1\n"),
        ("burned-over", HEAD + "burned 1 2\n"), ("validator-zero", STATE0 + "close 0 0 0\nvalidator v 0\n"),
        ("worker-zero", STATE0 + "close 0 0 1\nworker w 0\n"), ("workers-over-c", STATE0 + "close 0 0 2\nworker w 1\nworker x 2\n"),
        ("worker-again-over-c", STATE0 + "close 0 0 2\nworker w 2\nworker w 1\n"),
    ], "REPEAT": [
        ("class-repeat", HEAD + "launch\nclass cpu 1\nclass cpu 2\n"), ("receipt-sample", BASE + "receipt P1 cpu 1 1,3 -\n"),
        ("accrued-repeat", STATE0 + "accrued c 0 0\naccrued c 0 0\n"),
        ("validator-repeat", STATE0 + "close 0 0 0\nvalidator v 1\nvalidator v 1\n"),
        ("worker-repeat", STATE0 + "close 0 0 2\nworker w 1\nworker w 1\n"),
    ], "REFERENCE": [
        ("no-class", HEAD + "launch\nreceipt P1 cpu 1 1,2 -\n"), ("no-receipt", BASE + "objection P2 P1 cpu 2 1\n"),
        ("self-objection", BASE + "objection P1 P1 cpu 1 1\n"), ("years-launch", HEAD + "years launch 0\n"),
        ("quota-launch", HEAD + "quota launch 1 1\n"), ("state-launch", HEAD + "state launch\n"),
        ("collect-registry", STATE0 + "collect registry\n"), ("collected-registry", STATE0 + "collected registry\n"),
        ("returned-registry", STATE0 + "returned registry\n"),
    ], "STATE": [
        ("charge-poor", STATE0 + "charge c 1001 0\n"), ("collect-empty", STATE0 + "collect c\n"),
        ("collect-zero", STATE0 + "accrued c 0 0\ncollect c\n"),
        ("collect-open", HEAD + "state 10 0 8 0 0 0 0 0 0\naccrued c 1 1\ncollect c\ncharge c 2 0\ncollect c\n"),
        ("collected-closed", STATE0 + "collected c\n"), ("returned-closed", STATE0 + "returned c\n"),
        ("seize-poor", STATE0 + "seize 1\n"), ("close-burn", STATE0 + "close 0 1 0\n"),
        ("year-burn", HEAD + "years 100 106\n"), ("years-no-launch", HEAD + "launch\nyears launch 0\n"),
        ("quota-no-launch", HEAD + "launch\nquota launch 1 1\n"), ("state-no-members", HEAD + "launch\nstate launch\n"),
        ("state-unsafe", HEAD + launch(["a"]) + "state launch\n"),
    ], "OVERFLOW": [
        ("points-over", head(max=100, pool=100, unit=1, **SMALL) + "launch\nclass cpu 60\n"
         "receipt a cpu 1 1,2 -\nreceipt a cpu 2 1,2 -\n"),
        ("year-over", head(max=1000, pool=0) + "years 1000 0\n"),
        ("year-over-by-1", head(max=134, pool=0, unit=1, **SMALL) + "years 100 0\n"),
        ("weights-over", head(max=100, pool=100, **SMALL) + "state 0 0 0 0 0 0 0 0 0\nclose 0 0 0\nvalidator a 60\nvalidator b 60\n"),
        ("close-over", head(max=1000, pool=0) + "state 1000 0 1000 0 0 0 0 0 0\nclose 10 0 0\nvalidator a 1\n"),
    ], "SUM": [
        ("sum-state", HEAD + "state 1000 0 999 0 0 0 0 0 0\n"),
        ("sum-accrued", HEAD + "state 1000 0 1000 0 0 0 0 0 0\naccrued c 1 0\ncharge c 1 0\n"),
        ("sum-burn", HEAD + "state 10 20 0 0 0 0 0 0 0\n"),
    ],
}
CASES.update({f"edge-{name}": text for name, (text, _) in BOUNDARIES.items()})
CASES.update({f"refused-{name}": text for rows in REFUSALS.values() for name, text in rows})
CASES = {name: text if isinstance(text, bytes) else text.encode() for name, text in CASES.items()}
