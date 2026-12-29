"""python3 new_pairs.py — собрать new-pairs.jsonl: пары P1 из docs/d4/a19-verification.md#p0-pairs и задания подписи.

Байты пишет программа автора описания (orvion-x09.5/author.py), подписи — openssl 3.5 или новее.
Ключи, genesis и суммы испытательные, TEST, из открытых затравок sha256("TEST ORVION x09.7 first …").
"""
import hashlib, importlib.util, json, os, sys, tempfile

sys.dont_write_bytecode = True
HERE = os.path.dirname(os.path.abspath(__file__))
spec = importlib.util.spec_from_file_location("author", os.path.join(HERE, "../../orvion-x09.5/author.py"))
A = importlib.util.module_from_spec(spec)
spec.loader.exec_module(A)

SEED = "x09.7 first "


def text(name):
    return hashlib.sha256(("TEST ORVION " + SEED + name).encode()).hexdigest()


def build(folder):
    key = lambda name: A.Key(folder, SEED + name)
    client = key("client")
    votes = {c: [key(f"{c} epoch {e} validator {i}") for i in range(4)] for c, e in (("KA", 3), ("KB", 3))}
    later = [key(f"KA epoch 4 validator {i}") for i in range(4)]
    composition = lambda keys: [{"key": k.pub.hex(), "weight": 1} for k in keys]
    genesis, right = text("genesis"), A.right(client.pub)
    pos = {"код": 1, "право": right}
    intent = dict(chain_id="TESTNET", intent_v=1, kind="TRANSFER", source=right, recipient=text("recipient"), amount=25,
                  expiry=50, replay_key=text("replay")[:32], fee_limit=0, priority="Standard", mode="MODEL", protection_v=1)
    x = A.make_op_id(genesis, intent)
    other_x = A.make_op_id(genesis, {**intent, "expiry": 51})
    request = dict(chain_id="TESTNET", authority=right, method="подача",
                   request_id={"позиция": pos, "случайная часть": text("request")[:32]})

    def place(committee="KA", epoch=3, h=41):
        return dict(genesis_id=genesis, chain_id="TESTNET", комитет=committee, epoch=epoch, rules_v=1, h=h)

    def quorum(header, keys, who=(0, 1, 2), kind="голос", r=0, block=None, **over):
        q = dict(версия=1, вид=kind, алгоритм=1,
                 **{n: header[n] for n in ("genesis_id", "chain_id", "комитет", "epoch", "rules_v", "h")},
                 r=r, блок=block or A.block_id(header), подписи=[])
        q.update(over)
        message = A.quorum_message(q)
        q["подписи"] = [{"номер": n, "подпись": keys[n].sign(kind, message)} for n in who]
        return q

    def block(committee, record):
        """Блок из HEIGHT и одной записи, путь до неё."""
        height = dict(store_v=1, owner=committee, seq=1, содержание=["HEIGHT", {"прежняя": 40, "новая": 41, "epoch": 3}])
        records = [height, record]
        body = dict(версия=1, источники=[], входы=[], записи=records)
        before = text("journal before " + committee)
        header = dict(версия=1, **place(committee), прежний=text("parent " + committee), время=1_000,
                      корень=text("root " + committee), **{"хеш журнала": A.journal_hash(before, records), "записей": 2,
                                                           "хеш тела": A.H("тело", A.body.put(body)).hex()})
        leaves = [A.leaf_of(r) for r in records]
        path = {"прежний хеш журнала": before, "место": 1, "соседи": [s.hex() for s in A.siblings(leaves, 1)],
                "запись": record}
        return header, body, path

    def result(op):
        return dict(store_v=1, owner="KA", seq=2, содержание=["RESULT", {"op_id": op, "основание": "набор полон", "height": 41}])

    header, body, path = block("KA", result(x))
    certificate = quorum(header, votes["KA"])

    def confirmation(h, q, p):
        # По частям: общий кодировщик автора не соберёт набор, который нужен только для изменённой пары.
        return ("0001" + (A.header.put(h) + A.quorum.put(q) + A.path.put(p)).hex())

    out = []

    def add(row, side, task, **fields):
        out.append({"id": f"p1/{row}/{side}", "task": task, **fields})

    def pair(row, task, good, bad):
        add(row, "верно", task, **good)
        add(row, "изменено", task, **bad)

    # K3: журнал узла. Запись 1 — блок, запись 2 — снимок, каждая в своей группе.
    journal = text("journal number")

    def frame(before, number, kind, data):
        value = {"номер": number, "вид": kind, "данные": data, "хеш": A.ZERO.hex()}
        value["хеш"] = A.frame_hash(before, value)
        return A.frame.put(value), value["хеш"]

    def boundary(group, last, last_hash, end):
        value = {"версия": 1, "номер журнала": journal, "группа": group, "последняя запись": last,
                 "хеш последней записи": last_hash, "файл конца": 1, "место конца": end, "первый нужный файл": 1,
                 "хеш перед ним": journal, "хеш границы": A.ZERO.hex()}
        value["хеш границы"] = A.boundary_hash(value)
        return A.boundary.put(value).hex()

    first, h1 = frame(journal, 1, "блок", {"блок": {"заголовок": header, "тело": body}, "сертификат": certificate})
    second, h2 = frame(h1, 2, "снимок", {"версия": 1, "h": 41, "хеш снимка": text("snapshot"), "корень": text("root")})

    def task(part, copy):
        return {"journal_id": journal, "boundary_a": copy, "boundary_b": copy, "parts": {"1": part.hex()}}

    def flip(data, at):
        return data[:at] + bytes([data[at] ^ 1]) + data[at + 1:]

    part, end = A.lay([[first], [second]])
    two = boundary(2, 2, h2, end)
    good = task(part, two)
    pair("k3-data", "journal", good, task(flip(part, end - 40), two))     # байт данных записи 2
    pair("k3-hash", "journal", good, task(flip(part, end - 1), two))      # байт её хеша
    alone, alone_end = A.lay([[first]])
    one = boundary(1, 1, h1, alone_end)
    pair("k3-cut", "journal", task(alone, one), task(alone[:-48] + bytes(48), one))
    tail = part + bytes((end // 4096 + 1) * 4096 + 64 - end) + bytes.fromhex(text("tail"))
    pair("k3-after", "journal", good, task(tail, two))

    # K4: алгоритм 0.
    permit = {"алгоритм": 1, "ключ": client.pub.hex(), "подпись": client.sign("действие", A.action_bytes(genesis, intent))}
    permit_hex = A.permit.put(permit).hex()

    def message(r=0, target=None, epoch=3):
        return {"вид": "голос", "алгоритм": 1, **place(epoch=epoch), "r": r, "за": target or text("block P")}

    def vote(number, **fields):
        m = message(**fields)
        return A.vote.put({"сообщение": m, "номер": number,
                           "подпись": votes["KA"][number].sign("голос", A.vote_bytes.put(m))}).hex()

    zero = lambda hexed, at: hexed[:2 * at] + "00" + hexed[2 * at + 2:]
    for row, kind, good_hex, at in (("k4-permit", "разрешение", permit_hex, 0), ("k4-vote", "голос", vote(0), 1),
                                    ("k4-set", "набор подписей", A.quorum.put(certificate).hex(), 3)):
        pair(row, "read", {"kind": kind, "hex": good_hex}, {"kind": kind, "hex": zero(good_hex, at)})

    # K5: подтверждение по X.
    def asked(hexed, keys, committee="KA", op=x, record_kind="RESULT"):
        return {"hex": hexed, "genesis_id": genesis, "chain_id": "TESTNET", "committee": committee,
                "op_id": A.op_id.put(op).hex(), "record_kind": record_kind, "validators": composition(keys)}

    whole = confirmation(header, certificate, path)
    good = asked(whole, votes["KA"])
    evidence = dict(store_v=1, owner="KB", seq=2, содержание=["EVIDENCE", {
        "op_id": x, "сторона": "получатель", "verdict": "PREPARED", "основание": ["своя", {"seq": 1}], "height": 41}])
    kb_header, _, kb_path = block("KB", evidence)
    kb = confirmation(kb_header, quorum(kb_header, votes["KB"]), kb_path)
    pair("k5-source", "proof-path", asked(kb, votes["KB"], "KB", record_kind="EVIDENCE"),
         asked(kb, votes["KB"], "KA", record_kind="EVIDENCE"))
    alien = quorum(header, votes["KA"], комитет="KB")
    pair("k5-cert", "proof-path", good, asked(confirmation(header, alien, path), votes["KA"]))
    pair("k5-handover", "proof-path", good, asked(whole, votes["KA"], "KC"))
    other_header, _, other_path = block("KA", result(other_x))
    other = confirmation(other_header, quorum(other_header, votes["KA"]), other_path)
    pair("k5-expiry", "proof-path", good, asked(other, votes["KA"]))

    # K6: наборы подписей.
    def certified(q):
        return {"hex": A.quorum.put(q).hex(), "validators": composition(votes["KA"])}

    good = certified(certificate)
    pair("k6-2of4", "certificate", good, certified(quorum(header, votes["KA"], who=(0, 1))))
    entry = lambda s: A.index.put(s["номер"]) + bytes.fromhex(s["подпись"])
    raw = A.quorum.put(certificate)
    head = raw[:len(raw) - 3 * 3311 - 4]
    signed = certificate["подписи"]
    repeated = head + (3).to_bytes(4, "big") + b"".join(map(entry, (signed[0], signed[1], signed[1])))
    pair("k6-repeat", "certificate", good, {"hex": repeated.hex(), "validators": good["validators"]})

    def with_one(replacement):
        return certified({**certificate, "подписи": signed[:2] + [replacement["подписи"][0]]})

    polka = quorum(header, votes["KA"], kind="предголос")
    pair("k6-prevote-set", "proof-path", asked(whole, votes["KA"]),
         asked(confirmation(header, polka, path), votes["KA"]))
    pair("k6-prevote-one", "certificate", good, with_one(quorum(header, votes["KA"], who=(2,), kind="предголос")))
    pair("k6-round", "certificate", good, with_one(quorum(header, votes["KA"], who=(2,), r=1)))
    fourth = quorum(header, later, epoch=4)
    pair("k6-epoch-one", "certificate", good, certified({**certificate, "подписи": fourth["подписи"]}))
    pair("k6-epoch-all", "proof-path", asked(whole, votes["KA"]), asked(confirmation(header, fourth, path), votes["KA"]))

    # K6: два голоса одного валидатора.
    members = composition(votes["KA"])
    p, q, q1 = vote(0), vote(0, target=text("block Q")), vote(0, target=text("block Q"), r=1)
    pair("k6-two-votes", "two-votes", {"hex_a": p, "hex_b": q1, "validators": members},
         {"hex_a": p, "hex_b": q, "validators": members})
    pair("k6-two-votes-read-a", "read", {"kind": "голос", "hex": p}, {"kind": "голос", "hex": p})
    pair("k6-two-votes-read-b", "read", {"kind": "голос", "hex": q1}, {"kind": "голос", "hex": q})

    # Подписи: верная, другой байт алгоритма, без байта алгоритма.
    appeal = {"алгоритм": 1, "ключ": client.pub.hex(),
              "подпись": client.sign("обращение", A.request_bytes(genesis, request, x, 50))}
    spoken = vote(0)
    signatures = (
        ("action", "permission", permit_hex, 0,
         {"of": "действие", "genesis_id": genesis, "intent": A.intent.put(intent).hex()}),
        ("appeal", "permission", A.permit.put(appeal).hex(), 0,
         {"of": "обращение", "genesis_id": genesis, "request_key": A.request_key.put(request).hex(),
          "op_id": A.op_id.put(x).hex(), "expiry": 50}),
        ("vote", "vote", spoken, 1, {"of": "голос", "key": votes["KA"][0].pub.hex()}),
    )
    for name, field, hexed, at, rest in signatures:
        good = {**rest, field: hexed}
        pair(f"sig-{name}-alg", "signature", good, {**rest, field: hexed[:2 * at] + "02" + hexed[2 * at + 2:]})
        pair(f"sig-{name}-noalg", "signature", good, {**rest, field: hexed[:2 * at] + hexed[2 * at + 2:]})
    return out


if __name__ == "__main__":
    with tempfile.TemporaryDirectory() as folder:
        out = build(folder)
    assert len({line["id"] for line in out}) == len(out)
    with open(os.path.join(HERE, "new-pairs.jsonl"), "w", encoding="utf-8") as f:
        for line in out:
            f.write(json.dumps(line, ensure_ascii=False, separators=(",", ":")) + "\n")
    print("строк:", len(out))
