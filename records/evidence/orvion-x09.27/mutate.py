"""Намеренные ошибки состояний узла, опроса и запроса частей: каждую должен поймать хотя бы один тест `states`.

Запуск: python3 records/evidence/orvion-x09.27/mutate.py <пустая папка для копий>
Код 0 — без ошибки тесты прошли, а с каждой ошибкой хотя бы один тест отказал.
"""
import concurrent.futures, os, pathlib, queue, re, shutil, signal, subprocess, sys

ROOT = pathlib.Path(__file__).resolve().parents[3]
WORK = pathlib.Path(sys.argv[1]).resolve()
HEADS, STATES = "crates/node/src/heads.rs", "crates/node/src/states.rs"


def heads(name, old, new):
    return (name, [(HEADS, old, new)])


def states(name, old, new):
    return (name, [(STATES, old, new)])


BUGS = [
    # Таблица.
    states("«Невозможно» — то же", "const NO: Cell = None;", "const NO: Cell = SAME;"),
    states("отставший реестр не меняет «Готов»", "go(CatchingUp, &[StartPoll, AskParts]), NO]", "PARTS, NO]"),
    states("«Готов» без давности", "same(&[Tell(O::ShowAge), Tell(O::SeekPeers)])", "SEEK"),
    states("устаревшая точка оставляет «Готов»", "C::Stale => [NO, SAME, SAME, go(Checking, &[]), go(Checking, &[]), SAME]", "C::Stale => [NO, SAME, SAME, go(Checking, &[]), SAME, SAME]"),
    states("остановленный узел начинает сам", "C::Restarted => [SAME, SAME, go(Seeking, &[]), go(Seeking, &[]), go(Seeking, &[]), SAME]", "C::Restarted => [SAME, SAME, go(Seeking, &[]), go(Seeking, &[]), go(Seeking, &[]), go(Seeking, &[])]"),
    states("из «Готов» опрос ждёт периода", "&[StartPoll, AskParts]", "&[AskParts]"),
    # Числа N1.
    heads("период опроса 11 с", "Duration = Duration::from_secs(10)", "Duration = Duration::from_secs(11)"),
    heads("четыре пропуска", "const MISSES: u8 = 3;", "const MISSES: u8 = 4;"),
    heads("два пропуска", "const MISSES: u8 = 3;", "const MISSES: u8 = 2;"),
    # Отметка «догнан».
    heads("последний опрос не нужен", "match self.last? {", "match self.last.unwrap_or(Proof::Head) {"),
    heads("порог готовности не включён", "proven <= head.own.saturating_add(NEAR)", "proven < head.own.saturating_add(NEAR)"),
    heads("порог готовности больше", "proven <= head.own.saturating_add(NEAR)", "proven <= head.own.saturating_add(NEAR + 1)"),
    heads("порог отставания не включён", "height - head.own <= FAR", "height - head.own < FAR"),
    heads("порог отставания больше", "height - head.own <= FAR", "height - head.own <= FAR + 1"),
    heads("отставший остаётся догнанным", "            head.caught_up = false;\n            match committee", "            match committee"),
    heads("работать можно и не в «Готов»", "self.state == State::Ready && self.heads", "self.heads"),
    heads("работать можно в недогнанном", ".is_some_and(|head| head.caught_up)", ".is_some()"),
    heads("голос без истории голосов", "            && voter.history\n", ""),
    heads("голос без назначения", "            && voter.assigned\n", ""),
    heads("голос без снимка", "            && voter.snapshot\n", ""),
    heads("голос без допуска", "            && voter.admitted", ""),
    heads("голова убывает", "if height > self.own {", "if height != self.own {"),
    heads("доказанную голову не забывают", "        self.best = None;\n        self.last = None;", "        self.last = None;"),
    heads("отметку не снимают", "        self.last = None;\n        self.caught_up = false;", "        self.last = None;"),
    heads("рост без части не проверяют", "            head.grow(height, self.now);\n        }\n        self.check(committee)", "            head.grow(height, self.now);\n        }\n        let _ = committee;\n        Ok(())"),
    heads("доказанная голова уменьшается", "head.best.is_none_or(|best| height > best)", "true"),
    # Опрос.
    heads("периода опроса нет", "self.due = Some(self.now + PERIOD);", "self.due = Some(self.now);"),
    heads("отдельный опрос двигает общий", "            if poll.common {\n                self.due", "            if true {\n                self.due"),
    heads("опросов два сразу", "None if self.polls.iter().any(|poll| poll.common) => return,", ""),
    heads("вопрос задают дважды", "        if let Some(question) = pair.question {\n            return question.number;\n        }\n", ""),
    heads("нового пира опрос ждёт", "        self.questions += 1;\n        pair.question = Some(", "        self.questions += 1;\n        for poll in &mut self.polls {\n            poll.open.insert(self.questions);\n        }\n        pair.question = Some("),
    heads("ответ не обнуляет пропуски", "        *pair = Pair::default();\n", "        pair.question = None;\n"),
    heads("пропуски не считают", "pair.missed += 1;", "pair.missed += 0;"),
    heads("переход продлевает всех", "                    if question.waits {\n                        question.until = until;\n                    }", "                    question.until = until;"),
    heads("переход не продлевает", "                    if question.waits {\n", "                    if false {\n"),
    heads("слово «начало» затирает подтверждение", "*best = proof.max(*best);", "*best = proof;"),
    heads("подтверждение не сильнее «начала»", "*best = proof.max(*best);", "let _ = best;"),
    heads("«не слежу» доказывает начало", "HeadReply::NotFollowed => None,", "HeadReply::NotFollowed => Some(Proof::Start),"),
    heads("недоказанную голову не замечают", "if !is_proven {", "if false {"),
    heads("ответ другого сеанса берут", "            .get_mut(&peer)\n            .and_then(|pairs| pairs.iter_mut().find(|(_, pair)| asked(pair)))", "            .values_mut()\n            .find_map(|pairs| pairs.iter_mut().find(|(_, pair)| asked(pair)))"),
    heads("ушедшего ждут", "        for question in pairs.values().filter_map(|pair| pair.question) {\n            close_question(&mut self.polls, question.number);\n        }\n", "        let _ = pairs;\n"),
    heads("последнего пира не замечают", "if self.peers.is_empty() {", "if false {"),
    heads("отпущенный комитет держит опрос", "                        close_question(&mut self.polls, question.number);\n                    }\n                }\n                return Ok(());", "                        let _ = question;\n                    }\n                }\n                return Ok(());"),
    # Части.
    heads("просят только при отставании на две", "best <= head.own)", "best <= head.own + 1)"),
    heads("просят не с той высоты", "                from: head.own + 1,\n                until", "                from: head.own + 2,\n                until"),
    heads("два запроса сразу", "if head.part.is_some() || head.best", "if head.best"),
    heads("паузы нет", "self.now + head.pause", "self.now"),
    heads("пауза не растёт", "(head.pause * 2).min(PAUSE[1])", "head.pause"),
    heads("пауза без предела", "(head.pause * 2).min(PAUSE[1])", "head.pause * 2"),
    heads("круг не начинают заново", "                head.again = None;\n                head.tried.clear();", "                head.again = None;"),
    heads("спрошенного просят снова", "            head.tried.insert(part.peer);", "            let _ = part.peer;"),
    heads("сначала просят не доказавшего", "let peer = head.giver.filter(is_new);", "let peer = head.giver.filter(|_| false);"),
    heads("часть ушедшего ждут", "            head.part = head.part.filter(|part| part.peer != peer);\n", ""),
    heads("часть чужого сеанса берут", "part.peer == peer && part.question == number", "part.question == number"),
    heads("часть по чужому номеру берут", "part.peer == peer && part.question == number", "part.peer == peer"),
    heads("молчание о части не замечают", "                .is_some_and(|part| part.until <= now)\n", "                .is_some_and(|_| false)\n"),
    # Находки проверяющего.
    heads("«начало» годится и при своей голове", "(self.own == 0 && !self.started)", "(!self.started)"),
    heads("«начало» годится и названному комитету", "(self.own == 0 && !self.started)", "(self.own == 0)"),
    heads("показанное подтверждение забывают", "        head.started = true;\n        // Основания", "        // Основания"),
    heads("слово реестра о высоте забывают", "            last: None,\n            started,", "            last: None,\n            started: started && own > 0,"),
    heads("прежний опрос годится снова", "                    head.last = None;\n", ""),
    heads("выход из «Готов» забывает догнанных", "                    head.last = None;\n", "                    head.forget();\n"),
    heads("срок роста не начат с точки", "                        head.grown = self.now;\n", ""),
    heads("вопрос забывают без основания", "                self.heads.values_mut().for_each(Head::forget);\n", "                self.heads.values_mut().for_each(Head::forget);\n                self.peers.values_mut().for_each(BTreeMap::clear);\n"),
    heads("голову берут без основания", "        if !is_working {\n            return Ok(());\n        }\n        if head.best", "        if head.best"),
    heads("показанное до точки забывают", "        head.started = true;\n        // Основания ещё нет: голову не учитывают.\n        if !is_working {\n            return Ok(());\n        }\n", "        if !is_working {\n            return Ok(());\n        }\n        head.started = true;\n"),
    heads("рост головы сбрасывает паузу", "            self.tried.clear();\n", "            self.tried.clear();\n            self.pause = PAUSE[0];\n"),
    heads("часть без основания принимают", "                if !self.is_working() {\n                    return Ok(());\n                }\n", ""),
    heads("старую часть сохраняют", "PartReply::Valid(height) if height > head.own => {", "PartReply::Valid(height) if head.part.is_none() || height > 0 => {"),
    heads("верная часть паузу не сбрасывает", "                    head.pause = PAUSE[0];\n", ""),
    heads("отказ о старой части засчитан новой", "            && part.from == head.own + 1\n", ""),
    heads("прежняя пауза не снята", "            head.again = None;\n            head.part = Some(", "            head.part = Some("),
    heads("часть в пути пережила сеансы", "                        head.part = None;\n                        head.giver", "                        head.giver"),
    heads("ушедших помнят", "            head.tried.remove(&peer);\n", ""),
    heads("отпущенный комитет остался в опросе", "                    poll.committees.remove(&committee);\n", ""),
    heads("отказ отменяет и время", "        self.now = now.count;\n        let passed = self.pass(now);\n        let mut next = self.clone();\n        let result = passed\n            .and_then(|()| next.take(event))", "        let mut next = self.clone();\n        next.now = now.count;\n        let passed = next.pass(now);\n        let result = passed\n            .and_then(|()| next.take(event))"),
    heads("отказ оставляет след", "        if result.is_ok() {\n            *self = next;\n        }", "        *self = next;"),
    heads("время проходит после события", "        let passed = self.pass(now);\n        let mut next = self.clone();\n        let result = passed\n            .and_then(|()| next.take(event))", "        let mut next = self.clone();\n        let passed = next.take(event);\n        let result = passed\n            .and_then(|()| next.pass(now))"),
    # Давность, сон, отказ.
    heads("напоминают каждый раз", "                    head.grown = now;\n                    stalled = true;", "                    stalled = true;"),
    heads("порог роста не строгий", "now.saturating_sub(head.grown) > STALL", "now.saturating_sub(head.grown) >= STALL"),
    heads("рост срока не начинает", "            self.grown = now;\n", ""),
    heads("сон не замечают", "if !is_awake(self.awake, now) {", "if false {"),
    heads("сон замечают всегда", "            self.awake = now;\n", ""),
    heads("сеансы после сна открыты", "                        self.actions.push(Action::Close { peer });\n                    }\n                    for head", "                        let _ = peer;\n                    }\n                    for head"),
    heads("причину остановки забывают", "Some(_) if stopped => State::Stopped,", "Some(_) if stopped => State::Seeking,"),
    heads("другую сеть принимают", "                    Change::OtherNetwork\n", "                    Change::SameNetwork\n"),
]


def start(copy, target):
    """Своя группа процессов: по сроку останавливают и тесты, а не только Cargo."""
    command = ["cargo", "test", "-p", "node", "--locked", "--lib", "--target-dir", str(target), "states"]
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
    if text.count("\nrunning ") != 1:
        # Правка не собралась: тесты её не ловили, значит она не поймана.
        print(f"НЕ СОБРАЛОСЬ: {name}\n{text[-1500:]}", flush=True)
        return []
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
