"""Намеренные ошибки закрытия суток, залога и закрытия права: каждую обязаны поймать тесты пакета economy.
Запуск из корня копии: python3 -B records/evidence/orvion-6yc.50/mutations.py. Правит файлы и возвращает их.
Ниже: имя, файл, было, стало. Первые шесть названы в критерии AC-3.
"""
import pathlib, re, subprocess

SOURCE = pathlib.Path("crates/economy/src")

M = [
    # AC-3
    ("закрыты не все готовые сутки", "days.rs", "if ready != Some(closing.days) {", "if ready.is_none_or(|e| closing.days > e) {"),
    ("итог учтён дважды", "days.rs", '"recorded".into()', '{\n                            calendar.pending += burned;\n                            "recorded".into()\n                        }'),
    ("часы идут в простое", "bond.rs", "if self.running && !frozen {", "if self.running {"),
    ("новое назначение не сбросило часы", "bond.rs", "(self.clock, self.running) = (0, false);", "self.running = false;"),
    ("m не сверена с залогом", "bond.rs", "&& amount + limit == self.stake;", "&& amount <= self.stake;"),
    ("CLOSE при остатке больше базы", "right.rs", " || free > base", " || free > base + free"),
    # сутки
    ("итога не ждут 86400 с, а 86399", "days.rs", "self.time >= DAY * (d + 1)", "self.time + 1 >= DAY * (d + 1)"),
    ("итога ждут 86401 с", "days.rs", "self.time >= DAY * (d + 1)", "self.time > DAY * (d + 1)"),
    ("итога ждут вечно", "days.rs", "|| self.time >= DAY * (d + 1)", ""),
    ("итог за прошлые сутки годится", "days.rs", "c.recorded.1 >= d", "c.recorded.1 + 1 >= d"),
    ("новый комитет не освобождён", "days.rs", "DAY * d <= c.start", "DAY * d < c.start"),
    ("комитет после роспуска ждут", "days.rs", "c.gone || DAY", "DAY"),
    ("закрытие через границу года", "days.rs", ".min(year_end)", ""),
    ("конец суток на секунду раньше", "days.rs", "let ended = (self.time / DAY)", "let ended = ((self.time + 1) / DAY)"),
    ("список на высоту раньше", "days.rs", "height < at + calendar.wait", "height + 1 < at + calendar.wait"),
    ("список на высоту позже", "days.rs", "height < at + calendar.wait", "height <= at + calendar.wait"),
    ("приёмка не нужна", "days.rs", "if accepted {", "if accepted || points > 0 {"),
    ("в C только принятые", "days.rs", "works += points;", "works += points * u128::from(accepted);"),
    ("закрытие при заморозке", "days.rs", "if frozen {", "if frozen && ready.is_none() {"),
    ("закрытие не обязательно", "days.rs", "None if ready.is_some() && !frozen =>", "None if ready.is_some() && frozen =>"),
    ("восстановление не кончает заморозку", "days.rs", "calendar.frozen = false;\n        }\n        for list", "}\n        for list"),
    ("передача не кончает заморозку", "days.rs", "matches!(r, Record::Handover | Record::Cancel)", "matches!(r, Record::Cancel)"),
    ("заявленное не сверено", "days.rs", ".all(|claim| out.lines().any(|line| line == claim))", ".all(|claim| !claim.is_empty())"),
    ("сжигание итогов не обнулено", "days.rs", "(calendar.pending, calendar.own, calendar.day) = (0, 0, last + 1);", "(calendar.own, calendar.day) = (0, last + 1);"),
    ("сжигание реестра пропущено", "days.rs", "let burned = calendar.pending + calendar.own;", "let burned = calendar.pending;"),
    ("сжигание реестра не копят", "days.rs", "calendar.own += amount;", "calendar.own += 0;"),
    ("S года не обновлён", "days.rs", "self.calendar()?.year_supply = supply;", "self.calendar()?.year_supply = supply.min(0) + self.calendar()?.year_supply;"),
    ("номер с пропуском принят", "days.rs", "} else if number > next {", "} else if number > next + 9 {"),
    ("итог не обязателен", "days.rs", "None => !(new && ended > c.day),", "None => true,"),
    ("итог обязателен и второй раз", "days.rs", "None => !(new && ended > c.day),", "None => !new,"),
    ("сжигание итога не сверено", "days.rs", "report == (c.number + 1, ended, c.burned)", "(report.0, report.1) == (c.number + 1, ended)"),
    ("номер итога не сверен", "days.rs", "report == (c.number + 1, ended, c.burned)", "(report.1, report.2) == (ended, c.burned)"),
    ("сбор не открыт", "days.rs", "self.collect(committee)?;", "let _ = committee;"),
    ("роспуск с неотчитанным", "days.rs", "&& !c.gone && c.burned == 0;", "&& !c.gone;"),
    ("роспуск без записи реестра", "days.rs", "let good = good && c.recorded.0 == c.number;", ""),
    ("роспуск с открытым сбором", "days.rs", "let clean = !self.owes(from) && !self.open.contains_key(from);", "let clean = !self.owes(from);"),
    ("роспуск с начисленным", "days.rs", "let clean = !self.owes(from) && !self.open.contains_key(from);", "let clean = !self.open.contains_key(from);"),
    ("часы блока не растут", "days.rs", "block.height <= calendar.height || block.time <= calendar.time", "block.height <= calendar.height"),
    # залог
    ("срок на секунду короче", "bond.rs", "self.running && self.clock >= term", "self.running && self.clock + 1 >= term"),
    ("срок на секунду длиннее", "bond.rs", "self.running && self.clock >= term", "self.running && self.clock > term"),
    ("блок даёт больше 60 с", "bond.rs", "count * gap.min(STEP)", "count * gap"),
    ("минимум строже", "bond.rs", "|| stake < profile.minimum * profile.unit", "|| stake <= profile.minimum * profile.unit"),
    ("минимума нет", "bond.rs", "|| stake < profile.minimum * profile.unit", "|| stake == 0"),
    ("план берёт состояние после блока", "bond.rs", "let (phase, stake) = self.before;", "let (phase, stake) = (self.phase, self.stake);"),
    ("вывод в блоке запроса", "bond.rs", "self.block > self.request_block", "self.block >= self.request_block"),
    ("вывод при подготовленном внесении", "bond.rs", "&& self.prepared.is_empty()", ""),
    ("вывод при обвинении", "bond.rs", "&& !self.accused\n", ""),
    ("вывод без срока", "bond.rs", "&& served\n", ""),
    ("без назначений всё равно ждут", "bond.rs", "|| (!bond.verifier && !self.was_assigned)", ""),
    ("проверяющий без назначений не ждёт", "bond.rs", "(!bond.verifier && !self.was_assigned)", "!self.was_assigned"),
    ("прежний номер принят снова", "bond.rs", "if number <= self.requests {", "if number < self.requests {"),
    ("второй запрос при открытом", "bond.rs", "} else if self.open {", "} else if self.open && number == 0 {"),
    ("запрос с пропуском номера", "bond.rs", "number != self.requests + 1", "number > self.requests + 9"),
    ("назначенный не уходит", "bond.rs", "if bond.verifier || self.phase == Assigned {", "if bond.verifier {"),
    ("списано больше лимита", "bond.rs", "Some(limit) if base <= limit => {", "Some(limit) if base <= limit + 1 => {"),
    ("внесение изъятому растит залог", "bond.rs", "if self.phase == Seized {\n                        self.free", "if self.phase == None && self.stake > 0 {\n                        self.free"),
    ("внесение уходящему", "bond.rs", "if matches!(self.phase, None | Candidate | Assigned) {", "if matches!(self.phase, None | Candidate | Assigned | Leaving) {"),
    ("голос нарушителя не снят", "bond.rs", "self.assigned.remove(committee);\n                    }\n                    let word", "let _ = committee;\n                    }\n                    let word"),
    ("доказательство после срока", "bond.rs", 'if self.passed(bond.term) {\n                    "late"\n                } else if self.phase == None {\n                    "impossible"\n                } else {', 'if self.phase == None {\n                    "impossible"\n                } else {'),
    ("ложный вердикт вверх", "bond.rs", "self.stake / 10;", "self.stake.div_ceil(10);"),
    ("часы не пущены после назначения", "bond.rs", "self.start_clock();\n                        self.phase", "self.phase"),
    ("изъятие оставляет вывод", "bond.rs", "self.phase = Phase::Seized;\n        self.exit = None;", "self.phase = Phase::Seized;"),
    # закрытие права
    ("открытая X не мешает", "right.rs", "!open.is_empty() || ", ""),
    ("залог не мешает", "right.rs", "|| right.stake > 0 ", ""),
    ("связанное не мешает", "right.rs", "|| right.bound > 0 ", ""),
    ("остаток равный базе мешает", "right.rs", "free > base", "free >= base && free > 0"),
    ("Priority принят", "right.rs", "Line::Shut(_, true) =>", "Line::Shut(base, true) if base == 0 =>"),
    ("служебное закрывают", "right.rs", "if right.kind != Kind::User =>", "if right.kind == Kind::Purse =>"),
    ("закрытое принимает", "right.rs", "Line::Receive(_) if closed || right.kind == Kind::Purse =>", "Line::Receive(_) if right.kind == Kind::Purse =>"),
    ("закрытое платит", "right.rs", "if closed || amount > free", "if amount > free"),
    ("кошелёк принимает зачисление", "right.rs", "closed || right.kind == Kind::Purse =>", "closed =>"),
    ("служебное не принимает зачисление", "right.rs", "closed || right.kind == Kind::Purse =>", "closed || right.kind != Kind::User =>"),
    ("кошелёк закрывают", "right.rs", "if right.kind != Kind::User =>", "if right.kind == Kind::Service =>"),
    # найдено независимым читателем
    ("прошедший срок не считает блок calendar", "input.rs", "first: (calendar.time >= deadline).then_some(calendar.height),", "first: None,"),
    ("выплата при открытом обвинении", "bond.rs", "if fee <= limit && !self.accused =>", "if fee <= limit =>"),
    ("поздний вердикт записан", "bond.rs", "if bond.verifier && self.passed(bond.term) {", "if bond.verifier && self.passed(bond.term) && self.stake == 0 {"),
    ("изъятое больше max", "bond.rs", ".and_then(|answer| within(right.seized, profile.max).map(|_| answer))", ""),
    ("итог за сутки раньше прошлых", "days.rs", "new && ended >= c.day && report", "new && report"),
    ("C больше max принят", "books.rs", "within(close.works, profile.max)?;", ""),
]


def test():
    r = subprocess.run("cargo test -q -p economy --lib --locked -j 2", shell=True, capture_output=True, text=True)
    return r.returncode, re.findall(r"^    tests::(?:terms::)?(\w+)$", r.stdout, re.M)


if __name__ == "__main__":
    assert test()[0] == 0, "без ошибок тесты обязаны пройти"
    caught = 0
    for name, file, old, new in M:
        path = SOURCE / file
        text = path.read_text(encoding="utf8")
        assert text.count(old) == 1, (name, text.count(old))
        path.write_text(text.replace(old, new), encoding="utf8")
        try:
            code, tests = test()
        finally:
            path.write_text(text, encoding="utf8")
        caught += bool(code and tests)
        print("поймана" if code and tests else "НЕ СОБРАЛОСЬ" if code else "ПРОПУЩЕНА", "|", name, "|", ", ".join(sorted(tests)[:3]), flush=True)
    print(f"поймано {caught} из {len(M)}")
