"""Намеренные ошибки пакета `node` и новых частей `format`: каждую должен поймать хотя бы один их тест.

Запуск: python3 records/evidence/orvion-x09.25/mutate.py <пустая папка для копий>
Код 0 — без ошибки тесты прошли, а с каждой ошибкой хотя бы один тест отказал.
"""
import concurrent.futures, os, pathlib, queue, re, shutil, signal, subprocess, sys

ROOT = pathlib.Path(__file__).resolve().parents[3]
WORK = pathlib.Path(sys.argv[1]).resolve()
LIB, CLOCK, POINT, SOURCES, TRUST = (f"crates/node/src/{name}.rs" for name in ("lib", "clock", "point", "sources", "trust"))
PROOF, WIRE, FORMAT = (f"crates/format/src/{name}.rs" for name in ("proof", "wire", "trust"))


def one(name, file, old, new):
    return (name, [(file, old, new)])


BUGS = [
    # Возраст и независимость.
    one("точка впереди времени годится", LIB, "if since > now + TOLERANCE {", "if false {"),
    one("допуска времени нет", LIB, "since > now + TOLERANCE", "since > now"),
    one("старая точка годится", LIB, "if age > WINDOW {", "if false {"),
    one("ровно окно — уже старая", LIB, "if age > WINDOW {", "if age >= WINDOW {"),
    one("хватает одного оператора", LIB, ".len() >= 2", ".len() >= 1"),
    # Время.
    one("время от одного оператора", CLOCK, "if !independent(answers", "if false && !independent(answers"),
    one("разброс времени любой", CLOCK, "if latest - earliest > Duration::from_millis(TOLERANCE) {", "if false {"),
    one("берут раннее время", CLOCK, "Some((latest.max(before), begun))", "Some((earliest.max(before), begun))"),
    one("время идёт назад", CLOCK, "Some((latest.max(before), begun))", "Some((latest, begun))"),
    one("сон не отменяет проверку", CLOCK, ".filter(|(_, begun)| now.slept <= begun.slept + BLUR)", ""),
    one("снова проверять не пора", CLOCK, ">= RECHECK)", ">= RECHECK * 2)"),
    # Сеть и точка.
    one("genesis без двух источников", POINT, "if !independent(sources.iter().copied()) {", "if false {"),
    one("чужой файл genesis", POINT, "if genesis_id(genesis) != id {", "if false {"),
    one("путь записи не проверяют", POINT, "    check_path(source, path, &network.trusted, |_| true).map_err(Fault::Path)?;\n    last", "    let _ = (source, path);\n    last"),
    one("точка в блоке не последняя", POINT, "    last(proof)?;\n    let (number", "    let (number"),
    one("прежняя у точки 1 любая", POINT, "if number == 1 && before != network.trusted.genesis_id {", "if false {"),
    one("сертификат точки не проверяют", POINT, "if !quorum(known.members, &point.proof.confirmation.source.certificate) {", "if false {"),
    one("переходы не проходят", POINT, "        follow(own, chain, &known, network)?;\n", "        let _ = follow(own, chain, &known, network);\n"),
    one("новая версия из чужой сети", POINT, "if !network.owns(&source.header)\n                ||", "if"),
    one("новая версия из другого комитета", POINT, "\n                || source.header.place.committee != network.trusted.committee", ""),
    one("новая версия не последней записью", POINT, "            last(&proof)?;\n", ""),
    one("чужая обёртка — новая версия", POINT, "PointBytes::Wrapper => return Err(Fault::Wrapper),", "PointBytes::Wrapper => return Ok(Answer::Newer { number: 0, id: [0; 32] }),"),
    one("план раньше своей точки", POINT, "confirmed(&step.plan, height)", "confirmed(&step.plan, 0)"),
    one("передача раньше плана", POINT, "confirmed(&step.handover, planned)", "confirmed(&step.handover, 0)"),
    one("передача по другому плану", POINT, "if !refers\n            || plan", "if plan"),
    one("план другого комитета", POINT, "            || plan.committee != *registry\n", ""),
    one("план не следующей эпохи", POINT, "            || plan.epoch.get() != epoch + 1\n", ""),
    one("передача другого комитета", POINT, "            || handover.committee != *registry\n", ""),
    one("высота передачи не сверена", POINT, "            || handover.height.get() != handed\n", ""),
    one("цепочка кончилась в другой эпохе", POINT, "if epoch == point.epoch && members", "if members"),
    one("состав точки не тот, что передан", POINT, " && members == point.members && height", " && height"),
    one("точка не выше передачи", POINT, " && height < point.height {", " {"),
    one("эпоху перехода не сверяют", POINT, "let holds = place.epoch.get() == epoch\n        && check_path(", "let holds = check_path("),
    one("состав перехода не проверяют", POINT, "\n        && quorum(members, &source.certificate);", ";"),
    # Источники.
    one("число спрашивают дважды", SOURCES, " || self.asked.contains_key(&nonce) {", " {"),
    one("отвечает другой источник", SOURCES, "if *asked_who != who {", "if false {"),
    one("поздний ответ берут", SOURCES, "if now.saturating_sub(sent) > REPLY {", "if false {"),
    one("ответ на другой вопрос", SOURCES, "if message.question != *question {", "if false {"),
    one("ответ другой сети", SOURCES, "if message.genesis_id != network.trusted().genesis_id {", "if false {"),
    one("подпись источника не проверяют", SOURCES, "if !signed(Purpose::Source,", "if false && !signed(Purpose::Source,"),
    one("ответ не к вопросу", SOURCES, "if !fits(question, &message.answer) {", "if false {"),
    one("число годится снова", SOURCES, "        self.asked.remove(&message.nonce);\n", ""),
    one("время считают от ответа", SOURCES, "saturating_sub(sent);\n                let error", "saturating_sub(now);\n                let error"),
    one("отставшего спрашивают о новом", SOURCES, "numbers.range(..=*last)", "numbers.range(..)"),
    one("отставшего не спрашивают", SOURCES, "wanted.push((*who, *number));", "let _ = who;"),
    one("две верные точки — не спор", SOURCES, "return Judgement::Conflict(one.clone(), two.clone());", "let _ = (one, two);"),
    one("разобранная пара — снова спор", SOURCES, "\n                    && !settled(*number, first, second)", ""),
    one("точка под чужим ID", SOURCES, "Some(Answer::Valid(point)) if point.known().id == *id =>", "Some(Answer::Valid(point)) =>"),
    one("точка под чужим номером", SOURCES, "(point.known().number == number).then_some(point)", "Some(point)"),
    one("хватает одного источника", SOURCES, "operators(*n, id) >= 2", "operators(*n, id) >= 1"),
    one("берут самую старую точку", SOURCES, "named.iter().rfind(", "named.iter().find("),
    one("другую точку с этим номером не видят", SOURCES, "if named.iter().any(|(n, other)| *n == number && *other != id) {", "if false {"),
    one("новую версию не замечают", SOURCES, "bodies.get(&id) == Some(&Answer::Newer { number, id })", "false"),
    one("без времени судят", SOURCES, "return Judgement::Lack(Lack::NoTime);", "return Judgement::Enough(External { point, since: 0 });"),
    one("стоящая сеть не продлевает", SOURCES, "since = since.max(stood);", "let _ = stood;"),
    one("стоящая сеть при точке новее", SOURCES, "\n            && named.iter().all(|(n, _)| *n <= number)", ""),
    one("стоящую сеть заявил один", SOURCES, "times.iter().rev().nth(1)", "times.iter().rev().next()"),
    one("стоит на другой точке", SOURCES, "if *n == number && block == id {", "if *n == number || block == id {"),
    one("возраст внешней точки любой", SOURCES, "            Err(lack) => Judgement::Lack(lack),\n", "            Err(_) => Judgement::Enough(External { point: None, since }),\n"),
    # Свой журнал.
    one("журнал другой сети", TRUST, "if state.genesis_id != network.trusted().genesis_id {", "if false {"),
    one("пустой журнал без отказа ряда", TRUST, "let next = own.as_ref().map(next);", "let next = None;"),
    one("прежние части не удаляют", TRUST, "if part > before {", "if false {"),
    one("остановка не видна", TRUST, "            return Basis::Stopped(cause);", "            let _ = cause;"),
    one("открытый спор не мешает", TRUST, "            return Basis::Lack(Lack::Dispute);", ""),
    one("принимают остановленным", TRUST, "        self.running()?;\n        let External", "        let External"),
    one("сверяют остановленным", TRUST, "        self.running()?;\n        let (Some(_)", "        let (Some(_)"),
    one("вторая остановка поверх первой", TRUST, "        self.running()?;\n        let mut state = self.state.clone();\n        state.halt = Some(cause);", "        let mut state = self.state.clone();\n        state.halt = Some(cause);"),
    one("дело при открытом споре", TRUST, "        if self.state.open.as_slice().is_empty() {\n            Ok(())\n        } else {", "        if true {\n            Ok(())\n        } else {"),
    one("спор не закрыт, а точку берут", TRUST, "return Ok((self, Accepted::Not(NotAccepted::Open)));", "continue;"),
    one("проигравшую точку оставляют", TRUST, "                PairPlace::Point(_) => true,", "                PairPlace::Point(_) => false,"),
    one("проигравшую высоту оставляют", TRUST, "own.height >= at.height.get())", "false && own.height >= at.height.get())"),
    one("своя точка ниже спора теряется", TRUST, "own.height >= at.height.get())", "own.height > 0)"),
    one("спор другого комитета отменяет точку", TRUST, "                    at.committee == *registry\n                        && own", "                    own"),
    one("забывают новые пары", TRUST, "closed.drain(..closed.len().saturating_sub(PAIRS));", "closed.truncate(PAIRS);"),
    one("сохранённой точки нет — верят", TRUST, "return Ok((self, Accepted::Not(NotAccepted::NoOwn { number })));", "return Ok((self, Accepted::Checked));"),
    one("расхождение внизу не останавливает", TRUST, "if mine != id {", "if false {"),
    one("сверку под старой точкой забывают", TRUST, "                Some(_) => Accepted::Unchecked,\n                None", "                Some(_) => Accepted::Checked,\n                None"),
    one("отсчёт молодеет от старой точки", TRUST, "Time::new(since.max(state.since.get()))?", "Time::new(since)?"),
    one("прежнюю точку не помнят", TRUST, "if let (None, Some(own)) = (&state.link, own) {", "if let (None, Some(own)) = (&state.link, own.filter(|_| false)) {"),
    one("прежнюю точку заменяют новой", TRUST, "if let (None, Some(own)) = (&state.link, own) {", "if let (_, Some(own)) = (&state.link, own) {"),
    one("отсчёт внешней точки не берут", TRUST, "        state.since = Time::new(since)?;\n", ""),
    one("расхождение ряда не останавливает", TRUST, "    if id == target.block {", "    if true {"),
    one("ряд длиннее нужного", TRUST, "if number > target.number.get() {", "if number >= target.number.get() {"),
    one("звено с чужим ID", TRUST, "block_id(&proof.confirmation.source.header) == id\n            &&", "true &&"),
    one("звено с чужим номером", TRUST, "            && content(&proof).0 == number\n", ""),
    one("запись звена не сверяют", TRUST, "\n            && bound(&proof, &self.network).is_ok();", ";"),
    one("итог сверки не пишут", TRUST, "if linked != Linked::More {", "if false {"),
    one("выбор ветки вместо достигнутой высоты", TRUST, "reached.is_some_and(|reached| reached >= wanted)", "false"),
    one("точка ниже спора закрывает его", TRUST, "reached.is_some_and(|reached| reached >= wanted)", "true"),
    one("точка выше спора — верный блок", TRUST, "(is_here && reached == Some(wanted)).then_some(id)", "is_here.then_some(id)"),
    one("точка реестра — блок другого комитета", TRUST, "((closing.recorded)(&at.committee), at.height.get(), false)", "((closing.recorded)(&at.committee), at.height.get(), true)"),
    one("выбор третьего блока", TRUST, "choices.filter(|(_, block)| sides.contains(block)).collect()", "choices.filter(|(_, block)| sides.contains(block) || true).collect()"),
    one("выбор одного источника", TRUST, "if !independent(choices.iter()", "if false && !independent(choices.iter()"),
    one("источники выбрали разное", TRUST, "\n                || choices.iter().any(|(_, other)| other != branch)", ""),
    one("следующая точка не по номеру", TRUST, "if known.number != own.number + 1 ||", "if"),
    one("следующая точка не по ссылке", TRUST, " || point.before() != own.id", ""),
    one("следующая точка не выше", TRUST, " || known.height <= own.height", ""),
    one("отсчёт следующей точки раньше", TRUST, "Time::new(known.time.max(state.since.get()))?", "Time::new(known.time)?"),
    one("ряд назад начат заново", TRUST, "trust.next = trust.next.or(Some(next(&point)));", "trust.next = Some(next(&point));"),
    one("источники о разных номерах", TRUST, "if one.number != two.number {", "if false {"),
    one("после спора своей точки хватает", TRUST, "            open.push(Valid::new(Pair {", "            let _ = (Valid::new(Pair {"),
    # Спор о высоте.
    one("тот же блок — спор", TRUST, "if id == block_id(&ours.header) {", "if false {"),
    one("своё подтверждение не проверяют", TRUST, "if !certified(ours) {", "if false {"),
    one("чужое подтверждение не проверяют", TRUST, "if !certified(theirs) {", "if false {"),
    one("сертификат чужого блока", TRUST, "source.certificate.block == block_id(&source.header)\n                &&", "true &&"),
    one("сертификат чужого места", TRUST, "                && source.certificate.place == source.header.place\n", ""),
    one("подписи спора не проверяют", TRUST, "                && quorum(members, &source.certificate)\n        };", "        };"),
    one("другое место — спор", TRUST, "if *place != ours.header.place {", "if false {"),
    one("старая подпись останавливает", TRUST, "if now.saturating_sub(ours.header.time.get()) > WINDOW {", "if false {"),
    one("время спора по чужому блоку", TRUST, "now.saturating_sub(ours.header.time.get()) > WINDOW", "now.saturating_sub(theirs.header.time.get()) > WINDOW"),
    one("разобранный спор снова останавливает", TRUST, "        if is_closed {", "        if false {"),
    one("разобран другой спор этой высоты", TRUST, "            at == height && [[own, id], [id, own]].contains(&[pair.first, pair.second])", "            at == height"),
    one("отвергнутая ветка останавливает", TRUST, "Some(_) if [pair.first, pair.second].contains(&id) => return Conflict::Old,", "Some(_) if false => return Conflict::Old,"),
    one("неизвестный верный блок не спросят", TRUST, "None if [pair.first, pair.second].contains(&id) => return Conflict::OwnHistory,", "None if false => return Conflict::OwnHistory,"),
    one("чужой заголовок в ветке", TRUST, "Some(header) if block_id(header) == id && header", "Some(header) if header"),
    one("своя точка не опора ветки", TRUST, "if is_point || mine(height)", "if mine(height)"),
    one("свой блок не опора ветки", TRUST, "if is_point || mine(height) == Some(id) {", "if is_point {"),
    one("точка реестра — опора другого комитета", TRUST, "*committee == self.network.trusted().committee\n                && (own", "(own"),
    one("нехватку заголовков не видят", TRUST, "_ => return Conflict::Headers,", "_ => return Conflict::Stopped,"),
    one("разобранные точки не помнят", TRUST, "matches!(&pair.place, PairPlace::Point(at) if at.number.get() == number)", "false"),
    one("разобран любой номер", TRUST, "PairPlace::Point(at) if at.number.get() == number)", "PairPlace::Point(_) if number > 0)"),
    one("разобрана пара с одной точкой", TRUST, "\n                && [pair.first, pair.second].contains(second)", "\n                && second != first"),
    one("отвергнутый блок берут", TRUST, "Some(truth) if at == height && truth != *id => return Admission::No,", "Some(truth) if false && truth != *id => return Admission::No,"),
    one("неизвестную высоту берут", TRUST, "None if at <= height => answer = Admission::Unknown,", "None if false => answer = Admission::Unknown,"),
    one("неизвестное закрывает и то, что ниже", TRUST, "None if at <= height =>", "None if at > 0 =>"),
    # Верный блок по ссылкам.
    one("опору реестра даёт вызывающий", TRUST, "Some(anchor) if !is_registry => anchor,", "Some(anchor) => anchor,"),
    one("ряд назад рвётся", TRUST, "if block_id(header) != wanted || place", "if place"),
    one("ряд другого комитета", TRUST, " || place.committee != *committee || found", " || found"),
    one("лишний заголовок после найденного", TRUST, " || found.is_some() {", " {"),
    one("верный блок чужой высоты", TRUST, "if place.height == height {", "if place.height >= height {"),
    one("верный блок — и другим высотам", TRUST, "if at.committee == *committee && at.height == height);", "if at.committee == *committee);"),
    one("верный блок — и другим комитетам", TRUST, "if at.committee == *committee && at.height == height);", "if at.height == height);"),
    one("верный блок меняют", TRUST, "if is_it && pair.truth.is_none() {", "if is_it {"),
    # Части `format`.
    one("кворум — ровно две трети", PROOF, "weight * 3 > all * 2\n", "weight * 3 >= all * 2\n"),
    one("кворум по числу подписей", PROOF, "let weight: u64 = signers.iter().map(|signer| signer.weight.get()).sum();", "let weight = signers.len() as u64;"),
    one("подпись не состава", PROOF, "        .map(|signed| members.get(signed.index.get() as usize))\n", "        .filter_map(|signed| members.get(signed.index.get() as usize).map(Some))\n"),
    one("подписи кворума не проверяют", PROOF, "signed(purpose, &signer.vote_key, &message, &signed_by.signature)", "true || signed(purpose, &signer.vote_key, &message, &signed_by.signature)"),
    one("длинная точка", PROOF, "if bytes.len() > Class::History.limit() {", "if false {"),
    one("чужая версия в сертификате — версия точки", PROOF, "        return Ok(PointBytes::Wrapper);", "        {}"),
    one("версию заголовка не видят", PROOF, "(header.start < *end && *end <= header.end) || record", "record"),
    one("версию записи не видят", PROOF, " || record.start < *end)", ")"),
    one("путь новой версии не сверяют", PROOF, "if journal_hash(&path.before, count as u32, &root) != source.header.journal {", "if false {"),
    one("место вне блока", PROOF, "(path.place.get() < count)", "(true)"),
    one("нулевая версия — чужая", WIRE, "if field.iter().any(|byte| *byte != 0) =>", "=>"),
    one("чужую версию читает и обычное чтение", WIRE, "            foreign: None,\n", "            foreign: Some(Vec::new()),\n"),
    one("у спора разные места", FORMAT, "link(ours.place == theirs.place && ours != theirs)", "link(ours != theirs)"),
    one("у спора один блок", FORMAT, "link(ours.place == theirs.place && ours != theirs)", "link(ours.place == theirs.place)"),
    one("точки спора равны", FORMAT, "link(self.ours != self.theirs)", "Ok(())"),
    one("блоки пары равны", FORMAT, "link(self.first != self.second)", "Ok(())"),
    one("своя и чужая точка переставлены", FORMAT, "\"своя\" ours: Hash,\n        \"чужая\" theirs: Hash,", "\"чужая\" theirs: Hash,\n        \"своя\" ours: Hash,"),
    one("коды причин переставлены", FORMAT, "1 Heights(Box<Valid<Heights>>) \"блоки высоты\",\n        2 Points(", "2 Heights(Box<Valid<Heights>>) \"блоки высоты\",\n        1 Points("),
]


def start(copy, target):
    """Своя группа процессов: по сроку останавливают и тесты, а не только Cargo."""
    command = ["cargo", "test", "-p", "node", "-p", "format", "--locked", "--lib", "--no-fail-fast", "--target-dir", str(target)]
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
    if text.count("\nrunning ") != 2:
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
