"""python3 half1.py OUT.jsonl — первая половина входного набора ДП-07: только байты, без ответов.

Опубликованные образцы, правки к ним, проверки format-proofs.json и пары из new-pairs.jsonl.
"""
import json, os, sys

HERE = os.path.dirname(os.path.abspath(__file__))
D2 = os.path.join(HERE, "../../../../docs/d2")


def load(name):
    with open(os.path.join(D2, name), encoding="utf-8") as f:
        return json.load(f)


def splice(hexed, at, cut, put):
    """Правка задана в байтах, строка — в hex."""
    return hexed[:2 * at] + put + hexed[2 * (at + cut):]


def lines():
    core = load("format-samples.json")
    sets = [(core, "format-refusals.json"), (load("format-votes-samples.json"), "format-votes-refusals.json")]
    for samples, _ in sets:
        for name, s in samples["образцы"].items():
            yield {"id": f"образец/{name}", "task": "read", "kind": s["вид"], "hex": s["hex"]}
    for samples, refusals in sets:
        for name, edits in load(refusals)["правки"].items():
            s = samples["образцы"][name]
            for i, (_, at, cut, put, _, _) in enumerate(edits):
                yield {"id": f"правка/{name}/{i}", "task": "read", "kind": s["вид"], "hex": splice(s["hex"], at, cut, put)}
    proofs = load("format-proofs.json")
    good = core["образцы"]["подтверждение COMMIT по X"]
    # Состав того комитета, который выдал подтверждение, веса равные.
    committee = good["поля"]["источник"]["заголовок"]["комитет"]
    validators = [{"key": k, "weight": 1} for k in core["общее"]["валидаторы"][committee]]
    for i, (_, at, cut, put, genesis, chain, expected_committee, x, _) in enumerate(proofs["путь"]):
        yield {"id": f"путь/{i}", "task": "proof-path", "hex": splice(good["hex"], at, cut, put), "genesis_id": genesis,
               "chain_id": chain, "committee": expected_committee, "op_id": x, "record_kind": None, "validators": validators}
    for i, (_, proof, key, root, _) in enumerate(proofs["ключ"]):
        yield {"id": f"ключ/{i}", "task": "proof-key", "hex": proof, "key": key, "committee_root": root}
    with open(os.path.join(HERE, "new-pairs.jsonl"), encoding="utf-8") as f:
        for line in f:
            yield json.loads(line)


if __name__ == "__main__":
    if len(sys.argv) != 2:
        sys.exit("нужно: python3 half1.py OUT.jsonl")
    seen = set()
    with open(sys.argv[1], "w", encoding="utf-8") as out:
        for line in lines():
            assert line["id"] not in seen, line["id"]
            seen.add(line["id"])
            out.write(json.dumps(line, ensure_ascii=False) + "\n")
    print("строк:", len(seen))
