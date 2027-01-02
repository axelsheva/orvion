"""Намеренные ошибки пакета `chain` и местного перевода в `ledger`: каждую должен поймать хотя бы один их тест.

Запуск: python3 records/evidence/orvion-x09.26/mutate.py <пустая папка для копий>
Код 0 — без ошибки тесты прошли, а с каждой ошибкой хотя бы один тест отказал.
"""
import concurrent.futures, os, pathlib, queue, re, shutil, signal, subprocess, sys

ROOT = pathlib.Path(__file__).resolve().parents[3]
WORK = pathlib.Path(sys.argv[1]).resolve()
LIB, RUN, FILE = "crates/chain/src/lib.rs", "crates/chain/src/run.rs", "crates/chain/src/genesis.rs"
LOCAL, STATE, INTAKE = (f"crates/ledger/src/{name}.rs" for name in ("local", "state", "intake"))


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
    # Из чтения проверяющего: запрос клиента.
    ("метод подачи любой", always(RUN, "request.method == Method::Submit")),
    ("метод статуса любой", always(RUN, "request.method == Method::Status")),
    ("позиция подачи любая", always(RUN, "\n            request.request_id.position == position(intent.source)")),
    ("позиция статуса любая", always(RUN, "\n            request.request_id.position == status.op_id.position")),
    ("право другого комитета берут", always(RUN, "home == *self.ledger()?.owner()")),
    ("подал не отправитель", always(RUN, "request.authority == intent.source")),
    # Чужая запись.
    ("своя запись как подтверждение", always(RUN, "\n            *brought.owner != *self.ledger()?.owner()")),
    ("итог не от D", always(RUN, "binding.decider == *brought.owner")),
    ("X не от намерения", always(RUN, "op_id == binding.op_id")),
    ("привязал не комитет отправителя", always(RUN, "home == *brought.owner")),
    ("намерение другой сети", always(RUN, "\n            intent.fields().chain_id == settings.chain_id")),
    ("привязка не по карте", always(RUN, "binding_in(binding)? == expected")),
    ("комитет не участник", always(RUN, "\n            expected.members.as_slice().contains(self.ledger()?.owner())")),
    ("свидетельство о другой X", always(RUN, "binding_in(binding)? == *known")),
    ("свидетель не участник", always(RUN, "members.contains(brought.owner)")),
    ("сторона не та", always(RUN, "side(members, brought.owner) == given")),
    ("эпоху привязки берут свою", [(RUN, "epoch: number(brought.epoch)?", "epoch: state.settings.epoch")]),
    ("привязка рядом с ABORT молчит дважды", [(RUN, "return Ok(self.silent.insert(binding.op_id));", "return Ok(true);")]),
    # Сборка.
    ("полный блок не останавливает сборку", [(LIB, "if used + more + YIELD > BLOCK_MAX {", "if false {")]),
    ("полный блок рвёт пару", [(LIB, "if source.is_some() && !aborted.is_empty() {", "if false {")]),
    ("следующие подтверждения не ждут", [(LIB, "left.extend(rest.map(|(place, ..)| (place, None)));", "let _ = rest;")]),
    ("каждый отказ начинает сборку заново", [(LIB, "|| run::is_paired(entry, &aborted) {", "|| source.is_some() {")]),
    ("отказ пары не начинает сборку заново", [(LIB, " || run::is_paired(entry, &aborted) {", " {")]),
    ("сертификат при сборке не проверяют", [(LIB, "if known.is_none() {\n                caller.certifies(source)", "if false {\n                caller.certifies(source)")]),
    ("путь при сборке не проверяют", [(LIB, "            .and_then(|()| run::proven(self, source, &confirm))\n", "")]),
    ("повтор записи доходит до разбора пар", [(LIB, "run::once(seen.insert((at, confirm.path.place)))", "run::once(seen.insert((at, confirm.path.place)) || true)")]),
    ("источник по всем байтам, а не по блоку", [(LIB, "sources.iter().position(|k| k.header == source.header)", "sources.iter().position(|k| k == source)")]),
    ("отвергнутый вход отнимает место", [(LIB, "                    left.insert(place, Some(fault));\n                    if run", "                    left.insert(place, Some(fault));\n                    used += more;\n                    if run")]),
    ("время сборки любое", [(LIB, "if time <= self.time {", "if false {")]),
    # Состояние и файл.
    ("право без денег в корне", [(LIB, "if !account.exists {", "if false {")]),
    ("израсходованный ключ не в корне", [(LIB, "pairs.push((*right, Key::Spent(spent), op_id));", "let _ = (spent, op_id);")]),
    ("место сертификата не сверяют", [(LIB, " || certificate.place != block.header.place", "")]),
    ("отказ повтора при запуске не замечают", [(LIB, "_ => Err(store::Error::Lost(\"принятый блок не исполняется\")),", "_ => Ok(self.clone()),")]),
    ("второй раздел genesis берут", [(FILE, "if section.0.any(|(_, line)| line == \"[genesis]\") {", "if false {")]),
    ("лишние нули берут", [(FILE, ".filter(|n: &u64| n.to_string() == word)", ".filter(|_: &u64| true)")]),
    # Перевод внутри одного комитета, orvion-x09.28.
    ("сторона B записана как A", [(RUN, "&[], Some(side))?", "&[], side.into_sender())?"), (LOCAL, "    Recipient,\n}\n", "    Recipient,\n}\n\nimpl Side {\n    pub fn into_sender(self) -> Option<Self> {\n        Some(Self::Sender)\n    }\n}\n")]),
    ("«итог» ссылается на другую запись", [(RUN, "if is_outcome {", "if outcome.is_none() || is_outcome && false {")]),
    ("лишний учёт свидетельства", [(LOCAL, "    due.push_back((who, result));\n", "    due.push_back((who, Content::Evidence { op_id: op_id(), participant: me.clone(), verdict: crate::record::Verdict::Prepared, height: decider.height }));\n    due.push_back((who, result));\n"), (STATE, "self.bindings.get(&op_id).is_some_and(is_local)", "false")]),
    ("B проверяют после отказа A", [(LOCAL, "            due.push_back((Sender, refuse(&intent.source, reason)));\n", "            due.push_back((Sender, refuse(&intent.source, reason)));\n            if let Err(reason) = check_recipient(participant, binding)? {\n                due.push_back((Recipient, refuse(&intent.recipient, reason)));\n            }\n")]),
    ("«нет» вместо возврата", [(LOCAL, "[Posting::Return(held), Posting::Nothing]", "[Posting::Nothing, Posting::Nothing]")]),
    ("второе применение пропущено", [(LOCAL, ".zip(postings) {", ".zip(postings).take(1) {")]),
    ("остаток цепочки не сверяют", [(STATE, "            && *expected != record.content\n", "            && false && *expected != record.content\n")]),
    ("свидетельство о местной X учитывают", [(STATE, "self.bindings.get(&op_id).is_some_and(is_local)", "false")]),
    ("местную X готовят без привязки", [(STATE, "if is_local(binding) =>", "if false && is_local(binding) =>")]),
    ("участник назван дважды", [(INTAKE, "    members.dedup();\n", "")]),
    ("местной X шлют сообщения", [(INTAKE, "let asked = if is_local(&binding) {", "let asked = if false {")]),
    ("цепочку не пишут", [(RUN, "        self.local()?;\n", "")]),
    ("местная привязка спорит с картой", [(STATE, "                        participant.leads(&self.owner, &binding)?;\n", "")]),
    ("чужая пара начинает сборку заново", [(RUN, "            .filter(|binding| binding.members.as_slice().contains(me))\n", "            .filter(|_| me == me)\n")]),
    ("зачисление не создаёт право", [(STATE, "        account.exists = true;\n", "")]),
    ("зачисленное не свободно", [(STATE, "        balances.free = balances.free.checked_add(sum)?;\n", "")]),
    ("ожидаемое не снимают", [(STATE, "        balances.pending_credit = balances.pending_credit.checked_sub(sum)?;\n", "")]),
]


def start(copy, target):
    """Своя группа процессов: по сроку останавливают и тесты, а не только Cargo."""
    command = ["cargo", "test", "-p", "chain", "-p", "ledger", "--locked", "--lib", "--tests", "--no-fail-fast", "--target-dir", str(target)]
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
    assert text.count("\nrunning ") == 3, f"{name}: не собралось\n{text[-3000:]}"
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
