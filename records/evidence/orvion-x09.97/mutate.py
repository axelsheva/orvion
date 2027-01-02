"""Намеренные ошибки цикла узла: каждую должен поймать хотя бы один тест `peers`, `store` или `chain`.

Запуск: python3 records/evidence/orvion-x09.97/mutate.py <пустая папка для копий>
Код 0 — без ошибки тесты прошли, а с каждой ошибкой хотя бы один тест отказал.
Не прерывать: тесты процессов кончаются сами. Они соединяют узлы только через 127.0.0.1: records/reports/2027-01-02-orvion-x09.97.md#security.
Файлы crates/net не меняют.
"""
import concurrent.futures, os, pathlib, queue, re, shutil, signal, subprocess, sys, threading

ROOT = pathlib.Path(__file__).resolve().parents[3]
WORK = pathlib.Path(sys.argv[1]).resolve()
# `machine::tests` открывает узел с ключом, поэтому он отдельно.
LOGIC = ["-p", "peers", "--lib", "--", "--skip", "machine::tests"]
OPENING = ["-p", "peers", "--lib", "machine::tests"]
PROCESSES = ["-p", "peers", "--test", "three"]
STORE = ["-p", "store", "--lib", "real_files"]
CHAIN = ["-p", "chain", "--test", "story"]


def answers(name, old, new):
    return (name, LOGIC, [("crates/peers/src/answers.rs", old, new)])


def files(name, old, new):
    return (name, LOGIC, [("crates/peers/src/files.rs", old, new)])


def machine(name, old, new):
    return (name, PROCESSES, [("crates/peers/src/machine.rs", old, new)])


def store(name, old, new):
    return (name, STORE, [("crates/store/src/lib.rs", old, new)])


def chain(name, old, new):
    return (name, CHAIN, [("crates/chain/src/lib.rs", old, new)])


BUGS = [
    # Подтверждение.
    answers("ID блока в подтверждении не сверяют", "certificate.block != block_id(header) || certificate.place", "certificate.place"),
    answers("место в подтверждении не сверяют", "certificate.block != block_id(header) || certificate.place != header.place", "certificate.block != block_id(header)"),
    answers("подписи не проверяют", "Some(members) if quorum(members, certificate) => Proof::Good", "Some(_) => Proof::Good"),
    answers("чужая эпоха — ошибка", "        return Proof::Later;\n", "        return Proof::Bad;\n"),
    answers("комитет не сверяют", "if place.committee != *committee\n            || place.genesis_id", "if place.genesis_id"),
    answers("genesis не сверяют", "            || place.genesis_id != trusted.genesis_id\n", ""),
    answers("сеть не сверяют", "            || place.chain_id != trusted.chain_id\n", ""),
    answers("источник не проверяют", "            found == Proof::Good\n        };", "            true\n        };"),
    answers("чужая эпоха источника — ошибка", "answer: if is_later.get() {", "answer: if false {"),
    # Голова.
    answers("неверная голова сеанс не закрывает", 'Proof::Bad => return self.violated(peer, "неверное подтверждение головы"),', "Proof::Bad => return self.head_event(peer, question, HeadReply::Unproven),"),
    answers("голову другой эпохи считают пропуском", "return self.head_event(peer, question, HeadReply::Waits);", "return self.head_event(peer, question, HeadReply::Unproven);"),
    answers("голову со своим блоком не сверяют", "match self.compare(committee, found)? {", "match Compared::Nothing {"),
    answers("спор судят без основания", "let (true, Some(now)) = (self.is_working(), self.clock.time(self.now)) else {", "let (_, Some(now)) = (self.is_working(), self.clock.time(self.now)) else {"),
    answers("нерешённый спор — нарушение", "self.head_event(peer, question, HeadReply::Unproven)\n            }", 'self.violated(peer, "спор не решён")\n            }'),
    answers("старое подтверждение — нарушение", "        self.event(Event::OldConflict { peer })?;\n        Ok(())", "        self.violated(peer, \"старое\")"),
    answers("противоречие узел не останавливает", "        self.event(Event::Conflict)?;\n", ""),
    answers("«перегрузку» о голове не замечают", "(Asked::Head(_), _) => self.head_event(peer, mark, HeadReply::Overloaded),", "(Asked::Head(_), _) => Ok(()),"),
    # Часть.
    answers("высоту части не сверяют", "if header.place.height.get() != from {", "if false {"),
    answers("первый блок не от genesis ждут", "            if own == 0 {\n", "            if false {\n"),
    answers("второй вопрос о другой высоте", "                height: own,\n                question: part.question,", "                height: own + 1,\n                question: part.question,"),
    answers("второго вопроса нет", "        if header.parent != *state.parent() {", "        if false {"),
    answers("опоздавшую часть проверяют", "self.wanted.get(&part.committee) != Some(&part.question) || from != own + 1", "from != own + 1"),
    answers("прежнюю проверку не отменяют", "            before.store(true, Ordering::Relaxed);", "            let _ = before;"),
    answers("отмену не замечают", "if self.is_over.load(Ordering::Relaxed) {", "if false {"),
    answers("нарушение без паузы", "        self.close(peer, true);", "        self.close(peer, false);"),
    answers("о потере нарушителя узел не знает", "        self.close(peer, true);\n        self.gone(peer)", "        self.close(peer, true);\n        Ok(())"),
    answers("нехватка — ошибка пира", "return self.missing(&part, &format!(\"проверке не хватило: {lack:?}\"));", "return self.violated(part.peer, &format!(\"проверке не хватило: {lack:?}\"));"),
    answers("вход не из P1 — ошибка пира", "Answer::Invalid(Fault::Later(why)) => return self.missing(&part, why),", "Answer::Invalid(Fault::Later(why)) => return self.violated(part.peer, why),"),
    answers("основание не спрашивают", "            Admission::Yes => {}\n", "            _ if true => {}\n"),
    answers("неизвестный блок пускают", "            Admission::Yes => {}\n", "            Admission::Yes | Admission::Unknown => {}\n"),
    answers("неожиданную часть записывают", "        // Узел этой части уже не ждал.\n        self.ready = None;", "        self.save()?;"),
    answers("часть не записывают", "Action::Do(Order::SavePart) => self.save()?,", "Action::Do(Order::SavePart) => {}"),
    # Блок своей высоты.
    answers("«нет» на второй вопрос прощают", 'return self.violated(part.peer, "блока под своей частью не дал");', 'return self.missing(&part, "блока под своей частью не дал");'),
    answers("высоту второго ответа не сверяют", "if header.place.height.get() != height {", "if false {"),
    answers("тот же блок прощают", 'self.violated(part.peer, "часть не продолжает его же блок")', 'self.missing(&part, "часть не продолжает его же блок")'),
    answers("часть без основания — нарушение", "Compared::NoBasis => self.missing(part, \"основания нет\")?,", "Compared::NoBasis => return Ok(false),"),
    answers("нерешённый спор части — нарушение", 'self.missing(part, "спор не решён")', 'self.violated(part.peer, "спор не решён")'),
    answers("спора в части не ищут", "            return Ok(());\n        }\n        if header.place.height.get() != from {", "        }\n        if header.place.height.get() != from {"),
    answers("спора в блоке своей высоты не ищут", "            return Ok(());\n        }\n        if header.place.height.get() != height {", "        }\n        if header.place.height.get() != height {"),
    answers("непрочитанный для пира блок завершает узел", "Err(Error::Store(store::Error::Unread(why))) => {", "Err(Error::Store(store::Error::Full(why))) => {"),
    answers("непрочитанный свой блок завершает узел", "            Err(store::Error::Unread(why)) => {", "            Err(store::Error::Full(why)) => {"),
    answers("непрочитанный свой блок — не спор", "return Ok(Compared::Found(Conflict::OwnHistory));", "return Ok(Compared::Nothing);"),
    # Время и ответы.
    answers("основание не стареет", "(Phase::CatchingUp | Phase::Ready, Basis::Lack(lack)) => {", "(Phase::Unset, Basis::Lack(lack)) => {"),
    answers("о нехватке говорят каждый раз", "                self.lack = Some(lack);\n", ""),
    answers("начало основания не принимают", "(Phase::Checking, Basis::Enough { .. }) => Event::Enough {", "(Phase::Unset, Basis::Enough { .. }) => Event::Enough {"),
    answers("своей головой называют 0", "None => History::Absent(last(chain.state().height())),", "None => History::Absent(last(0)),"),
    answers("не слежу — «начало»", "return Ok(Head::Unfollowed(Nothing {}));", "return Ok(Head::Start(Nothing {}));"),
    ("причину остановки после запуска забывают", PROCESSES, [("crates/peers/src/answers.rs", "matches!(trust.basis(None), Basis::Stopped(_))", "false")]),
    # Каталог.
    files("остаток не удаляют", "        fs::remove_dir_all(&temporary)?;\n", ""),
    files("нехватку журнала не называют", "Err(error) if error.kind() == ErrorKind::NotFound => Err(Error::NoJournal(name.into())),", "Err(error) if false => Err(Error::NoJournal(error.to_string())),"),
    ("недостающий журнал создают заново", LOGIC, [("crates/peers/src/files.rs", "    let trust = dir(TRUST)?;\n", "    if !folder.join(TRUST).exists() {\n        Trust::create(Dir::create(&folder.join(TRUST))?, random(), network.clone())?;\n    }\n    let trust = dir(TRUST)?;\n")]),
    ("каталог создают сразу на месте", PROCESSES, [("crates/peers/src/files.rs", '    temporary.push(".new");\n', ""), ("crates/peers/src/files.rs", "    fs::rename(&temporary, folder)?;\n", "")]),
    # Сокеты и потоки.
    machine("проверка держит цикл", "                    if let Err(error) = Builder::new().name(\"peers-check\".into()).spawn(run) {\n", "                    run();\n                    if let Err(error) = Ok::<(), std::io::Error>(()) {\n"),
    machine("нарушителя не запоминают", "            self.banned.insert(link.key, Instant::now() + PENALTY);", "            let _ = (link, PENALTY);"),
    machine("нарушителю звонят", "|| self.banned.contains_key(key)", "|| key.is_empty()"),
    machine("потерянному адресу не звонят", "            address.dial = Dial::Wait(Instant::now() + pause);", "            let _ = pause;"),
    machine("остановленный узел звонит", "        if self.phase() == Phase::Stopped {\n            return;\n        }\n", ""),
    machine("остановленный узел принимает", "            if self.phase() == Phase::Stopped\n                || self.incoming", "            if self.incoming"),
    machine("ненужный сеанс оставляют", "|| !self.core.opened(peer)? {", "|| !self.core.opened(peer)? && false {"),
    machine("закрытый сеанс узел не замечает", "                    self.core.gone(peer)?;\n", ""),
    machine("«продолжить» соглашается", '            Some(_) => "узел остановлен противоречием, а разобрать его он ещё не умеет",', "            Some(_) => return Ok(()),"),
    machine("входящих без предела", "                || self.incoming.len() >= INCOMING\n", ""),
    machine("входящие занимают все открытия", "                || openings >= INCOMING_OPENINGS\n", ""),
    machine("место ушедшего не освобождают", "        self.incoming.remove(&peer);\n", ""),
    machine("другой сеанс нарушителя оставляют", "if self.banned.contains_key(&link.key) {\n                Err", "if false {\n                Err"),
    machine("ушедшего нарушителя не запоминают", "                        self.banned.insert(key, Instant::now() + PENALTY);", "                        drop(key);"),
    ("нарушение при открытии прощают", OPENING, [("crates/peers/src/machine.rs", "                if is_violation(&why) {", "                if false {")]),
    # Чтение по высоте.
    store("место без смещения группы", "            at: start + layout.start,", "            at: layout.start,"),
    store("хеш по месту не сверяют", "            .filter(|frame| frame.hash == frame.expected_hash(&place.before))\n", ""),
    ("утраченную запись считают непрочитанной", LOGIC, [("crates/store/src/lib.rs", "ErrorKind::NotFound | ErrorKind::UnexpectedEof => {", "ErrorKind::AddrInUse => {")]),
    store("место записи без части", "                let place = Place {\n                    part,", "                let place = Place {\n                    part: 1,"),
    chain("место нового блока не помнят", "        blocks.extend(journal.last());\n", ""),
    chain("высота на одну меньше", "height.checked_sub(self.before + 1)", "height.checked_sub(self.before)"),
    chain("чужая эпоха — ошибка", 'Err(Fault::Later("другая эпоха"))', 'Err(Fault::Rule(1, "другая эпоха"))'),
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
for tests in (LOGIC, OPENING, PROCESSES, STORE, CHAIN):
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
