"""Намеренные ошибки расчёта T07: каждую обязаны поймать тесты пакета economy.
Запуск из корня копии: python3 -B records/evidence/orvion-6yc.8/mutations.py. Правит файлы и возвращает их.
Ниже: имя, файл, было, стало. В конце — потеря единицы при списании со сверкой сумм и без неё.
"""
import pathlib, re, subprocess

SOURCE = pathlib.Path("crates/economy/src")
CHECK = "if self.supply.checked_sub(self.burned) == Some(rest) {"
LOSS = ("let rest = base - burned;", "let rest = (base - burned).saturating_sub(1);")
REPEAT = """return check(
                    launch.receipts[first].sample == receipt.sample,
                    Code::Repeat,
                );"""

M = [
    # AC-4: раздача, состав и годы
    ("ставка округлена до 0,01 %", "years.rs", "        (top, bottom)\n    } else {", "        ((top * 10_000 + bottom / 2) / bottom, 10_000)\n    } else {"),
    ("остаток раздачи отдан", "launch.rs", "let supply = (all > 0).then(|| payouts.values().sum());", "let supply = (all > 0).then_some(profile.pool);"),
    ("выплата вверх", "launch.rs", "profile.pool * own / all)", "(profile.pool * own).div_ceil(all))"),
    ("из двух квитанций действует последняя", "input.rs", REPEAT,
     REPEAT.replace("return ", "").replace(");", ")?;") + "\n                launch.receipts[first].wrong = receipt.wrong;\n                return Ok(());"),
    ("засчитаны обе квитанции", "input.rs", REPEAT, REPEAT.replace("return ", "").replace(");", ")?;")),
    ("P6 начислено", "launch.rs", "            proved.insert(receipt.key);\n", "            if proved.is_empty() && caught.len() > 99 {\n                proved.insert(receipt.key);\n            }\n"),
    ("выборку не смотрят", "launch.rs", "            caught.insert(receipt.key);\n", "            if caught.len() > 99 {\n                caught.insert(receipt.key);\n            }\n"),
    ("неверна любая единица, не только выборка", "launch.rs", ".any(|unit| receipt.wrong.contains(unit))", ".any(|_| !receipt.wrong.is_empty())"),
    ("возражает и пойманный", "launch.rs", ".filter(|_| !caught.contains(objection.by))", ""),
    ("возражений без предела", "launch.rs", "if *made == own.len() {", "if *made == own.len() + 9 {"),
    ("возражений на одно меньше", "launch.rs", "if *made == own.len() {", "if *made + 1 == own.len() {"),
    ("ошибка возражения бесплатна", "launch.rs", "*lost.entry(objection.by).or_default() += 1;", "*lost.entry(objection.by).or_default() += 0;"),
    ("снята первая партия, а не последняя", "launch.rs", "&own[..kept]", "&own[own.len() - kept..]"),
    ("заявка без синхронизации принята", "launch.rs", " && launch.synced.contains(key)", ""),
    ("предел 1/5 снят", "launch.rs", "weight * OPERATOR > total", "weight * OPERATOR > total * OPERATOR"),
    ("ровно 1/5 отклонено", "launch.rs", "weight * OPERATOR > total", "weight * OPERATOR >= total"),
    ("действует последняя заявка", "launch.rs", "let first = seen.insert(*key);", "seen.insert(*key);\n        let first = true;"),
    ("заявка больше выплаты", "launch.rs", "amount <= payout)", "amount <= &(payout + 1))"),
    ("заявка меньше минимума", "launch.rs", "let enough = *amount >= profile.minimum * profile.unit;", "let enough = *amount + 1 >= profile.minimum * profile.unit;"),
    ("равна минимуму — отклонена", "launch.rs", "let enough = *amount >= profile.minimum * profile.unit;", "let enough = *amount > profile.minimum * profile.unit;"),
    ("вес округлён вверх", "launch.rs", "amount / (profile.weight * profile.unit)", "amount.div_ceil(profile.weight * profile.unit)"),
    ("переполнение дало число", "lib.rs", "if value > max {", "if value > max && max == 0 {"),
    ("MAX ровно отклонён", "lib.rs", "if value > max {", "if value >= max {"),
    ("ставка без нижнего предела", "years.rs", "if top * 100 > bottom {", "if top * 100 > 0 {"),
    ("сжигание до выпуска", "years.rs", "(supply + issue(supply, year))", "(supply + issue(supply - burn.min(supply), year))"),
    ("год 366 суток", "years.rs", "pub const DAYS: u128 = 365;", "pub const DAYS: u128 = 366;"),
    ("квота без разности", "years.rs", "issue * number(last) / DAYS - issue * (number(first) - 1) / DAYS", "issue * (number(last) + 1 - number(first)) / DAYS"),
    ("квота от S₀ в любом году", "years.rs", "        supply = next(profile, supply, past, 0)?;\n", "        next(profile, supply, past, 0)?;\n"),
    ("доля заказов без комиссий", "years.rs", "let all = orders + issued + fees;", "let all = orders + issued + fees * 0;"),
    # AC-5: суммы
    ("сжигание вверх", "books.rs", "let burned = base / 2;", "let burned = base.div_ceil(2);"),
    ("надбавка сгорает с базой", "books.rs", "let burned = base / 2;", "let burned = (base + extra) / 2;"),
    ("остаток кошелька отдан", "books.rs", "                *purse -= old;\n", "                *purse -= old;\n                if word == \"validator\" && *purse < 3 {\n                    self.free += *purse;\n                    *purse = 0;\n                }\n"),
    ("C только по сделанным работам", "books.rs", "close.works, work,", "close.workers.iter().map(|(_, own)| own).sum(), work,"),
    ("комиссия реестра после раздачи", "books.rs", "self.accrued.remove(REGISTRY).unwrap_or_default();\n        self.fill(profile, own);", "self.accrued.get(REGISTRY).copied().unwrap_or_default();\n        self.fill(profile, (own.0 * 0, own.1 * 0));"),
    ("надбавка в кошелёк работы", "books.rs", "self.validators += part + extra;\n        self.work += rest - part;", "self.validators += part;\n        self.work += rest - part + extra;"),
    ("остаток доли базы — валидаторам", "books.rs", "let part = rest * profile.beta.0 / profile.beta.1;", "let part = (rest * profile.beta.0).div_ceil(profile.beta.1);"),
    ("V вверх", "books.rs", "close.quota * profile.alpha.0 / profile.alpha.1", "(close.quota * profile.alpha.0).div_ceil(profile.alpha.1)"),
    ("выпущена вся квота", "books.rs", "within(self.supply + issued, profile.max)?", "within(self.supply + close.quota, profile.max)?"),
    ("сжигание не уменьшило S", "books.rs", "        take(&mut self.supply, close.burned)?;\n", ""),
    ("закрытие учло всё сжигание", "books.rs", "take(&mut self.burned, close.burned)?;", "take(&mut self.burned, close.burned)?;\n        self.burned = 0;"),
    ("второй сбор при открытом", "books.rs", "if fee == (0, 0) || self.open.contains_key(committee) {", "if fee == (0, 0) {"),
    ("пустой сбор", "books.rs", "if fee == (0, 0) || self.open.contains_key(committee) {", "if self.open.contains_key(committee) {"),
    ("ABORT сбора без надбавки", "books.rs", "        self.accrue(committee, fee);\n        Ok(String::new())", "        self.accrue(committee, (fee.0 + fee.1, 0));\n        Ok(String::new())"),
    ("изъятое пропало", "books.rs", "        self.seized += amount;\n", ""),
    ("изъятие из свободного", "books.rs", "take(&mut self.stake, amount)?;", "take(&mut self.free, amount)?;"),
    ("заявки остались свободными", "books.rs", "books.free = books.supply - books.stake;", "books.free = books.supply;"),
    ("состояние без состава", "books.rs", "!started.members.is_empty()", "true"),
    ("сумма не сверена", "books.rs", CHECK, "if self.supply.checked_sub(self.burned) == Some(rest) || rest > 0 {"),
    *((f"из равенства выпало: {term}", "books.rs", f"            + {term}\n" if term != "self.free" else "let rest = self.free\n            + ", "" if term != "self.free" else "let rest = 0\n            + ")
      for term in ("self.free", "self.bound", "self.stake", "self.vote", "self.seized", "self.accrued()", "self.validators")),
    ("из равенства выпало: self.work", "books.rs", "\n            + self.work;", ";"),
    ("из равенства выпало: self.burned", "books.rs", CHECK, "if Some(self.supply) == Some(rest) {"),
    # чтение
    ("нет LF в конце", "input.rs", ".strip_suffix(b\"\\n\")\n        .filter(|line| line.is_ascii())", ".strip_suffix(b\"\\n\")\n        .or(Some(line))\n        .filter(|line| line.is_ascii())"),
    ("не ASCII в заметке", "input.rs", ".filter(|line| line.is_ascii())", ".filter(|line| !line.is_empty() || line.is_empty())"),
    ("ноль впереди", "input.rs", "if !digits || (text.len() > 1 && text.starts_with('0')) {", "if !digits {"),
    ("19 цифр", "input.rs", "(1..=18).contains(&text.len())", "(1..=19).contains(&text.len())"),
    ("имя длиннее", "input.rs", "(1..=32).contains(&text.len())", "(1..=33).contains(&text.len())"),
    ("повтор в списке", "input.rs", "is_sorted_by(|a, b| a < b)", "is_sorted_by(|a, b| a <= b)"),
    ("число больше MAX", "input.rs", "f.numbers.iter().any(|n| *n > input.profile.max)", "f.numbers.iter().any(|n| *n > input.profile.max * 9)"),
    ("файл без профиля", "input.rs", "if stage < place::READY {", "if stage == 0 {"),
    ("место строки не сверено", "input.rs", "if !(from..=to).contains(stage) {", "if !(from..=to).contains(stage) && *stage < place::READY {"),
    ("единица больше партии", "input.rs", "(1..=profile.batch).contains(unit)", "(1..=profile.batch + 1).contains(unit)"),
    ("единица 0", "input.rs", "(1..=profile.batch).contains(unit)", "(0..=profile.batch).contains(unit)"),
    ("длина выборки", "input.rs", "receipt.sample.len() as u128 == profile.sample", "receipt.sample.len() as u128 <= profile.sample"),
    ("другая выборка у повтора", "input.rs", "launch.receipts[first].sample == receipt.sample", "first < usize::MAX"),
    ("возражение себе", "input.rs", "            check(by != key, Code::Reference)?;\n", ""),
    ("квота разных лет", "input.rs", "known && first.div_ceil(DAYS) == last.div_ceil(DAYS)", "known"),
    ("баллов больше C", "input.rs", "done + points <= close.works", "done + points <= close.works + 1"),
    ("сбор у реестра", "input.rs", "                check(name != REGISTRY, Code::Reference)?;\n", "                check(!name.is_empty(), Code::Reference)?;\n"),
    # ошибки независимого читателя
    ("нет строки capture", "launch.rs", "capture skipped\\nprice {}", "price {}"),
    ("paid в порядке строк", "books.rs", "let paid: BTreeMap<_, _> = list", "let paid: Vec<_> = list"),
    ("годам нужен состав", "lib.rs", ".or(started.as_ref()", ".or(started.as_ref().filter(|r| !r.members.is_empty())"),
    ("accrued после state launch запрещён", "input.rs", '["state", "launch"] => (READY, REQUEST, STATE, Line::State(None))', '["state", "launch"] => (READY, REQUEST, EVENT, Line::State(None))'),
    ("class после receipt", "input.rs", "            LAUNCH,\n            CLASS,\n            CLASS,", "            LAUNCH,\n            RECEIPT,\n            CLASS,"),
    ("MAX раньше места", "input.rs", "    if !(from..=to).contains(stage) {", "    if *stage >= place::READY && f.numbers.iter().any(|n| *n > input.profile.max) {\n        return Err(Code::Range);\n    }\n    if !(from..=to).contains(stage) {"),
    ("один ключ в двух видах запрещён", "input.rs", "            let worker = matches!(line, Line::Worker(..));\n", "            let worker = matches!(line, Line::Worker(..));\n            check(!worker || close.validators.iter().all(|(known, _)| *known != key), Code::Repeat)?;\n"),
    ("исполнитель с 0 баллов", "input.rs", "points > 0 && (!worker", "(points > 0 || worker) && (!worker"),
    ("списание у реестра запрещено", "books.rs", "        take(&mut self.free, base + extra)?;\n", "        if committee == REGISTRY {\n            return Err(Code::State);\n        }\n        take(&mut self.free, base + extra)?;\n"),
    ("нулевая доля — none", "years.rs", "    if all == 0 {", "    if all == 0 || orders == 0 {"),
    ("сжечь ровно всё нельзя", "years.rs", "        .checked_sub(burn)\n", "        .checked_sub(burn)\n        .filter(|end| *end > 0 || burn == 0)\n"),
    ("burned без остатка", "input.rs", "rest <= supply", "rest < supply"),
    ("S с выпуском сверен до сжигания", "years.rs", "let end = (supply + issue(supply, year))", "let end = within(supply + issue(supply, year), profile.max)?"),
    ("MAX не действует на дроби", "input.rs", "Line::Profile(0 | 1, _)", "Line::Profile(0 | 1 | 5 | 6, _)"),
    ("переполнение у снятого ключа", "launch.rs", "        let mut sum = 0;\n", "        let mut sum = 0;\n        within(own.iter().sum(), profile.max)?;\n"),
    ("пул 0 отклонён", "input.rs", '"unit" | "max" | "batch" | "weight" => value > 0', '"unit" | "max" | "pool" | "batch" | "weight" => value > 0'),
    ("заявка 0 отклонена", "input.rs", "launch.stakes.push((key, amount, operator)),", "{\n            check(amount > 0, Code::Range)?;\n            launch.stakes.push((key, amount, operator));\n        }"),
    ("слово synced скрыто", "input.rs", '    "synced",\n', '    "synced?",\n'),
    ("сумма остатков больше MAX — OVERFLOW", "books.rs", "    books.check().map_err(first)?;\n", "    within(books.free + books.bound, profile.max).map_err(first)?;\n    books.check().map_err(first)?;\n"),
    ("quota launch берёт пул", "lib.rs", "supply(given).and_then(|s| years::quota(", "Ok(given.unwrap_or(profile.pool)).and_then(|s| years::quota("),
    ("названо слово вывода", "input.rs", '    "end",\n', '    "points",\n'),
    # второй круг читателя
    ("повтор synced отменяет запись", "input.rs", "            launch.synced.insert(key);\n", "            if !launch.synced.insert(key) {\n                launch.synced.remove(key);\n            }\n"),
    ("оператор из последней заявки", "launch.rs", "members.insert(*key, (*operator,", "members.insert(*key, (launch.stakes.iter().rfind(|s| s.0 == *key).map_or(*operator, |s| s.2),"),
    ("верное возражение предел не тратит", "launch.rs", "            proved.insert(receipt.key);\n", "            proved.insert(receipt.key);\n            *made -= 1;\n"),
    ("выборка в целую партию отклонена", "input.rs", "value > 0 && value <= profile.batch", "value > 0 && value < profile.batch"),
    ("сбор одной надбавки отклонён", "books.rs", "if fee == (0, 0) ||", "if fee.0 == 0 ||"),
    ("нулевое списание отклонено", "books.rs", "        take(&mut self.free, base + extra)?;\n", "        if base + extra == 0 {\n            return Err(Code::State);\n        }\n        take(&mut self.free, base + extra)?;\n"),
    ("весь остаток взять нельзя", "books.rs", "from.checked_sub(amount)", "from.checked_sub(amount).filter(|rest| *rest > 0 || amount == 0)"),
    ("имя в 32 знака отклонено", "input.rs", "(1..=32).contains(&text.len())", "(1..=31).contains(&text.len())"),
    ("заметка обрывает список закрытия", "input.rs", "if line.is_empty() || line.starts_with('#') {", "if line.is_empty() || line.starts_with('#') {\n        if *stage == place::CLOSE {\n            *stage = place::EVENT;\n        }"),
    ("REPEAT раньше RANGE у класса", "input.rs", "            check(points > 0, Code::Range)?;\n", "            check(launch.classes.iter().all(|(known, _)| *known != class), Code::Repeat)?;\n            check(points > 0, Code::Range)?;\n"),
    ("REFERENCE раньше RANGE у возражения", "input.rs", "            check(number > 0 && unit(&called), Code::Range)?;\n", "            check(by != key, Code::Reference)?;\n            check(number > 0 && unit(&called), Code::Range)?;\n"),
]


def test():
    r = subprocess.run("cargo test -q -p economy --lib", shell=True, capture_output=True, text=True)
    return r.returncode, re.findall(r"^    tests::(\w+)$", r.stdout, re.M), re.findall(r"^error.*", r.stderr, re.M)


def changed(pairs):
    """Меняет файлы, отдаёт прежние тексты."""
    before = {}
    for name, file, old, new in pairs:
        path = SOURCE / file
        text = path.read_text(encoding="utf8")
        before.setdefault(path, text)
        assert text.count(old) == 1, (name, text.count(old))
        path.write_text(text.replace(old, new), encoding="utf8")
    return before


def back(before):
    for path, text in before.items():
        path.write_text(text, encoding="utf8")


def loss():
    """Списание теряет единицу. Со сверкой — отказ с именем события, без неё программа отдаёт неверный ответ."""
    source = pathlib.Path("docs/d3/a14-t07.txt").read_bytes()
    for name, pairs in (("со сверкой", []), ("без сверки", [("сверка", "books.rs", CHECK, "if rest < u128::MAX {")])):
        before = changed([("потеря", "books.rs", *LOSS), *pairs])
        try:
            r = subprocess.run("cargo run -q -p economy --bin t07", shell=True, input=source, capture_output=True)
            print("потеря единицы,", name, "| код", r.returncode, "|", r.stdout.decode().splitlines()[-1])
        finally:
            back(before)


if __name__ == "__main__":
    assert test()[0] == 0, "без ошибок тесты обязаны пройти"
    caught = 0
    for one in M:
        before = changed([one])
        try:
            code, tests, errors = test()
        finally:
            back(before)
        caught += bool(code and tests)
        print("поймана" if code and tests else "НЕ СОБРАЛОСЬ" if code else "ПРОПУЩЕНА", "|", one[0], "|", ", ".join(sorted(tests)[:3]), *errors[:1])
    print(f"поймано {caught} из {len(M)}")
    loss()
