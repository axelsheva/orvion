"""Намеренные ошибки очередей `net`: python3 records/evidence/orvion-x09.23/mutate.py ПАПКА_СБОРКИ

Каждая ошибка — своя копия пакетов и свой прогон тестов `exchange` и двух тестов `format`. Код 0: без ошибки тесты прошли, каждую ошибку
поймал хотя бы один тест. Прогон дольше 5 минут останавливают, это тоже расхождение. Сеть не нужна.
"""
import concurrent.futures, os, pathlib, queue, re, shutil, signal, subprocess, sys

ROOT = pathlib.Path(__file__).resolve().parents[3]
WORK = pathlib.Path(sys.argv[1]).resolve()
CODE, FORMAT = "crates/net/src/exchange.rs", "crates/format/src/net.rs"
LIMIT = "while count > MESSAGES || bytes > BYTES {"
COUNT = "self.items.len() + usize::from(self.started.is_some()) + 1"

# Первые пятнадцать — из критерия AC-7, остальные добавил автор.
BUGS = [
    ("одна очередь на все классы", [(CODE, "    class as usize - 1\n", "    (class as usize).min(1) - 1\n")]),
    ("предел только по числу", [(CODE, LIMIT, "while count > MESSAGES {")]),
    ("подпись раньше очереди", [(CODE, "        let code = message.method().code();\n",
        "        if matches!(message.method(), Method::Submit(_)) {\n"
        "            let received = Received { message, mark: None };\n"
        "            return self.judge(&received, Verdict::NotPermitted, Instant::now());\n        }\n"
        "        let code = message.method().code();\n")]),
    ("«перегрузка» в общей очереди приёма", [(CODE, "let is_put = if is_notice {", "let is_put = if false {")]),
    ("«перегрузка» в общей очереди отправки", [(CODE, "\n        if is_notice {", "\n        if false {")]),
    ("ответ на «перегрузку»", [(CODE, "} else if !is_notice && matches!", "} else if matches!")]),
    ("вытесняют собственный голос", [(CODE, "(class == K1 && !old.is_own_vote)", "(class == K1)")]),
    ("вытесняют начатое сообщение", [(CODE, "        if let (false, K4 | K5, Some(question)) =",
        "        if !is_put && class == K1 {\n            self.sending[0].clear();\n        }\n"
        "        if let (false, K4 | K5, Some(question)) =")]),
    ("высоту сверяют с чужим комитетом", [(CODE, "finalized.get(committee).is_some_and(",
        "finalized.values().next().filter(|_| committee.as_str() != \"\").is_some_and(")]),
    ("строгий приоритет без доли", [(CODE, "once(TURNS[self.0])", "once(K1)")]),
    ("класс выбирают раз на сообщение", [
        (CODE, "        let class = self.send_turn.next(|class| {\n",
               "        let busy = CLASSES.into_iter().find(|class| !self.sending[place(*class)].is_empty());\n"
               "        let class = busy.or_else(|| self.send_turn.next(|class| {\n"),
        (CODE, "        });\n        let Some(class) = class else {", "        }));\n        let Some(class) = class else {")]),
    ("номер ставят при постановке", [
        (CODE, "            number: Num::new(1)?,\n", "            number: {\n                self.sent += 1;\n                Num::new(self.sent)?\n            },\n"),
        (CODE, "            self.sent += 1;\n            let number = Num::new(self.sent)?;\n", "            let number = waiting.message.envelope().number;\n")]),
    ("К3 закрывают по строке 7", [(CODE, "            K3 => {\n", "            K3 if true => Err(Closed::Wrong),\n            K3 => {\n")]),
    ("К2 закрывают на втором нарушении", [(CODE, "const WRONG: usize = 3;", "const WRONG: usize = 2;")]),
    ("нарушения считают без срока", [(CODE, ">= WRONG_TERM", ">= WRONG_TERM * 1_000")]),
    ("пауза больше 60 с", [(CODE, "limit.min(base * (900 + chance % 201) / 1_000)", "base * (900 + chance % 201) / 1_000")]),
    ("пауза растёт без предела", [(CODE, "limit.min(1_000 << self.0)", "1_000 << self.0"),
                                 (CODE, "limit.min(base * (900", "(base * (900"), (CODE, "6.min(self.0 + 1)", "20.min(self.0 + 1)")]),
    ("предел только по байтам", [(CODE, LIMIT, "while bytes > BYTES {")]),
    ("начатое не считают по числу", [(CODE, COUNT, "self.items.len() + 1")]),
    ("начатое не считают по байтам", [(CODE, "        self.bytes += size;\n        // «Перегрузка»", "        // «Перегрузка»"),
                                     (CODE, "self.bytes -= self.started.take().unwrap_or(0);", "self.started.take();")]),
    ("решённую высоту не вытесняют первой", [(CODE, "        spare.sort_unstable();\n", "        spare.sort_unstable_by_key(|spare| spare.1);\n")]),
    ("сверх предела ставят", [(CODE, "            let Some((_, at, size)) = spare.next() else {\n                return false;",
                                    "            let Some((_, at, size)) = spare.next() else {\n                break;")]),
    ("«перегрузка» идёт последней", [(CODE, "if let Some(notice) = self.notice.take() {", "if self.items.is_empty()\n            && let Some(notice) = self.notice.take()\n        {")]),
    ("номера сверяют в порядке завершения", [(CODE, ".check(joiner.order(), number", ".check(self.numbers.0.last().map_or(1, |known| known.0 + 1), number")]),
    ("порядок начал берут по числу начатых", [(FORMAT, "self.order = message.order;", "self.order = self.begun.max(message.order);")]),
    ("ответ другого вопроса", [(FORMAT, "Self::AskHead(_) => &[73],", "Self::AskHead(_) => &[71],")]),
    ("ответа у вопроса нет", [(FORMAT, "            Self::AskPart(_) => &[93],\n", "            Self::AskPart(_) => &[],\n")]),
    ("номера не сверяют", [(CODE, "if !(is_above && is_below) {", "if !(is_above || is_below || at == 0) {")]),
    ("соседей незаконченного забывают", [(CODE, "after.is_none_or(|after| is_open(before, *order) || is_open(*order, *after))",
                                                "after.is_none_or(|after| is_open(before, *order) && is_open(*order, *after))")]),
    ("подходит любой ответ", [(CODE, "(is_notice || question.answers.contains(&code))", "(is_notice || code > 0)")]),
    ("вопрос снимают и без места в очереди", [(CODE, "        if is_put {\n            if let Some(at) = question {",
        "        if let (false, Some(at)) = (is_put, question) {\n            questions.remove(at);\n        }\n"
        "        if is_put {\n            if let Some(at) = question {")]),
    ("вопрос не снимают", [(CODE, "                questions.remove(at);\n", "                let _ = at;\n")]),
    ("вопросы помнят без предела", [(CODE, "if questions.len() == QUESTIONS {", "if questions.len() == usize::MAX {")]),
    ("на неверный ответ посылают отказ", [(CODE, "if message.method().answers().contains(&method.code()) {", "if method.code() > 0 {")]),
    ("сеть конверта не сверяют", [(CODE, "if envelope.chain_id != self.chain_id {", "if envelope.chain_id.as_str() == \"\" {")]),
    ("в приёме доли нет", [(CODE, "            .receive_turn\n            .next(|class|", "            .receive_turn\n            .first(|class|"),
                          (CODE, "impl Turn {\n", "impl Turn {\n    fn first(&self, is_ready: impl Fn(Class) -> bool) -> Option<Class> {\n        CLASSES.into_iter().find(|class| is_ready(*class))\n    }\n")]),
    ("на ответ К4 без места «перегрузки» нет", [(CODE, "(false, K4 | K5, Some(question))", "(false, K5, Some(question))")]),
    ("неизвестную эпоху считают нарушением", [(CODE, "Verdict::Good | Verdict::UnknownEpoch => return Ok(()),\n            Verdict::NotPermitted =>",
                                                     "Verdict::Good => return Ok(()),\n            Verdict::NotPermitted | Verdict::UnknownEpoch =>")]),
    ("причины отказа перепутаны", [(CODE, "Verdict::NotPermitted => Rejection::Permission,\n            Verdict::OtherNetwork => Rejection::Form,",
                                          "Verdict::NotPermitted => Rejection::Form,\n            Verdict::OtherNetwork => Rejection::Permission,")]),
]


def start(copy, target):
    """Своя группа процессов: по сроку останавливают и тесты, а не только Cargo."""
    command = ["cargo", "test", "-p", "net", "-p", "format", "--no-fail-fast", "--locked", "--lib", "--target-dir", str(target),
               "--", "exchange::", "order_of_its_first_piece", "every_answer_fits"]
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
    return sorted(re.findall(r"^test [\w:]*::(\w+) \.\.\. FAILED", text, re.M))


folders = queue.SimpleQueue()
for number in range(4):
    folders.put(WORK / str(number))


def run(case):
    folder = folders.get()
    try:
        return check(folder, *case)
    finally:
        folders.put(folder)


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
