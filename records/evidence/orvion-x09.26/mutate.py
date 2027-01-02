"""Намеренные ошибки пакета `chain`: каждую должен поймать хотя бы один тест пакета.

Запуск: python3 records/evidence/orvion-x09.26/mutate.py <пустая папка для копий>
Код 0 — без ошибки тесты прошли, а с каждой ошибкой хотя бы один тест отказал.
"""
import concurrent.futures, os, pathlib, queue, re, shutil, signal, subprocess, sys

ROOT = pathlib.Path(__file__).resolve().parents[3]
WORK = pathlib.Path(sys.argv[1]).resolve()
LIB, RUN, FILE = "crates/chain/src/lib.rs", "crates/chain/src/run.rs", "crates/chain/src/genesis.rs"


def skip(line):
    """Строка условия `(верно ли, …)` становится всегда верной."""
    return [(LIB, f"({line}", f"(true || {line}")]


def always(file, condition):
    return [(file, f"need({condition}", f"need(true || {condition}")]


BUGS = [
    # Условия 1–4, R-2.
    ("не сверяют genesis", skip("place.genesis_id == self.genesis_id,")),
    ("не сверяют сеть", skip("place.chain_id == self.settings.chain_id,")),
    ("не сверяют комитет", skip("place.committee == *self.committee(),")),
    ("не сверяют эпоху", [(LIB, "place.epoch.get() == self.settings.epoch.get(),", "true,")]),
    ("не сверяют высоту", [(LIB, "place.height.get() == self.height() + 1,", "true,")]),
    ("не сверяют ссылку", [(LIB, "header.parent == self.parent,", "true,")]),
    ("время может стоять", skip("header.time > self.time,")),
    ("не сверяют записи", skip("body.records == expected.block.body.records,")),
    ("не сверяют число записей", skip("given.records == own.records,")),
    ("не сверяют корень", skip("given.root == own.root,")),
    ("не сверяют хеш журнала", skip("given.journal == own.journal,")),
    ("не сверяют хеш тела", skip("given.body == own.body,")),
    ("нет предела размера", [(LIB, "if bytes.len() > BLOCK_MAX {", "if false {")]),
    ("чужие правила — «форма»", [(LIB, "refusal == Refusal::Version && names_other_rules(bytes)", "false")]),
    ("чужая версия — «правила»", [(LIB, "names_other_rules(bytes)", "true")]),
    # Источники и входы.
    ("лишний источник пропускают", [(LIB, "if named < sources.len() {", "if false {")]),
    ("порядок источников любой", [(LIB, "if place > named {", "if false {")]),
    ("источник повторяют", [(LIB, "if sources[..place].iter().any(|s| s.header == source.header) {", "if false {")]),
    ("сертификат не проверяют", [(LIB, "            caller.certifies(source)?;\n        }\n        for confirm", "        }\n        for confirm")]),
    ("без функции проверки верят", [(LIB, "            Some(certified) if certified(source) => Ok(()),", "            Some(certified) if certified(source) => Ok(()),\n            None => Ok(()),")]),
    ("путь не проверяют", [(RUN, "    proof::check_path(source, &confirm.path, &trusted, |_| true)\n        .map_err(|_| wrong(\"путь до записи не сходится\"))", "    let _ = (source, &confirm.path, &trusted);\n    Ok(())")]),
    ("подпись клиента не проверяют", always(RUN, "\n        proof::signed(")),
    ("разрешил кто угодно", always(RUN, "\n            proof::right(&submit.permit.key)")),
    ("обратился кто угодно", always(RUN, "\n            proof::right(&appeal.key)")),
    ("обращение не проверяют", [(RUN, "        check(Purpose::Appeal, appeal, message, caller)\n", "        let _ = (message, caller);\n        Ok(())\n")]),
    ("вход без записи верен", always(RUN, "\n            may_be_silent")),
    # Порядок и исполнение.
    ("корень до исполнения", [(LIB, "root: next.root(),", "root: self.root(),")]),
    ("итоги по сроку после входов", [(RUN, "        for op_id in late {\n            run.settle(op_id)?;\n        }\n        Ok(run)", "        let _ = late;\n        Ok(run)"),
                                       (RUN, "    pub fn finish(self) -> Result<(Ledger<Bytes>, Vec<Record>), Halt> {\n", "    pub fn finish(mut self) -> Result<(Ledger<Bytes>, Vec<Record>), Halt> {\n        let now = self.decider()?.height.0;\n        let late: Vec<_> = self.decider()?.bindings.iter().filter(|(x, b)| b.intent.fields().expiry.height().0 < now && !self.decider().unwrap().results.contains_key(*x)).map(|(x, _)| *x).collect();\n        for x in late {\n            self.settle(x)?;\n        }\n")]),
    ("срок наступает на высоту позже", [(RUN, "binding.intent.fields().expiry.height() < height", "binding.intent.fields().expiry.height().0.get() + 1 < height.0.get()")]),
    ("итог не применяют у своего комитета", [(RUN, "                && to == *self.ledger()?.owner()", "                && false && to == *self.ledger()?.owner()")]),
    ("своё свидетельство не учитывают", [(RUN, "                && self.decider()?.bindings.contains_key(&op_id)", "                && false && self.decider()?.bindings.contains_key(&op_id)")]),
    ("привязка рядом с ABORT даёт запись", [(RUN, "if aborted.contains_key(&binding.op_id) {", "if false && aborted.contains_key(&binding.op_id) {")]),
    ("привязка рядом с COMMIT молчит", [(RUN, "Content::Outcome(result) if result.basis != Basis::Complete => {", "Content::Outcome(result) => {")]),
    ("ABORT раньше привязки не находит её", [(RUN, "None => aborted.get(&op_id),", "None => None,")]),
    ("нет предела итогов по сроку", [(RUN, "            .take(EXPIRED)\n", "")]),
    # Журнал.
    ("принимают до границы журнала", [(LIB, "        let journal = self.journal.commit(group, Vec::new)?;\n", "        let journal = self.journal;\n        let _ = group;\n")]),
    ("чужой сертификат принимают", [(LIB, "if certificate.block != next.parent || certificate.place != block.header.place {", "if false {")]),
    ("блок не к месту принимают", [(LIB, "if block.header.parent != self.state.parent {", "if false {")]),
    ("после запуска состояние начальное", [(LIB, "state = before.replay(data);", "state = before.replay(data).map(|_| before.clone());")]),
    # Нехватка.
    ("нехватка как «неверен»", [(LIB, "Err(Halt::Lack(lack)) => Answer::Unchecked(lack),\n        }\n    }\n\n    fn checked", "Err(Halt::Lack(_)) => Answer::Invalid(Fault::Rule(2, \"нехватка\")),\n        }\n    }\n\n    fn checked")]),
    ("нехватка при сборке как «неверен»", [(LIB, "            Halt::Lack(lack) => Answer::Unchecked(lack),", "            Halt::Lack(_) => Answer::Invalid(Fault::Rule(2, \"нехватка\")),")]),
    # Файл опыта.
    ("пометку TEST не требуют", [(FILE, "            _ => self.wrong(\"нет пометки TEST\"),", "            _ => Ok(()),")]),
]


def start(copy, target):
    """Своя группа процессов: по сроку останавливают и тесты, а не только Cargo."""
    command = ["cargo", "test", "-p", "chain", "--locked", "--lib", "--tests", "--no-fail-fast", "--target-dir", str(target)]
    process = subprocess.Popen(command, cwd=copy, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True, start_new_session=True)
    try:
        return process.communicate(timeout=300)[0]
    except subprocess.TimeoutExpired:
        os.killpg(process.pid, signal.SIGKILL)
        process.communicate()
        return None


def check(folder, name, edits):
    copy = folder / "copy"
    shutil.rmtree(copy, ignore_errors=True)
    copy.mkdir(parents=True)
    for item in ("Cargo.toml", "Cargo.lock", "rust-toolchain.toml"):
        shutil.copy(ROOT / item, copy)
    for item in ("crates", "docs", "records/evidence"):
        (copy / item).parent.mkdir(parents=True, exist_ok=True)
        # Время файла новое: со старым Cargo взял бы сборку прошлой ошибки.
        shutil.copytree(ROOT / item, copy / item, copy_function=shutil.copyfile)
    for file, old, new in edits:
        path = copy / file
        text = path.read_text(encoding="utf-8")
        assert text.count(old) == 1, f"{name}: правка нашла {text.count(old)} мест: {old}"
        path.write_text(text.replace(old, new), encoding="utf-8")
    text = start(copy, folder / "target")
    if text is None:
        return None
    assert text.count("\nrunning ") == 2, f"{name}: не собралось\n{text[-3000:]}"
    return sorted(re.findall(r"^test (?:[\w:]*::)?(\w+) \.\.\. FAILED", text, re.M))


folders = queue.SimpleQueue()
for number in range(4):
    folders.put(WORK / str(number))


def run(case):
    folder = folders.get()
    try:
        return check(folder, *case)
    finally:
        folders.put(folder)


for name, edits in BUGS:
    for file, old, _ in edits:
        found = (ROOT / file).read_text(encoding="utf-8").count(old)
        assert found == 1, f"{name}: правка нашла {found} мест: {old}"
clean = run(("без ошибки", []))
wrong = clean != []
print(f"РАСХОЖДЕНИЕ: без ошибки: {clean}" if wrong else "совпало: без ошибки", flush=True)
with concurrent.futures.ThreadPoolExecutor(4) as pool:
    for (name, _), failed in zip(BUGS, pool.map(run, BUGS)):
        wrong |= not failed
        verdict = "ЗАВИСЛА" if failed is None else "поймана" if failed else "НЕ ПОЙМАНА"
        print(f"{verdict}: {name}: {', '.join(failed or [])}", flush=True)
print(f"ошибок {len(BUGS)}. " + ("ЕСТЬ РАСХОЖДЕНИЯ" if wrong else "ВСЁ СОВПАЛО"))
sys.exit(wrong)
