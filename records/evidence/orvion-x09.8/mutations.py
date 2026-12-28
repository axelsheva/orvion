"""Намеренные ошибки в журнале узла. Запуск из корня копии: python3 -B records/evidence/orvion-x09.8/mutations.py [слово из названия]

Без первой фиксации журнала при запуске тесты проходят: граница появляется только после удачной фиксации записей,
а стирание хвоста фиксирует ту же часть ещё раз. Шаг оставлен по ADR 0003, в список ошибок он не входит.
"""
import re, subprocess, sys

FILE = "crates/store/src/lib.rs"
SYNC_END = "        self.disk.sync(&end)?;\n        self.accept("
M = [
    # Запись группы
    ("граница раньше фиксации записей", SYNC_END, "        self.accept("),
    ("копию не фиксируют", "        self.disk.write(name, 0, &write(&self.boundary))?;\n        self.disk.sync(name)", "        self.disk.write(name, 0, &write(&self.boundary))"),
    ("ответ после одной копии", "        self.boundary = boundary;\n        for name in COPIES {", "        self.boundary = boundary;\n        for name in &COPIES[..1] {"),
    ("сначала копия B", "        self.boundary = boundary;\n        for name in COPIES {", "        self.boundary = boundary;\n        for name in [COPIES[1], COPIES[0]] {"),
    ("номер группы не растёт", "boundary.group.get() + 1)?;", "boundary.group.get())?;"),
    ("группа с середины блока", "(self.boundary.end_place.get() as usize).next_multiple_of(BLOCK)", "record_start(self.boundary.end_place.get() as usize)"),
    ("остаток блока не нули", "        bytes.resize(end.next_multiple_of(BLOCK), 0);", "        bytes.resize(end.next_multiple_of(BLOCK), 1);"),
    ("длина разорвана блоком", "    if BLOCK - at % BLOCK < 4 {", "    if BLOCK - at % BLOCK < 1 {"),
    ("длина ровно в конце блока", "    if BLOCK - at % BLOCK < 4 {", "    if BLOCK - at % BLOCK < 5 {"),
    ("хеш без прежней записи", "frame.expected_hash(&hash);\n", "frame.expected_hash(&[0; 32]);\n"),
    # Запуск
    ("хеш копии не проверяют", ".filter(|boundary| boundary.hash == boundary.expected_hash())", ""),
    ("принята любая разница", "a.group.get() == b.group.get() + 1", "a.group.get() > b.group.get()"),
    ("копия B новее", "a.journal == b.journal && a.group.get() == b.group.get() + 1", "a.journal == b.journal && a.group.get().abs_diff(b.group.get()) == 1"),
    ("разные журналы в копиях", "a.journal == b.journal && ", ""),
    ("чужой номер журнала", "number.is_some_and(|number| number != boundary.journal)", "number.is_some_and(|_| false)"),
    ("ошибка чтения — утрата", "(Err(error), _) | (_, Err(error)) => Err(Error::Disk(error)),", "(Err(_), _) | (_, Err(_)) => Err(Error::Lost(\"\")),"),
    ("не отданная копия и мусор — утрата", "(Err(error), _) | (_, Err(error)) => Err(Error::Disk(error)),", "(Err(error), Err(_)) => Err(Error::Disk(error)),\n        (Err(_), _) | (_, Err(_)) => Err(Error::Lost(\"\")),"),
    ("короткую часть принимают", "bytes.len() != self.size || end", "bytes.len() > self.size || end"),
    ("хеш записи не проверяют", "frame.hash != frame.expected_hash(&hash)\n                    || ", ""),
    ("номер записи не проверяют", "number.is_some_and(|number| frame.number.get() != number + 1)", "number.is_some_and(|_| false)"),
    ("не нули внутри принятого", "if !is_zero(&bytes[at..next])", "if false"),
    ("не нули после места конца", "at != end || !is_zero(&bytes[end..end.next_multiple_of(BLOCK)])", "at != end"),
    ("место конца не сверяют", "at != end || !is_zero(", "!is_zero("),
    ("последнюю запись не сверяют", "hash != boundary.last_hash || number.unwrap_or(0) != boundary.last.get()", "false"),
    ("длину части не сверяют", "bytes.len() != self.size || end > self.size", "end > self.size"),
    # Починка
    ("копии не переписывают", "        for name in order {\n", "        for name in &order[..0] {\n"),
    ("переписывают одну копию", "        for name in order {\n", "        for name in &order[..1] {\n"),
    ("починка с целой копии", "(_, Ok(Some(b))) => Ok((b, [first, second])),", "(_, Ok(Some(b))) => Ok((b, [second, first])),"),
    ("починка с целой копии A", "(Ok(Some(a)), _) => Ok((a, [second, first])),", "(Ok(Some(a)), _) => Ok((a, [first, second])),"),
    ("починка со старой копии", "+ 1 {\n                Ok((a, [first, second]))", "+ 1 {\n                Ok((a, [second, first]))"),
    ("копии не фиксируют при запуске", "                self.disk.sync(name)?;\n", ""),
    ("каталог не фиксируют при запуске", "        self.disk.sync_dir()?;\n        for name in order {", "        for name in order {"),
    ("новую копию не фиксируют в каталоге", "&write(&self.boundary))?;\n                self.disk.sync_dir()?;", "&write(&self.boundary))?;"),
    ("хвост остаётся", "        if tail < self.size {", "        if false {"),
    ("нули хвоста не фиксируют", ".write(&end, tail as u64, &vec![0; self.size - tail])?;\n            self.disk.sync(&end)?;", ".write(&end, tail as u64, &vec![0; self.size - tail])?;"),
    ("нули поверх принятого", "&vec![0; self.size - tail])?;", "&vec![0; self.size - tail])?;\n            self.disk.write(&end, tail.saturating_sub(BLOCK) as u64, &[0; BLOCK])?;"),
    ("поздние части остаются", "part| !needed.contains(&part)", "part| part < *needed.start()"),
    ("ранние части остаются", "part| !needed.contains(&part)", "part| part > *needed.end()"),
    ("недописанный снимок остаётся", "name == TEMPORARY || ", ""),
    # Новая часть, удаление, снимок
    ("каталог новой части не фиксируют", "&vec![0; self.size])?;\n        self.disk.sync_dir()?;\n", "&vec![0; self.size])?;\n"),
    ("хеш перед новой частью", "self.parts.push((part, self.boundary.last_hash));", "self.parts.push((part, self.boundary.before_first));"),
    ("удаление раньше границы", "        self.accept(self.boundary.clone())?;\n        self.clean()?;", "        self.boundary.first_file = Num::new(part)?;\n        self.clean()?;\n        self.accept(self.boundary.clone())?;"),
    ("снимок сразу под своим именем", "        self.disk.create(TEMPORARY, bytes)?;\n        self.disk.rename(TEMPORARY, &snapshot_name(height))?;", "        self.disk.create(&snapshot_name(height), bytes)?;"),
    ("пропажу снимка не называют", "ErrorKind::NotFound => Error::Lost(\"нет файла снимка\"),", ""),
    ("снимок без каталога", "&snapshot_name(height))?;\n        self.disk.sync_dir()?;", "&snapshot_name(height))?;"),
    ("удалён нужный снимок", "|other| other != height", "|other| other == height"),
    ("старые снимки остаются", "|other| other != height", "|_| false"),
    ("нет первой группы новой части", "        if first.end > 0 {", "        if false {"),
    ("группа больше части", "first.bytes.len() + layout.bytes.len() > self.size", "layout.bytes.len() > self.size"),
    ("пустая группа", "        if layout.end == 0 {", "        if false {"),
    ("журнал поверх файлов", "        if !disk.list()?.is_empty() {", "        if false {"),
]

for name, old, new in M:
    if not all(word in name for word in sys.argv[1:]):
        continue
    source = open(FILE, encoding="utf8").read()
    assert source.count(old) == 1, (name, source.count(old))
    open(FILE, "w", encoding="utf8").write(source.replace(old, new))
    try:
        result = subprocess.run("AWS_LC_SYS_USE_SYSTEM=0 cargo test -q --release -p store", shell=True, capture_output=True, text=True)
        output = result.stdout + result.stderr
        failed = sorted(set(re.findall(r"^    tests::(\w+)$", output, re.M)))
        verdict = "caught" if result.returncode and failed else "BUILD" if result.returncode else "MISSED"
        print(verdict, name, failed[:3], "" if failed else re.findall(r"^error.*", output, re.M)[:2], flush=True)
    finally:
        open(FILE, "w", encoding="utf8").write(source)
