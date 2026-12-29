"""Самопроверка второй программы на своих входах, без образцов первой стороны."""

import subprocess
import tempfile
import unittest
from pathlib import Path

import second as s


def sign(seed, data, context):
    with tempfile.TemporaryDirectory() as d:
        d = Path(d)
        key = d / "key.pem"
        subprocess.run(
            ["openssl", "genpkey", "-algorithm", "ML-DSA-65", "-pkeyopt", "hexseed:" + seed, "-out", key], check=True
        )
        public = subprocess.run(
            ["openssl", "pkey", "-in", key, "-pubout", "-outform", "DER"], check=True, capture_output=True
        ).stdout[-1952:]
        (d / "m").write_bytes(data)
        subprocess.run(
            ["openssl", "pkeyutl", "-sign", "-inkey", key, "-rawin", "-in", d / "m", "-out", d / "s",
             "-pkeyopt", "hexcontext-string:" + context.hex()],
            check=True,
        )
        return public, (d / "s").read_bytes()


class Reading(unittest.TestCase):
    INTENT = {
        "chain_id": "N", "intent_v": 1, "kind": 1, "source": "11" * 32, "recipient": "22" * 32, "amount": 25,
        "expiry": 50, "replay_key": "33" * 16, "fee_limit": 0, "priority": 2, "mode": 1, "protection_v": 1,
    }

    def read(self, kind, raw):
        return s.answer({"id": "x", "task": "read", "kind": kind, "hex": raw.hex()})

    def test_intent_reads_back_and_refuses_by_first_violation(self):
        raw = s.encode(s.intent, self.INTENT)
        named = {**self.INTENT, "kind": "TRANSFER", "priority": "Standard", "mode": "MODEL"}
        self.assertEqual(self.read("намерение", raw)["fields"], named)
        for bad, refusal in [
            (raw[:-1], "обрыв"),
            (raw + b"\0", "лишнее"),
            (b"\0" + raw[1:], "метка"),
            (raw[:2] + b"\0\2" + raw[4:], "версия"),
            (raw[:4] + b"\2" + raw[5:], "код"),
            (raw[:69] + bytes(8) + raw[77:], "предел"),
        ]:
            self.assertEqual(self.read("намерение", bad)["refusal"], refusal, bad.hex())

    def test_certificate_needs_more_than_two_thirds(self):
        head = {
            "версия": 1, "вид": 0x82, "алгоритм": 1, "genesis_id": "aa" * 32, "chain_id": "N", "комитет": "KA",
            "epoch": 3, "rules_v": 1, "h": 41, "r": 0, "блок": "bb" * 32,
        }
        signed_bytes = s.set_message(head)
        members = [sign(f"{i:064x}", signed_bytes, s.ctx(0x82)) for i in range(1, 5)]
        validators = [{"key": key.hex(), "weight": 1} for key, _ in members]

        def step(numbers):
            cert = {**head, "подписи": [{"номер": n, "подпись": members[n][1].hex()} for n in numbers]}
            raw = s.encode(s.signature_set, cert)
            return s.answer(
                {"id": "x", "task": "certificate", "hex": raw.hex(), "validators": validators}
            ).get("step", "отказ")

        self.assertEqual(step([0, 1, 2]), 0)
        self.assertEqual(step([0, 1]), 3)
        self.assertEqual(step([0, 1, 1]), "отказ")

    def test_damaged_accepted_record_loses_the_journal(self):
        journal = bytes([7]) * 32
        data = s.encode(s.NODE_LOG[2][1], {"версия": 1, "h": 1, "хеш снимка": "cc" * 32, "корень": "dd" * 32})
        head = len(data).to_bytes(4, "big") + (1).to_bytes(8, "big") + b"\2" + data
        digest = s.H(0x40, journal + head[4:])
        part = head + digest
        mark = {
            "версия": 1, "номер журнала": journal.hex(), "группа": 1, "последняя запись": 1,
            "хеш последней записи": digest.hex(), "файл конца": 1, "место конца": len(part), "первый нужный файл": 1,
            "хеш перед ним": journal.hex(), "хеш границы": "00" * 32,
        }
        raw = s.encode(s.boundary, mark)[:-32]
        raw += s.H(0x41, raw)

        def run(content):
            return s.answer(
                {"id": "x", "task": "journal", "journal_id": journal.hex(), "boundary_a": raw.hex(),
                 "boundary_b": raw.hex(), "parts": {"1": content.hex()}}
            )["result"]

        self.assertEqual(run(part), "принят")
        self.assertEqual(run(part + bytes(4096) + b"tail"), "принят")
        self.assertEqual(run(part[:20] + bytes([part[20] ^ 1]) + part[21:]), "журнал утрачен")
        self.assertEqual(run(part[:-1]), "журнал утрачен")


if __name__ == "__main__":
    unittest.main()
