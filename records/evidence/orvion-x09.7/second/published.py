"""Сверяет вторую программу с опубликованными ответами авторов описаний (docs/d2).

Запуск: python3 -B published.py [ПАПКА docs/d2]
"""

import json
import sys
from pathlib import Path

import second as s


def load(docs, name):
    return json.loads((docs / f"{name}.json").read_text(encoding="utf-8"))


def pairs(docs):
    for samples, refusals in (("format-samples", "format-refusals"), ("format-votes-samples", "format-votes-refusals")):
        published = load(docs, samples)["образцы"]
        for name, sample in published.items():
            read = {"id": name, "task": "read", "kind": sample["вид"]}
            yield "образцы", name, sample["поля"], s.answer({**read, "hex": sample["hex"]}).get("fields")
        for name, edits in load(docs, refusals)["правки"].items():
            raw = bytes.fromhex(published[name]["hex"])
            for index, (field, offset, removed, inserted, length, expected) in enumerate(edits):
                changed = raw[:offset] + bytes.fromhex(inserted) + raw[offset + removed :]
                assert len(changed) == length, (name, index)
                got = s.answer({"id": name, "task": "read", "kind": published[name]["вид"], "hex": changed.hex()})
                yield "правки", f"{name}/{index}/{field}", expected, got.get("refusal", "принято")
    proofs = load(docs, "format-proofs")
    base = bytes.fromhex(load(docs, "format-samples")["образцы"]["подтверждение COMMIT по X"]["hex"])
    for name, offset, removed, inserted, genesis, chain, committee, op_id, expected in proofs["путь"]:
        changed = base[:offset] + bytes.fromhex(inserted) + base[offset + removed :]
        q = {"id": name, "task": "proof-path", "hex": changed.hex(), "genesis_id": genesis, "chain_id": chain,
             "committee": committee, "op_id": op_id, "record_kind": None, "validators": None}
        yield "путь", name, expected, s.answer(q).get("step")
    for name, proof, key, root, expected in proofs["ключ"]:
        q = {"id": name, "task": "proof-key", "hex": proof, "key": key, "committee_root": root}
        yield "ключ", name, expected, s.answer(q).get("step")


def main(docs="../../../../docs/d2"):
    total, wrong = {}, []
    for group, name, expected, got in pairs(Path(docs)):
        total[group] = total.get(group, 0) + 1
        if expected != got:
            wrong.append((group, name, str(expected)[:120], str(got)[:120]))
    for group, count in total.items():
        print(f"{group}: {count} пар, различий {sum(w[0] == group for w in wrong)}")
    for row in wrong[:20]:
        print("различие:", *row)
    sys.exit(1 if wrong or len(total) != 4 else 0)


if __name__ == "__main__":
    main(*sys.argv[1:])
