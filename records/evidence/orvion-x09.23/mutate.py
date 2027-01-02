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
    ("подпись раньше очереди", [(CODE, "        let method = message.method();\n        let code",
        "        if matches!(message.method(), Method::Submit(_)) {\n"
        "            let received = Received { message, mark: None };\n"
        "            return self.judge(&received, Verdict::NotPermitted, Instant::now()).map(|_| ());\n        }\n"
        "        let method = message.method();\n        let code")]),
    ("«перегрузка» в общей очереди приёма", [(CODE, "let is_put = if is_notice {", "let is_put = if false {")]),
    ("«перегрузка» в общей очереди отправки", [(CODE, "\n        if is_notice {", "\n        if false {")]),
    ("ответ на «перегрузку»", [(CODE, "} else if is_question && matches!", "} else if (is_question || is_notice) && matches!")]),
    ("вытесняют собственный голос", [(CODE, "class == K1 && !old.is_own_vote && (", "class == K1 && (")]),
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
        (CODE, "            self.sent += 1;\n            let number = Num::new(self.sent)?;\n            let message = Message::read(class, &waiting.bytes)?.numbered(number);\n",
               "            let message = Message::read(class, &waiting.bytes)?;\n            let number = message.envelope().number;\n")]),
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
    ("на неверный ответ посылают отказ", [(CODE, "if !message.method().answers().contains(&method.code()) {", "if method.code() == 0 {")]),
    ("сеть конверта не сверяют", [(CODE, "if envelope.chain_id != self.chain_id {", "if envelope.chain_id.as_str() == \"\" {")]),
    ("в приёме доли нет", [(CODE, "            .receive_turn\n            .next(|class|", "            .receive_turn\n            .first(|class|"),
                          (CODE, "impl Turn {\n", "impl Turn {\n    fn first(&self, is_ready: impl Fn(Class) -> bool) -> Option<Class> {\n        CLASSES.into_iter().find(|class| is_ready(*class))\n    }\n")]),
    ("на ответ К4 без места «перегрузки» нет", [(CODE, "(false, K4 | K5, Some(question))", "(false, K5, Some(question))")]),
    ("неизвестную эпоху считают нарушением", [(CODE, "Verdict::Good | Verdict::UnknownEpoch => return Ok(true),\n            Verdict::NotPermitted =>",
                                                     "Verdict::Good => return Ok(true),\n            Verdict::NotPermitted | Verdict::UnknownEpoch =>")]),
    ("причины отказа перепутаны", [(CODE, "Verdict::NotPermitted => Rejection::Permission,\n            Verdict::OtherNetwork => Rejection::Form,",
                                          "Verdict::NotPermitted => Rejection::Form,\n            Verdict::OtherNetwork => Rejection::Permission,")]),
    # Дальше — ошибки независимой проверки: первую редакцию тестов часть из них прошла.
    ("своя высота ещё не решена", [(CODE, "height <= last", "height < last")]),
    ("финализация не обновляет высоту", [(CODE, "        *last = height.max(*last);\n", "        let _ = last;\n")]),
    ("финализация берёт и меньшую высоту", [(CODE, "*last = height.max(*last);", "*last = height;")]),
    ("решённое вытесняет нужное", [(CODE, "(is_needed || !is_old_needed)", "(is_needed || is_old_needed || !is_old_needed)")]),
    ("новая «перегрузка» заменяет старую в отправке", [(CODE, "line.notice.get_or_insert(waiting);\n            return", "line.notice = Some(waiting);\n            return")]),
    ("новая «перегрузка» заменяет старую в приёме", [(CODE, "line.notice.get_or_insert(waiting);\n            is_free", "line.notice = Some(waiting);\n            is_free")]),
    ("«перегрузка» входит в число 64", [(CODE, COUNT, "self.items.len() + usize::from(self.started.is_some()) + usize::from(self.notice.is_some()) + 1")]),
    ("«перегрузка» и не на вопрос", [(CODE, "} else if is_question && matches!", "} else if !is_notice && matches!")]),
    ("на К2 «перегрузки» нет", [(CODE, "K2 | K3 | K4 | K5)", "K3 | K4 | K5)")]),
    ("на К5 «перегрузки» нет", [(CODE, "K2 | K3 | K4 | K5)", "K2 | K3 | K4)")]),
    ("на ответ К5 без места «перегрузки» нет", [(CODE, "(false, K4 | K5, Some(question))", "(false, K4, Some(question))")]),
    ("отброшенная «перегрузка» снимает вопрос", [(CODE, "        if is_put {\n            if let Some(at) = question", "        if is_put || is_notice {\n            if let Some(at) = question")]),
    ("«перегрузка» без метки", [(CODE, "mark: question.and_then(", "mark: question.filter(|_| !is_notice).and_then(")]),
    ("отказы К3 входят в счёт нарушений", [(CODE, "            K3 => {\n", "            K3 => {\n                self.wrong.push_back(now);\n")]),
    ("нарушения К1 и К2 считают врозь", [(CODE, "                self.wrong.push_back(now);\n",
        "                if message.class() == K1 && self.wrong.len() == 1 {\n                    self.wrong.clear();\n                }\n                self.wrong.push_back(now);\n")]),
    ("действие чужой сети прощают", [(CODE, "        let message = &received.message;\n        match",
        "        let message = &received.message;\n        if verdict == Verdict::OtherNetwork && message.class() != K3 {\n            return Ok(true);\n        }\n        match")]),
    ("о потере отказа К3 молчат", [(CODE, "                    is_own_vote: false,\n                })\n                .map_err(Closed::Form)\n",
                                          "                    is_own_vote: false,\n                })\n                .map(|_| true)\n                .map_err(Closed::Form)\n")]),
    ("незаконченные не переданы в сверку", [(CODE, "joiner.unfinished().collect();", "joiner.unfinished().take(0).collect();")]),
    ("сеть сверяют раньше номера", [(CODE, "        let unfinished: Vec<u64> =",
        "        if envelope.chain_id != self.chain_id {\n            return Err(Closed::OtherNetwork);\n        }\n        let unfinished: Vec<u64> =")]),
    ("помнят 63 вопроса", [(CODE, "if questions.len() == QUESTIONS {", "if questions.len() == QUESTIONS - 1 {")]),
    ("забывают новейший вопрос", [(CODE, "questions.pop_front();", "questions.pop_back();")]),
    ("размер в приёме меньше настоящего", [(CODE, "line.put(waiting, bytes.len(),", "line.put(waiting, bytes.len() - bytes.len().min(1024),")]),
    ("размер в отправке меньше настоящего", [(CODE, "line.put(waiting, size,", "line.put(waiting, size.saturating_sub(1024),")]),
    ("взятое не вычитают", [(CODE, "        self.bytes -= size;\n        Some((item, size))", "        Some((item, size))")]),
    ("места К2–К6 стоят подряд", [(CODE, "K1, K1, K1, K2, K1, K1, K1, K3, K1, K1, K1, K4, K1, K1, K1, K5, K1, K1, K1, K6",
                                       "K1, K1, K1, K1, K1, K1, K1, K1, K1, K1, K1, K1, K1, K1, K1, K2, K3, K4, K5, K6")]),
    ("место сдвигают только его классу", [(CODE, "self.0 = (self.0 + 1) % TURNS.len();", "if TURNS[self.0] == class {\n            self.0 = (self.0 + 1) % TURNS.len();\n        }")]),
    ("пауза меняется только вниз", [(CODE, "900 + chance % 201", "900 + chance % 101")]),
    ("к подготовке не подходит 31", [(FORMAT, "Self::Prepare(_) => &[31, 34, 36]", "Self::Prepare(_) => &[34, 36]")]),
    ("к подготовке подходит 35", [(FORMAT, "Self::Prepare(_) => &[31, 34, 36]", "Self::Prepare(_) => &[31, 34, 35, 36]")]),
    ("приём берёт место из круга отправки", [(CODE, "            .receive_turn\n", "            .send_turn\n")]),
    ("истёкшее нарушение сбрасывает весь счёт", [(CODE, "self.wrong.pop_front();", "self.wrong.clear();")]),
    ("три нарушения в один миг прощают", [(CODE, "if self.wrong.len() < WRONG {", "if self.wrong.len() < WRONG || self.wrong.iter().all(|at| *at == now) {")]),
    ("«перегрузка» называет чужой номер", [(CODE, "self.overload(class, number).map_err", "let number = envelope.reply_to.unwrap_or(number);\n            self.overload(class, number).map_err")]),
    ("вопрос снимает и свидетельство без места", [(CODE, "        } else if is_question && matches!",
        "        } else if let (true, Some(at)) = (is_question, question) {\n            questions.remove(at);\n            self.overload(class, number).map_err(Closed::Form)?;\n        } else if is_question && matches!")]),
    ("вопрос, посланный ответом, не помнят", [(CODE, "            if !answers.is_empty() {\n", "            if !answers.is_empty() && message.envelope().reply_to.is_none() {\n")]),
    ("64 вопроса на все классы", [(CODE, "                let questions = &mut self.questions[at];\n                if questions.len() == QUESTIONS {",
        "                let all: usize = self.questions.iter().map(VecDeque::len).sum();\n                let questions = &mut self.questions[at];\n                if all >= QUESTIONS {")]),
    ("метка 0 теряется", [(CODE, "mark: question.and_then(|at| questions[at].mark)", "mark: question.and_then(|at| questions[at].mark).filter(|mark| *mark > 0)")]),
    ("решённое не вытесняет решённое в отправке", [(CODE, "(is_needed || !is_old_needed)", "is_needed")]),
    ("решённое не вытесняет решённое в приёме", [(CODE, "                is_over(finalized, old).then_some(0)\n", "                (is_over(finalized, old) && !is_stale).then_some(0)\n"),
        (CODE, "            let finalized = &self.finalized;\n            line.put(waiting, bytes.len()", "            let finalized = &self.finalized;\n            let is_stale = is_over(finalized, &waiting);\n            line.put(waiting, bytes.len()")]),
    ("«перегрузка» на ответ К2 без места", [(CODE, "(false, K4 | K5, Some(question))", "(false, K2 | K4 | K5, Some(question))")]),
    ("«перегрузка» на ответ К3 без места", [(CODE, "(false, K4 | K5, Some(question))", "(false, K3 | K4 | K5, Some(question))")]),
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
