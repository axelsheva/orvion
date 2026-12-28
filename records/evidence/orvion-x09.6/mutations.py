"""Намеренные ошибки в пакете format: каждую обязаны поймать тесты. Запуск из корня копии: python3 -B records/evidence/orvion-x09.6/mutations.py"""
import subprocess,re
F='crates/format/src/'
M=[('swap fields epoch/bound_map','record.rs','        "epoch" epoch: Number,\n        "bound_map" bound_map: Number,\n','        "epoch" bound_map: Number,\n        "bound_map" epoch: Number,\n'.replace('"epoch" bound_map','"bound_map" bound_map').replace('"bound_map" epoch','"epoch" epoch')),
('swap names only','record.rs','"released" released','"accrued" released'),
('limit of index','block.rs','Num<2, 0, 99>','Num<2, 0, 100>'),
('positive to number','record.rs','"seq" seq: Positive,\n        "содержание"','"seq" seq: Number,\n        "содержание"'),
('algorithm any','record.rs','Algorithm = b"\\x01", Code','Algorithm = b"\\x00", Code'),
('members rule','record.rs','if first == second','if first != first && first == second'),
('order allows equal','block.rs','index(a) < index(b)','index(a) <= index(b)'),
('rows overlap','root.rs','a.end <= b.start','a.start <= b.start'),
('row empty','root.rs','self.start < self.end','self.start <= self.end'),
('round rule','block.rs','self.kind == RoundKind::Skip ||','true ||'),
('certified','block.rs','if certificate.kind == VoteKind::Precommit','if certificate.kind != VoteKind::Prevote || true'),
('block limit','block.rs','<= BLOCK_MAX {','<= BLOCK_MAX + 1 {'),
('extra bytes','wire.rs','if input.0.is_empty() {','if input.0.len() < 2 {'),
('option code','wire.rs','            [1] => T::get(input).map(Some),\n            _ => Err(Refusal::Code),','            _ => T::get(input).map(Some),'),
('frame length','node.rs','(1..=DATA_MAX)','(0..=DATA_MAX)'),
('frame purpose','node.rs','hash(0x40','hash(0x41'),
('label max','wire.rs','(1..=32).contains(&length)','(1..=33).contains(&length)'),
('list max lower','root.rs','siblings: List<Hash, 0, 256>','siblings: List<Hash, 0, 255>'),
('frame max lower','node.rs','(1..=DATA_MAX)','(1..DATA_MAX)'),
('label max lower','wire.rs','(1..=32).contains(&length)','(1..=31).contains(&length)'),
('source and recipient','record.rs','"source" source: Right,\n        "recipient" recipient: Right,','"source" recipient: Right,\n        "recipient" source: Right,'),
('fee and fee_base','record.rs','"fee" fee: Number,\n        "fee_base" fee_base: Number,','"fee" fee_base: Number,\n        "fee_base" fee: Number,'),
('sides','record.rs','1 Sender "отправитель", 2 Recipient "получатель"','1 Recipient "отправитель", 2 Sender "получатель"'),
('verdicts','record.rs','0 Prepared "PREPARED",\n        1 Replay "REPLAY",\n        2 Conflict "CONFLICT",\n        3 Insufficient','0 Prepared "PREPARED",\n        1 Replay "REPLAY",\n        2 Insufficient "CONFLICT",\n        3 Conflict'),
('read answers','record.rs','1 Pending "PENDING", 2 Commit "COMMIT", 3 Abort','1 Abort "PENDING", 2 Commit "COMMIT", 3 Pending'),
('permit and appeal','block.rs','"разрешение" permit: Permit,\n        "обращение" appeal: Permit,','"разрешение" appeal: Permit,\n        "обращение" permit: Permit,'),
('postings','record.rs','2 Credit(Moved) "зачисление",\n        3 Return(Moved) "возврат"','2 Return(Moved) "зачисление",\n        3 Credit(Moved) "возврат"'),
('header root','block.rs','"корень" root: Hash,\n        "хеш журнала" journal: Hash,','"корень" journal: Hash,\n        "хеш журнала" root: Hash,'),
('list max','root.rs','siblings: List<Hash, 0, 256>','siblings: List<Hash, 0, 257>'),
]


def run(errors):
    for n, f, a, b in errors:
        p = F + f
        s = open(p, encoding="utf8").read()
        assert s.count(a) == 1, (n, s.count(a))
        open(p, "w", encoding="utf8").write(s.replace(a, b))
        try:
            r = subprocess.run("AWS_LC_SYS_USE_SYSTEM=0 cargo test -q -p format", shell=True, capture_output=True, text=True)
            o = r.stdout + r.stderr
            bad = re.findall(r"^    (\w*samples::\w+)$", o, re.M)
            print("caught" if r.returncode and bad else "BUILD" if r.returncode else "MISSED", n, sorted(set(bad))[:3], "" if bad else re.findall(r"^error.*", o, re.M)[:2])
        finally:
            open(p, "w", encoding="utf8").write(s)


if __name__ == "__main__":
    run(M)
