"""Намеренные ошибки двух потоков сеанса: python3 records/evidence/orvion-x09.95/mutate.py ПАПКА_СБОРКИ

Каждая ошибка — своя копия пакетов и свой прогон тестов `running`. Код 0: без ошибки тесты прошли, каждую ошибку поймал хотя бы один
тест. Зависание тест сам превращает в отказ. Прогон дольше 5 минут останавливают, это расхождение. Сеть не нужна.
"""
import concurrent.futures, os, pathlib, queue, re, shutil, signal, subprocess, sys

ROOT = pathlib.Path(__file__).resolve().parents[3]
WORK = pathlib.Path(sys.argv[1]).resolve()
CODE, LINK, LIB, QUEUE = "crates/net/src/running.rs", "crates/net/src/link.rs", "crates/net/src/lib.rs", "crates/net/src/exchange.rs"
UNLOCKED = "        drop(state);\n        // TLS мог"

# Первые восемь — из критерия AC-6, остальные добавил автор.
BUGS = [
    ("читают сокет под блокировкой", [(CODE, UNLOCKED, "        // TLS мог"), (CODE, "        count = loop {\n", "        let _held = state;\n        count = loop {\n")]),
    ("пишут в сокет под блокировкой", [(CODE, "        drop(state);\n        let mut rest", "        let _held = state;\n        let mut rest")]),
    ("читающий поток ждёт места в очереди отправки", [
        (QUEUE, "    /// Строки 3–5 приёма.", "    pub fn is_full(&self) -> bool {\n        self.outgoing.iter().any(|line| line.bytes > BYTES / 2)\n    }\n\n    /// Строки 3–5 приёма."),
        (CODE, UNLOCKED, "        drop(state);\n        loop {\n            let state = shared.lock();\n            if !state.exchange.is_full() || state.closed.is_some() {\n                break;\n            }\n"
               "            drop(state);\n            std::thread::sleep(Duration::from_millis(1));\n        }\n        // TLS мог")]),
    ("закрытие не будит пишущий поток", [(CODE, "        self.to_send.notify_all();\n", "")]),
    ("второе приветствие пропускают", [(CODE, "            exchange.accept(", "            if class == format::net::Class::Hello {\n                continue;\n            }\n            exchange.accept(")]),
    ("остаётся последняя причина", [(CODE, "state.closed.get_or_insert(why);", "state.closed = Some(why);")]),
    ("ядро держит сколько хочет", [(LIB, "    unsent::limit(&socket).map_err(link::unset)?;\n", "")]),
    ("класс выбирают, не дождавшись ядра", [(CODE, "        while again(unsent::wait(&shared.socket))?.is_none() {}\n", "")]),
    ("TCP_NODELAY не включён", [(LIB, "    socket.set_nodelay(true).map_err(link::unset)?;\n", "")]),
    ("закрытие не трогает сокет", [(CODE, "        let _ = self.socket.shutdown(Shutdown::Both);\n", "        let _ = Shutdown::Both;\n")]),
    ("закрытие не будит вызывающего", [(CODE, "        self.to_take.notify_all();\n    }\n}", "    }\n}")]),
    ("сообщение пира не будит вызывающего", [(CODE, "        shared.to_take.notify_all();\n", "")]),
    ("«перегрузка» не будит пишущий поток", [(CODE, "        shared.to_send.notify_one();\n", "")]),
    ("отказ по вердикту не будит пишущий поток", [(CODE, "Ok(_) => self.shared.to_send.notify_one(),", "Ok(_) => {}")]),
    ("новое сообщение не будит пишущий поток", [(CODE, "        self.shared.to_send.notify_one();\n        Ok(is_put)", "        Ok(is_put)")]),
    ("нарушение по вердикту не закрывает сеанс", [(CODE, "Err(why) => self.shared.close(why.clone()),", "Err(_) => {}")]),
    ("после нарушения очередь отдают", [(CODE, "                && *why != Closed::Cut\n", "                && *why == Closed::Here\n")]),
    ("после прощания очередь теряют", [(CODE, "                && *why != Closed::Cut\n", "")]),
    ("прощание пира не замечают", [(CODE, "        is_ended |= absorb(", "        let _ = absorb(")]),
    ("остаток открытия теряют", [(CODE, "    mut plain: Vec<u8>,\n", "    _: Vec<u8>,\n"), (CODE, "    let mut count = 0;\n", "    let mut count = 0;\n    let mut plain = Vec::new();\n")]),
    ("в закрытый сеанс ставят", [(CODE, "        if state.closed.is_some() {\n            return Ok(false);\n        }\n", "")]),
    ("ждут дольше срока", [(CODE, "            if left.is_zero() {\n                return Ok(None);", "            if left.is_zero() && state.tls.is_handshaking() {\n                return Ok(None);")]),
    ("конец значения сеанс не закрывает", [(CODE, "        self.close();\n        for thread", "        for thread"), (CODE, "self.threads.drain(..)", "self.threads.drain(..0)")]),
]


def start(copy, target):
    """Своя группа процессов: по сроку останавливают и тесты, а не только Cargo."""
    command = ["cargo", "test", "-p", "net", "--locked", "--lib", "--target-dir", str(target), "--", "running::"]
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
    assert text.count("\nrunning ") == 1, f"{name}: не собралось\n{text[-3000:]}"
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
