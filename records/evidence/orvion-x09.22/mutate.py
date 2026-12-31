"""Намеренные ошибки пакета `net`: python3 records/evidence/orvion-x09.22/mutate.py ПАПКА_СБОРКИ

Каждая ошибка — своя копия пакетов и свой прогон тестов `net`. Код 0: без ошибки тесты прошли, каждую ошибку
поймал хотя бы один тест. Внешние пакеты Cargo берёт по своей настройке, сеть не нужна.
"""
import pathlib, re, shutil, subprocess, sys

ROOT = pathlib.Path(__file__).resolve().parents[3]
WORK = pathlib.Path(sys.argv[1]).resolve()
LIB, LINK, GREETING, TLS = (f"crates/net/src/{name}.rs" for name in ("lib", "link", "greeting", "tls"))
SIGNATURE = "        verify_tls13_signature_with_raw_key(message, &key, signature, &self.algorithms)"

BUGS = [
    ("подпись не сверяют", [(TLS, SIGNATURE, SIGNATURE.replace("signature, &self.algorithms)", "signature, &self.algorithms)\n            .or(Ok(HandshakeSignatureValid::assertion()))"))]),
    ("схему подписи не сверяют", [(TLS, "if signature.scheme != SignatureScheme::ML_DSA_65 {", "if false {")]),
    ("ключ запоминают до подписи", [
        (TLS, "        let revoked = self.revoked.read()", "        crate::SEEN.set(raw(key));\n        let revoked = self.revoked.read()"),
        (LIB, "impl Node {", "thread_local!(static SEEN: std::cell::Cell<Option<PublicKey>> = const { std::cell::Cell::new(None) });\n\nimpl Node {"),
        (LIB, "        let session = open(socket, self.tls.client(known.as_ref())?, &self.hello, end)?;",
              "        let session = open(socket, self.tls.client(known.as_ref())?, &self.hello, end);\n"
              "        if let Some(key) = SEEN.take() {\n            known.get_or_insert(key);\n        }\n        let session = session?;")]),
    ("профиль после рукопожатия не сверяют", [(TLS, "is_first.then_some(1)", "Some(u16::from(is_first).max(1))")]),
    ("группу после рукопожатия не сверяют", [(TLS, "&& group == Some(NamedGroup::X25519MLKEM768)", "&& group.is_some()")]),
    ("пару не сверяют с фактической защитой", [(GREETING, "if best != u64::from(actual) {", "if best != best.max(u64::from(actual)) {")]),
    ("сообщение до подтверждения пропускают", [(GREETING, "            return Err(Closed::Early);", "            return self.next(stream);")]),
    ("кусок до подтверждения принимают", [(GREETING, "            self.joiner.finish(&[]).map_err(|_| Closed::Early)?;\n", "")]),
    ("срока нет", [(LINK, "    let Some(end) = end else { return Ok(None) };", "    let Some(end) = end.filter(|_| false) else {\n        return Ok(None);\n    };")]),
    ("срок у каждого чтения свой", [(LINK, "    let left = end.saturating_duration_since(Instant::now());", "    let left = end.saturating_duration_since(end - crate::OPENING);")]),
    ("открытия не считают", [(LIB, "(count < OPENINGS).then_some(count + 1)", "Some(count + 1)")]),
    ("место не освобождают", [(LIB, "        self.0.fetch_sub(1, Ordering::Relaxed);", "        self.0.fetch_sub(0, Ordering::Relaxed);")]),
    ("исходящие открытия не считают", [(LIB, "        let _place = self.place()?;\n        let socket = TcpStream", "        let socket = TcpStream")]),
    ("ожидаемый ключ не сверяют", [(TLS, "self.expected.as_ref().is_some_and(|own| own != key)", "self.expected.as_ref().is_some_and(|own| own.is_empty())")]),
    ("отзыв не проверяют", [(TLS, "} else if revoked.contains(key) {", "} else if revoked.contains(&[][..]) {")]),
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


def run(name, edits):
    copy = WORK / "copy"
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
    done = subprocess.run(["cargo", "test", "-p", "net", "--locked", "--lib", "--target-dir", str(WORK / "target")],
                          cwd=copy, capture_output=True, text=True)
    text = done.stdout + done.stderr
    assert "\nrunning " in text, f"{name}: не собралось\n{text[-3000:]}"
    return sorted(re.findall(r"^test tests::(\w+) \.\.\. FAILED", text, re.M))


wrong = bool(run("без ошибки", []))
print(f"{'РАСХОЖДЕНИЕ' if wrong else 'совпало'}: без ошибки", flush=True)
for name, edits in BUGS:
    failed = run(name, edits)
    wrong |= not failed
    print(f"{'поймана' if failed else 'НЕ ПОЙМАНА'}: {name}: {', '.join(failed)}", flush=True)
print(f"ошибок {len(BUGS)}. " + ("ЕСТЬ РАСХОЖДЕНИЯ" if wrong else "ВСЁ СОВПАЛО"))
sys.exit(wrong)
