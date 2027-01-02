"""Намеренные ошибки пакета `node` и новых частей `format`: каждую должен поймать хотя бы один их тест.

Запуск: python3 records/evidence/orvion-x09.25/mutate.py <пустая папка для копий>
Тесты ждут запись на диск: на занятом диске прогон идёт в разы дольше. TMPDIR и папку для копий лучше дать на свободном.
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
    one("сон не отменяет проверку", CLOCK, "now.slept <= before.slept + BLUR", "true"),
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
    one("поздний ответ берут", SOURCES, "now.count.saturating_sub(sent.count) >= REPLY || ", ""),
    one("ответ до сна берут", SOURCES, " || !is_awake(sent, now) {", " {"),
    one("ответ на другой вопрос", SOURCES, "if message.question != *question {", "if false {"),
    one("ответ другой сети", SOURCES, "if message.genesis_id != network.trusted().genesis_id {", "if false {"),
    one("подпись источника не проверяют", SOURCES, "if !signed(Purpose::Source,", "if false && !signed(Purpose::Source,"),
    one("ответ не к вопросу", SOURCES, "if !fits(question, &message.answer) {", "if false {"),
    one("число годится снова", SOURCES, "        self.asked.remove(&message.nonce);\n", ""),
    one("время считают от ответа", SOURCES, "saturating_sub(sent.count);\n                let error", "saturating_sub(now.count);\n                let error"),
    one("отставшего спрашивают о новом", SOURCES, "numbers.range(..=*last)", "numbers.range(..)"),
    one("отставшего не спрашивают", SOURCES, "wanted.push((*who, *number));", "let _ = who;"),
    one("две верные точки — не спор", SOURCES, "return Judgement::Conflict(one.clone(), two.clone());", "let _ = (one, two);"),
    one("разобранная пара — снова спор", SOURCES, "\n                    && !settled(*number, first, second)", ""),
    one("точка под чужим ID", SOURCES, "Some(Answer::Valid(point)) if point.known().id == *id =>", "Some(Answer::Valid(point)) =>"),
    one("точка под чужим номером", SOURCES, "(point.known().number == number).then_some(point)", "Some(point)"),
    one("хватает одного источника", SOURCES, ".len() >= 2;", ".len() >= 1;"),
    one("один оператор создаёт спор", SOURCES, "\n                    && independent(by_first.union(&by_second).copied())", "\n                    && by_first.len() + by_second.len() > 0"),
    one("спор двух операторов не видят", SOURCES, "independent(by_first.union(&by_second).copied())", "independent(by_first.intersection(&by_second).copied())"),
    one("об отсутствующей точке спрашивают снова", SOURCES, "!self.absent.contains(&(*who, *number))\n                    && ", ""),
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
    one("проигравшую точку оставляют", TRUST, "PairPlace::Point(at) => number >= at.number.get(),", "PairPlace::Point(_) => false,"),
    one("спор точек выше своей отменяет сверку", TRUST, "PairPlace::Point(at) => number >= at.number.get(),", "PairPlace::Point(_) => true,"),
    one("своя точка с номером спора остаётся", TRUST, "PairPlace::Point(at) => number >= at.number.get(),", "PairPlace::Point(at) => number > at.number.get(),"),
    one("проигравшую высоту оставляют", TRUST, "*registry && height >= at.height.get(),", "*registry && false && height >= at.height.get(),"),
    one("своя точка ниже спора теряется", TRUST, "*registry && height >= at.height.get(),", "*registry && height > 0,"),
    one("точка на высоте спора остаётся", TRUST, "*registry && height >= at.height.get(),", "*registry && height > at.height.get(),"),
    one("спор другого комитета отменяет точку", TRUST, "PairPlace::Height(at) => at.committee == *registry && height", "PairPlace::Height(at) => height"),
    one("забывают новые пары", TRUST, "closed.drain(..closed.len().saturating_sub(PAIRS));", "closed.truncate(PAIRS);"),
    one("сохранённой точки нет — верят", TRUST, "return Ok((self, Accepted::Not(NotAccepted::NoOwn { number })));", "return Ok((self, Accepted::Checked));"),
    one("расхождение внизу не останавливает", TRUST, "if mine != id {", "if false {"),
    one("сверку под старой точкой забывают", TRUST, "                    _ => Accepted::Unchecked,\n", "                    _ => Accepted::Checked,\n"),
    one("отсчёт молодеет от старой точки", TRUST, "Time::new(since.max(state.since.get()))?", "Time::new(since)?"),
    one("прежнюю точку не помнят", TRUST, "        if let Some(own) = own {\n            link.push(", "        if let Some(own) = own.filter(|own| own.number == 0) {\n            link.push("),
    one("прежнюю точку заменяют новой", TRUST, "        if let Some(own) = own {\n            link.push(", "        if let Some(own) = own {\n            link.clear();\n            link.push("),
    one("вторую прежнюю точку не помнят", TRUST, "        if let Some(own) = own {\n            link.push(", "        if let Some(own) = own.filter(|_| link.is_empty()) {\n            link.push("),
    one("спор отменяет и незаконченную сверку", TRUST, "link.retain(|link| is_won || !is_lost(link.number.get(), link.height.get()));\n", "link.clear();\n"),
    one("проигравшую прежнюю точку сверяют", TRUST, "link.retain(|link| is_won || !is_lost(link.number.get(), link.height.get()));\n", ""),
    one("с прежней точкой ниже спора не сравнивают", TRUST, "let last = last.or(link.last()", "let last = last.or(None::<&Target>"),
    one("сошедшуюся сверку не снимают", TRUST, "            link.retain(|link| link.number.get() < number);\n", ""),
    one("сошлась одна прежняя — сняты все", TRUST, "            link.retain(|link| link.number.get() < number);\n", "            link.clear();\n"),
    one("сошедшуюся прежнюю точку сверяют снова", TRUST, "            link.retain(|link| link.number.get() < number);\n", "            link.retain(|link| link.number.get() <= number);\n"),
    one("остановка теряет сверку", TRUST, "                state.link = List::new(link)?;\n                return Ok((self.commit(state)?, Accepted::Stopped));", "                state.link = List::new(Vec::new())?;\n                return Ok((self.commit(state)?, Accepted::Stopped));"),
    one("отсчёт внешней точки не берут", TRUST, "        state.since = Time::new(since)?;\n", ""),
    one("расхождение ряда не останавливает", TRUST, "    if id == target.block {", "    if true {"),
    one("ряд длиннее нужного", TRUST, "if number > target.number.get() {", "if number >= target.number.get() {"),
    one("звено с чужим ID", TRUST, "block_id(&proof.confirmation.source.header) == id\n            &&", "true &&"),
    one("звено с чужим номером", TRUST, "            && content(&proof).0 == number\n", ""),
    one("запись звена не сверяют", TRUST, "\n            && bound(&proof, &self.network).is_ok();", ";"),
    one("итог сверки не пишут", TRUST, "if linked != Linked::More || is_new || state.link != self.state.link {", "if is_new || (linked == Linked::More && state.link != self.state.link) {"),
    one("пройденную прежнюю точку не снимают", TRUST, "if linked != Linked::More || is_new || state.link != self.state.link {", "if linked != Linked::More || is_new {"),
    one("первая сошедшаяся точка кончает ряд", TRUST, "            _ => Linked::More,\n        });", "            _ => Linked::Checked,\n        });"),
    one("выбор ветки вместо достигнутой высоты", TRUST, "reached.is_some_and(|reached| reached >= wanted)", "false"),
    one("точка ниже спора закрывает его", TRUST, "reached.is_some_and(|reached| reached >= wanted)", "true"),
    one("выбор третьего блока", TRUST, "choices.filter(|(_, block)| sides.contains(block)).collect()", "choices.filter(|(_, block)| sides.contains(block) || true).collect()"),
    one("выбор одного источника", TRUST, "if !independent(choices.iter()", "if false && !independent(choices.iter()"),
    one("источники выбрали разное", TRUST, "\n                || choices.iter().any(|(_, other)| other != branch)", ""),
    one("следующая точка не по номеру", TRUST, "if known.number != own.number + 1 ||", "if"),
    one("следующая точка не по ссылке", TRUST, " || point.before() != own.id", ""),
    one("следующая точка не выше", TRUST, " || known.height <= own.height", ""),
    one("отсчёт следующей точки раньше", TRUST, "Time::new(known.time.max(state.since.get()))?", "Time::new(known.time)?"),
    one("ряд назад начат заново", TRUST, "trust.next = trust.next.or(Some(next(&point)));", "trust.next = Some(next(&point));"),
    one("источники о разных номерах", TRUST, "if one.number != two.number {", "if false {"),
    one("после спора своей точки хватает", TRUST, "                open.push(pair);", "                let _ = pair;"),
    one("открытый спор повторяют", TRUST, "if !open.contains(&pair) {", "if true {"),
    one("открытая пара снова останавливает", TRUST, "pairs.chain(self.state.closed.as_slice()).any(", "pairs.take(0).chain(self.state.closed.as_slice()).any("),
    # Верный блок по принятой точке.
    one("верную точку по её номеру не узнают", TRUST, "PairPlace::Point(at) if at.number.get() == known.number => known.id,", "PairPlace::Point(at) if false && at.number.get() == known.number => known.id,"),
    one("верную прежнюю точку не узнают", TRUST, "PairPlace::Point(at) if at.number.get() == before.0 => before.1,", "PairPlace::Point(at) if false && at.number.get() == before.0 => before.1,"),
    one("верный блок на высоте точки не узнают", TRUST, "at.committee == *registry && at.height.get() == known.height =>", "false && at.committee == *registry && at.height.get() == known.height =>"),
    one("высота точки реестра — верный блок и у других", TRUST, "if at.committee == *registry && at.height.get() == known.height =>", "if at.height.get() == known.height =>"),
    one("верный блок проигравшей точки помнят", TRUST, "if had_own && own.is_none() {", "if false {"),
    one("верные блоки забывают и без проигрыша", TRUST, "if had_own && own.is_none() {", "if had_own {"),
    one("спорная точка закрывает прежние споры", TRUST, "if accepted != Accepted::Stopped {", "if true {"),
    one("внешняя точка не говорит о верном блоке", TRUST, "            learn(state, &self.network.trusted().committee, point)?;\n", "            let _ = point;\n"),
    one("своя точка проигрывает сама себе", TRUST, "own = own.filter(|own| is_won || ", "own = own.filter(|own| "),
    one("после выигранного спора ряд не начат", TRUST, "trust.next = trust.own.as_ref().map(next);", ""),
    one("ряд нашёл расхождение, верные блоки помнят", TRUST, "    forget(state, |_| true)?;\n    Ok(", "    Ok("),
    one("ряд начат заново и без спора", TRUST, "if has_ended {", "if true {"),
    one("выигранный спор отменяет сверку", TRUST, "link.retain(|link| is_won || ", "link.retain(|link| "),
    one("выбор веток второй раз не берут", TRUST, "let Some(truth) = chosen.and_then(|pair| pair.truth) else {", "let Some(truth) = chosen.and_then(|pair| pair.truth.filter(|_| false)) else {"),
    one("выбор не исправляют", TRUST, "let Some(truth) = chosen.and_then(|pair| pair.truth) else {", "let Some(truth) = chosen.and_then(|pair| pair.truth.filter(|_| closed[at].truth.is_none())) else {"),
    one("выбор в открытом споре сильнее реестра", TRUST, "closed.push(with_truth(&pair, None)?);", "closed.push(pair);"),
    one("выбор исправляет один спор места", TRUST, "closed.iter_mut().filter(|pair| pair.place == place)", "closed.iter_mut().skip(at).take(1)"),
    one("выбор исправляет споры других мест", TRUST, "closed.iter_mut().filter(|pair| pair.place == place)", "closed.iter_mut()"),
    one("выбор меняет известный верный блок", TRUST, "(self.own().number, self.own().height),", "(number, height),"),
    one("следующую точку берут и на спорном месте", TRUST, "        if self.admits_point(&point) != Admission::Yes {", "        if false {"),
    one("неизвестную точку берут как свою", TRUST, "        if self.admits_point(&point) != Admission::Yes {", "        if self.admits_point(&point) == Admission::No {"),
    one("номер следующей точки не сверяют", TRUST, "any(|truth| truth != known.id)", "any(|_| false)"),
    one("точка на месте открытого спора годится", TRUST, "let pairs = pairs.chain(self.state.closed.as_slice());", "let pairs = pairs.take(0).chain(self.state.closed.as_slice());"),
    one("неизвестный номер следующей точки пропускают", TRUST, "any(|truth| truth.is_none())", "any(|_| false)"),
    one("высоту следующей точки не сверяют", TRUST, "        self.admits(&self.network.trusted().committee, known.height, &known.id)\n", "        Admission::Yes\n"),
    one("точку сверяют со спором другого номера", TRUST, "if at.number.get() == known.number => Some(pair.truth),", "if at.number.get() > 0 => Some(pair.truth),"),
    one("выбор точки сильнее принятой", TRUST, "(old.number + 1..=number).contains(&at.number.get())", "false && (old.number + 1..=number).contains(&at.number.get())"),
    one("забывают и номер своей точки", TRUST, "(old.number + 1..=number).contains(&at.number.get())", "(old.number..=number).contains(&at.number.get())"),
    one("забывают номера выше принятой точки", TRUST, "(old.number + 1..=number).contains(&at.number.get())", "at.number.get() > old.number"),
    one("выбор высоты сильнее принятой точки", TRUST, "(old.height + 1..=height).contains(&at.height.get())", "false && (old.height + 1..=height).contains(&at.height.get())"),
    one("забывают и высоту своей точки", TRUST, "(old.height + 1..=height).contains(&at.height.get())", "(old.height..=height).contains(&at.height.get())"),
    one("забывают высоты выше принятой точки", TRUST, "(old.height + 1..=height).contains(&at.height.get())", "at.height.get() > old.height"),
    one("принятая точка реестра забывает чужие высоты", TRUST, "at.committee == *registry && (old.height", "(old.height"),
    one("верную точку из ряда не пишут", TRUST, "if linked != Linked::More || is_new || state.link != self.state.link {", "if linked != Linked::More || state.link != self.state.link {"),
    one("ряд до спора точек не ведут", TRUST, "(!self.state.link.as_slice().is_empty() || closed.iter().any(is_unknown)).then_some(number)", "(!self.state.link.as_slice().is_empty()).then_some(number)"),
    one("ряд ведут и к номеру выше своей точки", TRUST, "if at.number.get() <= number)\n                && pair", "if at.number.get() > 0)\n                && pair"),
    one("ряд ведут и к известной точке", TRUST, "if at.number.get() <= number)\n                && pair.truth.is_none()", "if at.number.get() <= number)"),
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
    one("разобранный спор снова останавливает", TRUST, "            .any(|pair| is_of(pair, &own) && is_of(pair, &id))", "            .any(|pair| false && is_of(pair, &own))"),
    one("разобран другой спор этой высоты", TRUST, "is_of(pair, &own) && is_of(pair, &id))", "is_of(pair, &own) || is_of(pair, &id))"),
    one("отвергнутая ветка останавливает", TRUST, "Some(_) => return Conflict::Old,", "Some(_) => {}"),
    one("неизвестный верный блок не спросят", TRUST, "None => return Conflict::OwnHistory,", "None => {}"),
    one("чужой заголовок в ветке", TRUST, "if block_id(header) == id && header.place.height.get() == height =>", "if header.place.height.get() == height =>"),
    one("своя точка не опора ветки", TRUST, "if height == 0 || is_point ||", "if height == 0 ||"),
    one("свой блок не опора ветки", TRUST, " || place == Some(Kept::Own) || !goes_on", " || !goes_on"),
    one("архив не знают", TRUST, "if place == Some(Kept::Lost) {", "if false {"),
    one("ветку разобранной точки не проходят", TRUST, "                PairPlace::Point(_) => true,\n", "                PairPlace::Point(_) => false,\n"),
    one("ветку проходят всегда", TRUST, " || !goes_on(height) {", " {"),
    one("точка реестра — опора другого комитета", TRUST, "let is_point = is_registry && own.id == id;", "let is_point = own.id == id;"),
    one("нехватку заголовков не видят", TRUST, "_ => return Conflict::Headers,", "_ => return Conflict::Stopped,"),
    one("разобранные точки не помнят", TRUST, "matches!(&pair.place, PairPlace::Point(at) if at.number.get() == number)", "false"),
    one("разобран любой номер", TRUST, "PairPlace::Point(at) if at.number.get() == number)", "PairPlace::Point(_) if number > 0)"),
    one("разобрана пара с одной точкой", TRUST, "\n                && is_of(pair, second)", "\n                && second != first"),
    one("отвергнутый блок берут", TRUST, "Some(truth) if is_here && truth != *id => return Admission::No,", "Some(truth) if false && is_here && truth != *id => return Admission::No,"),
    one("неизвестную высоту берут", TRUST, "None if is_above => answer = Admission::Unknown,", "None if false && is_above => answer = Admission::Unknown,"),
    one("блок открытого спора берут", TRUST, "for pair in open.chain(", "for pair in open.take(0).chain("),
    one("отвергнутую точку берут", TRUST, "PairPlace::Point(_) => (is_of(pair, id), is_of(pair, id)),", "PairPlace::Point(_) => (false, false),"),
    one("спор точек закрывает все блоки", TRUST, "PairPlace::Point(_) => (is_of(pair, id), is_of(pair, id)),", "PairPlace::Point(_) => (true, true),"),
    one("неизвестное закрывает и то, что ниже", TRUST, "at.height.get() <= height),", "at.height.get() > 0),"),
    # Верный блок по ссылкам.
    one("опору реестра даёт вызывающий", TRUST, "Some(anchor) if !is_registry => anchor,", "Some(anchor) => anchor,"),
    one("ряд назад рвётся", TRUST, "if block_id(header) != wanted || place", "if place"),
    one("ряд другого комитета", TRUST, " || place.committee != *committee || found", " || found"),
    one("лишний заголовок после найденного", TRUST, " || found.is_some() {", " {"),
    one("верный блок чужой высоты", TRUST, "if place.height == height {", "if place.height >= height {"),
    one("верный блок — и другим высотам", TRUST, "if at.committee == *committee && at.height == height);", "if at.committee == *committee);"),
    one("верный блок — и другим комитетам", TRUST, "if at.committee == *committee && at.height == height);", "if at.height == height);"),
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
