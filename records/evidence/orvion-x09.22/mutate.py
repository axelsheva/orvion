"""Намеренные ошибки пакета `net`: python3 records/evidence/orvion-x09.22/mutate.py ПАПКА_СБОРКИ

Каждая ошибка — своя копия пакетов и свой прогон тестов `net`. Код 0: без ошибки тесты прошли, каждую ошибку
поймал хотя бы один тест. Внешние пакеты Cargo берёт по своей настройке, сеть не нужна.
"""
import concurrent.futures, pathlib, queue, re, shutil, subprocess, sys

ROOT = pathlib.Path(__file__).resolve().parents[3]
WORK = pathlib.Path(sys.argv[1]).resolve()
LIB, LINK, GREETING, TLS = (f"crates/net/src/{name}.rs" for name in ("lib", "link", "greeting", "tls"))
SIGNATURE = "        verify_tls13_signature_with_raw_key(message, &key, signature, &self.algorithms)"

BUGS = [
    ("подпись не сверяют", [(TLS, SIGNATURE, SIGNATURE.replace("signature, &self.algorithms)", "signature, &self.algorithms)\n            .or(Ok(HandshakeSignatureValid::assertion()))"))]),
    ("схему подписи не сверяют", [(TLS, "if signature.scheme != SignatureScheme::ML_DSA_65 {", "if false {")]),
    ("ключ запоминают до подписи", [
        (TLS, "    fn key(&self, key: &[u8]) -> Result<(), Error> {\n", "    fn key(&self, key: &[u8]) -> Result<(), Error> {\n        crate::SEEN.set(raw(key));\n"),
        (LIB, "impl Node {", "thread_local!(static SEEN: std::cell::Cell<Option<PublicKey>> = const { std::cell::Cell::new(None) });\n\nimpl Node {"),
        (LIB, "        let session = self.open(socket, self.tls.client(known.as_ref())?, end)?;",
              "        let session = self.open(socket, self.tls.client(known.as_ref())?, end);\n"
              "        if let Some(key) = SEEN.take() {\n            known.get_or_insert(key);\n        }\n        let session = session?;")]),
    ("профиль после рукопожатия не сверяют", [(TLS, "is_first.then_some(1)", "Some(u16::from(is_first).max(1))")]),
    ("группу после рукопожатия не сверяют", [(TLS, "&& group == Some(NamedGroup::X25519MLKEM768)", "&& group.is_some()")]),
    ("пару не сверяют с фактической защитой", [(GREETING, "if best != u64::from(actual) {", "if best != best.max(u64::from(actual)) {")]),
    ("сообщение до подтверждения пропускают", [(GREETING, "        if class != Class::Hello {\n            return Err(Closed::Early);", "        if class != Class::Hello {\n            return self.next(stream);")]),
    ("кусок до подтверждения принимают", [(GREETING, "if !self.joiner.is_only(Class::Hello) {", "if false {")]),
    ("срока нет", [(LINK, "    let Some(end) = end else { return Ok(None) };", "    let Some(end) = end.filter(|_| false) else {\n        return Ok(None);\n    };")]),
    ("срок у каждого чтения свой", [(LINK, "    let left = end.saturating_duration_since(Instant::now());", "    let left = end.saturating_duration_since(end - crate::OPENING);")]),
    ("открытия не считают", [(LIB, "(count < OPENINGS).then_some(count + 1)", "Some(count + 1)")]),
    ("место не освобождают", [(LIB, "        self.0.fetch_sub(1, Ordering::Relaxed);", "        self.0.fetch_sub(0, Ordering::Relaxed);")]),
    ("исходящие открытия не считают", [(LIB, "        let _place = self.place()?;\n        let socket = TcpStream", "        let socket = TcpStream")]),
    ("исходящее открытие места не держит", [(LIB, "        let _place = self.place()?;\n        let socket = TcpStream", "        drop(self.place()?);\n        let socket = TcpStream")]),
    ("срок 12 с", [(LIB, "Duration::from_secs(10)", "Duration::from_secs(12)")]),
    ("открытий 64", [(LIB, "const OPENINGS: usize = 16;", "const OPENINGS: usize = 64;")]),
    ("отзыв во время открытия не видят", [(LIB, "if self.tls.is_revoked(&session.peer) {", "if false {")]),
    ("прощание TLS не замечают", [(LINK, "            self.is_ended = state.peer_has_closed();\n", "            let _ = state.peer_has_closed();\n")]),
    ("сброс на macOS называют сбоем сокета", [(LINK, "        ErrorKind::InvalidInput => Closed::Cut,\n", "")]),
    ("неверный адрес называют обрывом", [(LINK, "        ErrorKind::TimedOut => Closed::Late,\n", "        ErrorKind::TimedOut => Closed::Late,\n        ErrorKind::InvalidInput => Closed::Cut,\n")]),
    ("соединения не дождались — называют обрывом", [(LINK, "        ErrorKind::TimedOut => Closed::Late,\n", "")]),
    ("обрыв ядра в сеансе называют сроком", [(LINK, "        ErrorKind::TimedOut\n        | ErrorKind::ConnectionReset", "        ErrorKind::TimedOut => Closed::Late,\n        ErrorKind::ConnectionReset")]),
    ("отзыв сверяют только после открытия", [(TLS, "} else if revoked.contains(key) {", "} else if revoked.contains(&[][..]) {")]),
    ("режим слушателя не меняют", [(LIB, "    socket.set_nonblocking(false).map_err(link::unset)?;\n", "")]),
    ("ожидаемый ключ сверяют по началу", [(TLS, "self.expected.as_ref().is_some_and(|own| own != key)", "self.expected.as_ref().is_some_and(|own| own[..64] != key[..64])")]),
    ("из пределов сверяют только К6", [(GREETING, "if ours.limits != theirs.limits {", "if ours.limits.address != theirs.limits.address {")]),
    ("имя узла уходит в сеть", [(TLS, "config.enable_sni = false;", "config.enable_sni = true;")]),
    ("версии сверяют раньше сети", [(GREETING, "pub fn check(ours: &Hello, theirs: &Hello, actual: u16) -> Result<Pair, Closed> {\n", "pub fn check(ours: &Hello, theirs: &Hello, actual: u16) -> Result<Pair, Closed> {\n    choose(ours.pairs.as_slice(), theirs.pairs.as_slice(), actual)?;\n")]),
    ("ожидаемый ключ не сверяют", [(TLS, "self.expected.as_ref().is_some_and(|own| own != key)", "self.expected.as_ref().is_some_and(|own| own.is_empty())")]),
    ("отзыв не проверяют", [(TLS, "} else if revoked.contains(key) {", "} else if revoked.contains(&[][..]) {"),
                               (LIB, "if self.tls.is_revoked(&session.peer) {", "if false {")]),
    ("свой ключ у пира принимают", [(TLS, "let why = if key == self.own {", "let why = if key.is_empty() {")]),
    ("ключ первого сеанса не запоминают", [(LIB, "        known.get_or_insert_with(|| session.peer.clone());\n", "")]),
    ("подтверждение не сверяют", [(GREETING, "if (&agree.chosen, &agree.sent, &agree.received) != (pair, pairs, &self.ours.pairs) {", "if false && agree.chosen != *pair && pairs != pairs {")]),
    ("в подтверждении сверяют только пару", [(GREETING, "if (&agree.chosen, &agree.sent, &agree.received) != (pair, pairs, &self.ours.pairs) {", "if agree.chosen != *pair && *pairs == *pairs {")]),
    ("chain_id не сверяют", [(GREETING, "if (&ours.genesis_id, &ours.chain_id) != (&theirs.genesis_id, &theirs.chain_id) {", "if ours.genesis_id != theirs.genesis_id {")]),
    ("genesis ID не сверяют", [(GREETING, "if (&ours.genesis_id, &ours.chain_id) != (&theirs.genesis_id, &theirs.chain_id) {", "if ours.chain_id != theirs.chain_id {")]),
    ("пределы не сверяют", [(GREETING, "if ours.limits != theirs.limits {", "if false {")]),
    ("для старшей защиты нет обмена — берут слабее", [(GREETING, "        .filter(|pair| protection(pair) == best && theirs.contains(pair))", "        .filter(|pair| theirs.contains(pair))")]),
    ("объявлена вторая пара", [(GREETING, "pub const PAIRS: [(u16, u16); 1] = [(1, 1)];", "pub const PAIRS: [(u16, u16); 2] = [(1, 1), (2, 1)];")]),
    ("сервер выдаёт билеты", [(TLS, "server.send_tls13_tickets = 0;", "server.send_tls13_tickets = 2;")]),
    ("сервер выдаёт билеты по просьбе", [(TLS, "server.max_tls13_tickets = 0;", "server.max_tls13_tickets = 4;")]),
    ("сервер берёт 0-RTT", [(TLS, "server.max_early_data_size = 0;", "server.max_early_data_size = 16_384;")]),
    ("клиент возобновляет сеансы", [(TLS, "        config.resumption = Resumption::disabled();\n", "        let _ = Resumption::disabled();\n")]),
    ("настройка клиента своя у каждого сеанса", [(TLS, "                clients.insert(expected, config.clone());\n", "")]),
    ("секреты сеанса наружу", [(TLS, "        config.enable_sni = false;\n", "        config.enable_sni = false;\n        config.enable_secret_extraction = true;\n")]),
]


folders = queue.SimpleQueue()
for number in range(4):
    folders.put(WORK / str(number))


def run(case):
    folder = folders.get()
    try:
        return check(folder, *case)
    finally:
        folders.put(folder)


def check(folder, name, edits):
    copy = folder / "copy"
    shutil.rmtree(copy, ignore_errors=True)
    copy.mkdir(parents=True)
    for item in ("Cargo.toml", "Cargo.lock", "rust-toolchain.toml"):
        shutil.copy(ROOT / item, copy)
    for item in ("crates", "docs", "records/evidence"):
        (copy / item).parent.mkdir(parents=True, exist_ok=True)
        shutil.copytree(ROOT / item, copy / item)
    for file, old, new in edits:
        path = copy / file
        text = path.read_text(encoding="utf-8")
        assert text.count(old) == 1, f"{name}: правка нашла {text.count(old)} мест"
        path.write_text(text.replace(old, new), encoding="utf-8")
    done = subprocess.run(["cargo", "test", "-p", "net", "--locked", "--lib", "--target-dir", str(folder / "target")],
                          cwd=copy, capture_output=True, text=True)
    text = done.stdout + done.stderr
    assert "\nrunning " in text, f"{name}: не собралось\n{text[-3000:]}"
    return sorted(re.findall(r"^test tests::(\w+) \.\.\. FAILED", text, re.M))


wrong = bool(run(("без ошибки", [])))
print(f"{'РАСХОЖДЕНИЕ' if wrong else 'совпало'}: без ошибки", flush=True)
with concurrent.futures.ThreadPoolExecutor(4) as pool:
    for (name, _), failed in zip(BUGS, pool.map(run, BUGS)):
        wrong |= not failed
        print(f"{'поймана' if failed else 'НЕ ПОЙМАНА'}: {name}: {', '.join(failed)}", flush=True)
print(f"ошибок {len(BUGS)}. " + ("ЕСТЬ РАСХОЖДЕНИЯ" if wrong else "ВСЁ СОВПАЛО"))
sys.exit(wrong)
