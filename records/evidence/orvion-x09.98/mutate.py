"""Намеренные ошибки опроса источников и ряда назад: каждую должен поймать хотя бы один тест `peers` или `node`.

Запуск: python3 records/evidence/orvion-x09.98/mutate.py <пустая папка для копий>
Код 0 — без ошибки тесты прошли, а с каждой ошибкой хотя бы один тест отказал.
Не прерывать: тесты процессов кончаются сами. Они соединяют процессы только через 127.0.0.1: records/reports/2027-01-02-orvion-x09.98.md#security.
Файлы crates/net не меняют.
"""
import concurrent.futures, os, pathlib, queue, re, shutil, signal, subprocess, sys, threading

ROOT = pathlib.Path(__file__).resolve().parents[3]
WORK = pathlib.Path(sys.argv[1]).resolve()
# `machine::tests` открывает узел с ключом, поэтому он отдельно.
LOGIC = ["-p", "peers", "--lib", "--", "--skip", "machine::tests"]
OPENING = ["-p", "peers", "--lib", "machine::tests"]
PROCESSES = ["-p", "peers", "--test", "three", "sources::"]
NODE = ["-p", "node", "--lib"]


def sources(name, old, new):
    return (name, LOGIC, [("crates/peers/src/answers/sources.rs", old, new)])


def answers(name, old, new):
    return (name, LOGIC, [("crates/peers/src/answers.rs", old, new)])


def machine(name, old, new, tests=PROCESSES):
    return (name, tests, [("crates/peers/src/machine.rs", old, new)])


BUGS = [
    # Порядок и сроки опроса.
    sources("третьего источника не ждут", "if round.step != Step::Bodies && !is_over {", "if round.step != Step::Bodies && !is_over && round.waits.len() + round.left.len() > 1 {"),
    sources("срок шага не кончается", "            || now.count.saturating_sub(round.since) >= REPLY;", "            || now.count.is_zero();"),
    sources("о точках других не спрашивают", "let missing = round.poll.missing().into_iter();", "let missing = round.poll.missing().into_iter().take(0);"),
    sources("о стоящей сети не спрашивают", "Judgement::Lack(Lack::Stale) if !is_halt_asked => return Ok(true),", "Judgement::Lack(Lack::Stale) if false => return Ok(true),"),
    sources("время не перепроверяют", "self.clock.is_due(now) && self.sources.round", "false && self.sources.round"),
    sources("неудачный опрос повторяют без паузы", "            self.sources.again = self.now.count + pause;", "            let _ = pause;"),
    sources("неудачный опрос не повторяют", "            self.sources.again = self.now.count + pause;", "            self.sources.again = Duration::MAX;\n            let _ = pause;"),
    sources("о неудаче говорят каждый раз", "            self.sources.told = why;", "            let _ = why;"),
    sources("без времени точку ищут", "(!is_checking || self.clock.time(now).is_none())", "!is_checking"),
    sources("своей точки хватает, а опрос идёт дальше", "if let Basis::Enough { .. } = self.trust().basis(self.clock.time(now)) {", "if let Basis::Enough { age: u64::MAX } = self.trust().basis(self.clock.time(now)) {"),
    # Ответ источника.
    sources("неверный ответ источника прощают", 'Err(why) => self.violated(peer, &format!("ответ источника неверен, {why:?}"))?,', 'Err(why) => self.told.push(format!("ответ источника неверен, {why:?}")),'),
    sources("источник — пир для узла", "        self.open.remove(&peer).is_some()", "        self.open.remove(&peer);\n        false"),
    # Точки.
    sources("чужую точку хранят", "checked.filter(|_| wanted.contains(&id))", "checked.filter(|_| !wanted.is_empty())"),
    sources("одну точку просят у одного", "            hunt.left.pop_front()\n", "            std::mem::take(&mut hunt.left).pop_front()\n"),
    sources("молчащего пира ждут всегда", "is_open(&peer) && self.now.count.saturating_sub(since) < REPLY", "is_open(&peer) && since <= self.now.count"),
    sources("поздняя точка годится", "hunt.asked.is_some_and(|(_, own, _)| own == mark)", "hunt.asked.is_some_and(|(..)| mark > 0)"),
    sources("байты genesis просят", ".filter(|number| *number > 0 && ", ".filter(|number| "),
    sources("спор источников узел не останавливает", "                self.event(Event::SourcesDisagree)?;\n", ""),
    # Ряд назад.
    sources("ряд назад не ведут", "        self.walk_back()\n    }", "        Ok(())\n    }"),
    sources("расхождение ряда узел не замечает", "            Linked::Stopped => self.diverged()?,", "            Linked::Stopped => {}"),
    sources("круг ряда не повторяют", "|| is_again.is_some_and(|again| self.now.count >= again)", "|| is_again.is_some_and(|_| false)"),
    sources("новый номер ищут у тех же", "if at != number || is_again", "if at == 0 || is_again"),
    sources("новый пир ждёт конца паузы", "            hunt.left.append(&mut self.sources.back_new);\n", ""),
    sources("пиров спрашивают раньше источников", "self.open.keys().chain(&self.peers)", "self.peers.iter().chain(self.open.keys())"),
    sources("о непроверенной связи молчат", '                .push("связь со своей историей не проверена".into());', '                .push(String::new());'),
    sources("семнадцатая сверка завершает процесс", "            Accepted::Not(NotAccepted::TooMany) => self.fail(", '            Accepted::Not(NotAccepted::TooMany) if true => panic!("слишком много"),\n            Accepted::Not(NotAccepted::TooMany) => self.fail('),
    sources("чужой номер точки отдают как свой", "own.filter(|own| own.known().number == asked.number.get())", "own.filter(|own| own.known().number >= asked.number.get())"),
    sources("звено берут и без пиров", "bytes.filter(|_| self.link_wanted() == Some(number))", "bytes.filter(|_| self.trust().wanted() == Some(number))"),
    sources("новый круг забывает запрос в пути", "hunt.asked.filter(|_| at == number)", "hunt.asked.filter(|_| at == 0)"),
    sources("опрос забывает запрос ряда", "back.asked.take_if(|_| *at == number)", "back.asked.take_if(|_| *at == 0)"),
    sources("спрошенного спрашивают ещё раз", "            hunt.left.retain(|left| *left != peer);\n", ""),
    # Сон и остановка.
    answers("сон сеансов источников не закрывает", "        if !is_awake(self.now, now) {\n            self.close_sources();\n        }\n", ""),
    answers("ответ после сна читают раньше", "        if !is_awake(self.now, now) {\n            self.tick(now)?;\n        }\n", ""),
    answers("остановленный узел держит источники", "        if self.phase() == Phase::Stopped {\n            self.close_sources();\n        }\n", ""),
    answers("источником отвечает сам узел", "Method::AskSource(_) => self.reply(peer, number, Ok(Method::Overload(Nothing {})))?,", "Method::AskSource(_) => {}"),
    # Сеансы.
    machine("о сеансе источника узел узнаёт как о пире", "                Some(who) => self.core.source_opened(peer, who)?,", "                Some(_) => self.core.opened(peer)?,"),
    machine("список источников не сверяют", "        check_sources(&sources)?;\n", ""),
    machine("пустое имя оператора не замечают", "name.is_empty() || name.trim() != name", "name.trim() != name", OPENING),
    machine("пробел в имени оператора не замечают", "name.is_empty() || name.trim() != name", "name.is_empty()", OPENING),
    machine("повтор ключа ответов не замечают", "if count(|one| &one.source.key).len() < sources.len()\n        || count", "if count", OPENING),
    machine("повтор ключа сеанса не замечают", "\n        || count(|one| &one.session).len() < sources.len()", "", OPENING),
    machine("источников без предела", "if sources.len() > SOURCES {", "if false {", OPENING),
    machine("мест источников не держат", "address.source.is_some() || matches!(address.dial, Dial::Busy(_))", "matches!(address.dial, Dial::Busy(_))", OPENING),
    # Журнал основания.
    ("отказ сверки теряет журнал", NODE, [("crates/node/src/trust.rs", "            return Ok((self, Accepted::Not(NotAccepted::TooMany)));", '            return Err(Error::Refused("сверок много"));')]),
]


def start(copy, target, temporary, tests):
    """Своя группа процессов: по сроку останавливают и тесты, а не только Cargo.

    Тесты процессов не убивают: сроки у них свои, а убитый тест не удалил бы каталоги (условия 8 и 10).
    """
    command = ["cargo", "test", "--locked", "--target-dir", str(target), *tests]
    process = subprocess.Popen(command, cwd=copy, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True, start_new_session=True, env=os.environ | {"TMPDIR": str(temporary)})
    try:
        return process.communicate(timeout=None if tests == PROCESSES else 600)[0]
    except subprocess.TimeoutExpired:
        os.killpg(process.pid, signal.SIGKILL)
        process.communicate()
        return None


def check(folder, name, tests, edits):
    copy = folder / "copy"
    shutil.rmtree(copy, ignore_errors=True)
    copy.mkdir(parents=True)
    # Каталоги убитого по сроку теста удаляет следующий случай или конец прогона.
    temporary = folder / "tmp"
    shutil.rmtree(temporary, ignore_errors=True)
    temporary.mkdir()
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
    text = start(copy, folder / "target", temporary, tests)
    if text is None:
        return None
    # Тест процессов печатает и вывод своих процессов, поэтому таких строк бывает больше одной.
    if "\nrunning " not in text:
        # Правка не собралась: тесты её не ловили, значит она не поймана.
        print(f"НЕ СОБРАЛОСЬ: {name}\n{text[-1500:]}", flush=True)
        return []
    return sorted(re.findall(r"^test (?:[\w:]*::)?(\w+) \.\.\. FAILED", text, re.M))


folders = queue.SimpleQueue()
for number in range(4):
    folders.put(WORK / str(number))


# Ключи узлов во всех копиях одни, поэтому тесты с ключом узла идут по одному (условие 8).
one = threading.Lock()


def run(case):
    folder = folders.get()
    try:
        if case[1] not in (PROCESSES, OPENING):
            return check(folder, *case)
        with one:
            return check(folder, *case)
    finally:
        folders.put(folder)


for name, _, edits in BUGS:
    for file, old, _ in edits:
        found = (ROOT / file).read_text(encoding="utf-8").count(old)
        assert found == 1, f"{name}: правка нашла {found} мест: {old}"
wrong = False
for tests in (LOGIC, OPENING, PROCESSES, NODE):
    clean = run(("без ошибки", tests, []))
    wrong |= clean != []
    print(f"{'совпало' if clean == [] else 'РАСХОЖДЕНИЕ'}: без ошибки, {' '.join(tests)}: {clean}", flush=True)
with concurrent.futures.ThreadPoolExecutor(4) as pool:
    for (name, *_), failed in zip(BUGS, pool.map(run, BUGS)):
        wrong |= not failed
        verdict = "ЗАВИСЛА" if failed is None else "поймана" if failed else "НЕ ПОЙМАНА"
        print(f"{verdict}: {name}: {', '.join(failed or [])}", flush=True)
for number in range(4):
    shutil.rmtree(WORK / str(number) / "tmp", ignore_errors=True)
print(f"ошибок {len(BUGS)}. " + ("ЕСТЬ РАСХОЖДЕНИЯ" if wrong else "ВСЁ СОВПАЛО"))
sys.exit(wrong)
