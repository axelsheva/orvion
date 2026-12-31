"""Намеренные ошибки orvion-6yc.48: каждую обязана поймать серия.

python3 -I mutations.py <рабочая папка после repeat.sh>
Правит копию кода в рабочей папке, собирает и ждёт ошибку серии или другие ответы. Потом возвращает код и сверяет ответы.
"""
import os, pathlib, subprocess, sys

work = pathlib.Path(sys.argv[1]).resolve()
src = work / "bid/src"
env = os.environ | {
    "RUSTUP_TOOLCHAIN": "1.100.1", "CARGO_NET_OFFLINE": "true",
    "CARGO_HOME": str(work / "cargo-home"), "CARGO_TARGET_DIR": str(work / "bid/target"),
}
CLEAR = "    call.proof.clear();\n"
FAULTS = [
    ("проверка всегда верна", "proof.rs", "context, proof).is_ok()", "context, proof).is_ok() || true"),
    ("проверка всегда ложна", "proof.rs", "context, proof).is_ok()", "context, proof).is_ok() && false"),
    ("нет условия хеша", "proof.rs", "if self.has(Group::Hash) {", "if false {"),
    ("нет заёмов", "proof.rs", "if self.has(steps) {", "if false {"),
    ("нет условия последнего заёма", "proof.rs", "if self.has(last) {", "if false {"),
    ("нет p ≥ 1", "proof.rs", "|e, i| e.constant_bit(u8::from(i == 0)),", "|e, _| e.constant_bit(0),"),
    ("заёмы только младшей половины", "proof.rs", "for i in 0..64 {\n                let not_x", "for i in 0..32 {\n                let not_x"),
    ("пропущен один шаг заёма", "proof.rs", "                e.constrain_zero(e.add(next, borrow));", "                if i != 17 {\n                    e.constrain_zero(e.add(next, borrow));\n                }"),
    ("биты p в диапазоне и хеше разные", "proof.rs", "|e, i| e.bit(price_bit(i)),\n            );", "|e, i| e.bit(64 + price_bit(i)),\n            );"),
    ("другой порядок байтов p", "proof.rs", "PRICE_AT + 8 * (7 - i / 8) + i % 8", "PRICE_AT + i"),
    ("сверяют половину C", "proof.rs", "for (i, bit) in out.iter().enumerate() {", "for (i, bit) in out.iter().enumerate().take(128) {"),
    ("p раскрытия не связана с хешем", "proof.rs", "33..41 => Byte::Public(price[i - 33]),", "33..41 => Byte::Witness(8 * (i - 33)),"),
    ("клиент называет причину", "proof.rs", ".map_err(|_| Refused)", ".map_err(|e| Refused(format!(\"{e:?}\")))",
     "pub struct Refused;", "pub struct Refused(#[allow(dead_code)] String);"),
    ("паника не перехвачена", "proof.rs", "std::panic::catch_unwind(std::panic::AssertUnwindSafe(check)).unwrap_or(false)", "check()"),
    ("место взято от клиента", "bid.rs", "if !verify(&statement, &context(x), &call.proof)? {",
     "let theirs = Statement { place: place(&self.genesis, &call.contract, b\"auction-2\\0\\0\\0\\0\\0\\0\\0\"), ..statement.clone() };\n"
     "        if !verify(&statement, &context(x), &call.proof)? && !verify(&theirs, &context(x), &call.proof)? {"),
    ("M не сверена с cond", "bid.rs", "Relation::Bid if call.value != cond.most => Err(5),", ""),
    ("контекст не зависит от X", "bid.rs", "    call.proof.clear();\n    x.op.kind", "    call.proof.clear();\n    x.op.nullifiers = Default::default();\n    x.op.commitments = Default::default();\n    x.op.ciphertexts = Default::default();\n    x.op.root = Default::default();\n    x.context.authority = Default::default();\n    x.op.kind"),
    ("отказ программы без платы", "bid.rs", "refused(Program::Fails, PROGRAM, code, VERIFY + RUN)", "refused(Program::Refuses, PROGRAM, code, VERIFY + RUN)"),
    ("неверное доказательство без платы", "bid.rs", "refused(Program::Fails, PROOF_INVALID, 0, VERIFY)", "refused(Program::Refuses, PROOF_INVALID, 0, VERIFY)"),
    ("доказательство функции вне связь", "../../code/prototype/src/node.rs", 'Kind::Call { body } => (b"call", body),', 'Kind::Call { body } => (b"call", &body[..body.len().min(129)]),'),
    ("открытый источник принят", "bid.rs", " || call.source.is_some()", ""),
    ("занятый ключ не держат", "bid.rs", "self.open.values().any(|key| *key == call.commitment)", "false"),
    ("предел не покрывает запуск", "bid.rs", "call.limit < VERIFY + RUN", "call.limit < VERIFY"),
    ("недоступная проверка стала отказом", "bid.rs", "&call.proof)? {", "&call.proof).unwrap_or(false) {"),
    ("цена в ответе ставки", "bid.rs", "Relation::Bid => Ok(Bid {\n                height,\n                price: None,", "Relation::Bid => Ok(Bid {\n                height,\n                price: Some(call.value),"),
    # Их нашёл проверяющий: первая версия серии почти все пропускала.
    ("имя отношения не входит в открытые данные", "proof.rs", 'Relation::Reveal => b"orvion/reveal/1",', 'Relation::Reveal => b"orvion/bid/1\\0\\0\\0",'),
    ("C не входит в открытые данные", "proof.rs", "        out.extend_from_slice(&self.st.commitment);\n", ""),
    ("место не входит в открытые данные", "proof.rs", "        out.extend_from_slice(&self.st.place);\n", ""),
    ("число не входит в открытые данные", "proof.rs", "        out.extend_from_slice(&self.st.value.to_be_bytes());\n", ""),
    ("контекст без предела", "bid.rs", CLEAR, CLEAR + "    call.limit = 0;\n"),
    ("контекст без версии программы", "bid.rs", CLEAR, CLEAR + "    call.program = Raw::default();\n"),
    ("контекст без ключа запроса", "bid.rs", CLEAR, CLEAR + "    x.context.authority = Raw::default();\n"),
    ("контекст без срока", "bid.rs", CLEAR, CLEAR + "    x.op.deadline = 0;\n"),
    ("контекст без комиссии", "bid.rs", CLEAR, CLEAR + "    x.op.commission = 0;\n"),
    ("место без контракта", "bid.rs", "genesis, contract, section] {", "genesis, section] {"),
    ("место без genesis ID", "bid.rs", "genesis, contract, section] {", "contract, section] {"),
    ("другой байт места", "bid.rs", "const PLACE: u8 = 0x0d;", "const PLACE: u8 = 0x0e;"),
    ("другая метка", "bid.rs", "pub const LABEL: u8 = 0x0c;", "pub const LABEL: u8 = 0x0b;"),
    ("контракт и раздел вызова не сверены", "bid.rs", "let known = here == (self.contract, self.name, self.program);", "let known = here.2 == self.program;"),
    ("ставка на H₁ отклонена", "bid.rs", "Relation::Bid if height > cond.h1", "Relation::Bid if height >= cond.h1"),
    ("раскрытие на H₁ принято", "bid.rs", "Relation::Reveal if height <= cond.h1", "Relation::Reveal if height < cond.h1"),
    ("раскрытие на H₂ отклонено", "bid.rs", "height > cond.h2 =>", "height >= cond.h2 =>"),
    ("ABORT записал ставку", "bid.rs", "if let (true, Some(", "if let (_, Some("),
]


def series():
    build = subprocess.run(["cargo", "build", "--release", "--locked"], cwd=work / "bid", env=env, capture_output=True, text=True)
    if build.returncode:
        raise SystemExit(f"не собралось:\n{build.stderr[-3000:]}")
    return subprocess.run([work / "bid/target/release/bid", "run", "1"], capture_output=True, text=True)


honest = series()
if honest.returncode:
    raise SystemExit("серия без ошибок не прошла")
missed = 0
for what, name, *pairs in FAULTS:
    text = wrong = (src / name).read_text(encoding="utf-8")
    for old, new in zip(pairs[::2], pairs[1::2]):
        if wrong.count(old) != 1:
            raise SystemExit(f"{what}: место найдено {wrong.count(old)} раз")
        wrong = wrong.replace(old, new)
    try:
        (src / name).write_text(wrong, encoding="utf-8")
        got = series()
    finally:
        (src / name).write_text(text, encoding="utf-8")
    caught = got.returncode != 0 or got.stdout != honest.stdout
    missed += not caught
    why = next((l[-30:] for l in reversed(got.stderr.splitlines()) if "panicked" in l), "") if got.returncode else "ответы другие" if caught else ""
    print(f"{'поймана' if caught else 'ПРОПУЩЕНА'}: {what}  {why}", flush=True)
if series().stdout != honest.stdout:
    raise SystemExit("код не вернулся")
print(f"ошибок {len(FAULTS)}, пропущено {missed}")
sys.exit(missed != 0)
