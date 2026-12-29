"""Намеренные ошибки чтения сети и реестра: каждую обязаны поймать тесты пакета format.
Запуск из корня копии: python3 -B records/evidence/orvion-x09.13/mutations.py. Правит файлы и возвращает их.
Прогон одной ошибки — программа ядра, records/evidence/orvion-x09.6/mutations.py. Ниже: имя, файл, было, стало.
"""
import pathlib, re, sys

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[1] / "orvion-x09.6"))
from mutations import run

M = [
    # куски
    ("предел К3 как у К1", "net.rs", "Self::Client => 262_144", "Self::Client => 1_048_576"),
    ("предел на байт больше", "net.rs", "(1..=self.limit()).contains(&length)", "(1..=self.limit() + 1).contains(&length)"),
    ("всего 0 принято", "net.rs", "(1..=self.limit()).contains(&length)", "(0..=self.limit()).contains(&length)"),
    ("всего не сверяют с пределом", "net.rs", "                class.holds(total)?;\n", ""),
    ("память берут по заголовку", "net.rs", "            data: Vec::new(),\n        });", "            data: Vec::with_capacity(total),\n        });"),
    ("короткий кусок в середине", "net.rs", "link(length == PIECE.min(total - had))?", "link(length <= PIECE.min(total - had))?"),
    ("начало и продолжение не сверяют", "net.rs", "order((spot == Spot::Start) == open.is_none())?;", ""),
    ("классы в одном буфере", "net.rs", "&mut self.0[class as usize]", "&mut self.0[class as usize / 2]"),
    ("конец потока внутри сообщения принят", "net.rs", "rest.is_empty() && self.0.iter().all(Option::is_none)", "rest.is_empty()"),
    ("хвост потока принят", "net.rs", "rest.is_empty() && self.0.iter().all(Option::is_none)", "self.0.iter().all(Option::is_none)"),
    ("кусок на байт длиннее", "net.rs", "PIECE: usize = 16_376", "PIECE: usize = 16_377"),
    # конверт и методы
    ("длину сообщения не сверяют", "net.rs", "if bytes.len() > class.limit() {", "if bytes.len() > class.limit() + 1 {"),
    ("класс метода не сверяют", "net.rs", "link(is_allowed && (reply", "link((is_allowed || !is_allowed) && (reply"),
    ("ответ на не сверяют", "net.rs", "reply == Reply::May || is_reply", "reply != Reply::May || is_reply"),
    ("лишний класс у метода", "net.rs", '"PENDING", K2 | K3, Must', '"PENDING", K2 | K3 | K4, Must'),
    ("итог обязан быть ответом", "net.rs", '"итог", K2, May', '"итог", K2, Must'),
    ("лишние байты после тела", "net.rs", "if !input.rest().is_empty() {", "if input.rest().len() > 1 {"),
    ("голос и готовность: коды", "net.rs", "17 Ready(Box<IndexedReady>)", "19 Ready(Box<IndexedReady>)"),
    ("новое сообщение без предела", "net.rs", "        class.holds(message.write().len())?;\n", ""),
    ("пустые данные пересылки", "net.rs", "        if length == 0 {\n            return Err(Refusal::Limit);\n        }\n", ""),
    # правила тел
    ("пары версий без порядка", "net.rs", "order(self.as_slice().is_sorted_by(|a, b| key(a) < key(b)))", "order(self.as_slice().is_sorted_by(|a, b| key(a) <= key(b)))"),
    ("повтор адреса", "net.rs", "order((1..all.len()).all(|at| !all[..at].contains(&all[at])))", "order((1..all.len()).all(|at| all[at - 1] != all[at] || at > 1))"),
    ("предголоса вместо сертификата", "net.rs", "        certified(&self.quorum)\n", "        Ok(())\n"),
    ("STALE_MAP с другим ключом", "net.rs", "link(matches!(self.proof.end(), End::Map(Tail::Value(_))))", "link(matches!(self.proof.end(), End::Map(_)))"),
    ("пара предложений в другом порядке", "net.rs", "place(a) == place(b) && write(&a.message) < write(&b.message))\n    }\n}\n\nimpl Rule for TwoVotes", "place(a) == place(b) && write(&a.message) != write(&b.message))\n    }\n}\n\nimpl Rule for TwoVotes"),
    ("пара предложений разных раундов", "net.rs", "(p.index, p.message.place.clone(), p.message.round)", "(p.index, p.message.place.clone())"),
    ("пара голосов разных видов", "net.rs", "                v.message.kind,\n", ""),
    ("пара голосов разных авторов", "net.rs", "                v.index,\n                v.message.kind", "                v.message.kind"),
    ("итог и привязка о разных X", "net.rs", " if a.op_id == b.binding.op_id", ""),
    ("BIND вместо свидетельства", "net.rs", "TestimonyProof: Prepare | Refuse;", "TestimonyProof: Prepare | Refuse | Bind;"),
    ("ответ клиенту без READ", "net.rs", "AnswerProof: Bind | Link | Deny | Read;", "AnswerProof: Bind | Link | Deny;"),
    ("порт 0", "net.rs", "Port = Num<2, 1, 65_535>", "Port = Num<2, 0, 65_535>"),
    ("предел класса 0 в приветствии", "net.rs", "SizeLimit = Num<4, 1,", "SizeLimit = Num<4, 0,"),
    ("поля «свои» и «чужие»", "net.rs", '"свои" sent: Pairs,\n        "чужие" received: Pairs,', '"свои" received: Pairs,\n        "чужие" sent: Pairs,'),
    ("последняя точка и время", "net.rs", '1 Latest(Nothing) "последняя точка",\n        2 Checkpoint(CheckpointNumber) "точка",\n        3 Time(Nothing) "время",\n        4 Halted', '1 Latest(Nothing) "последняя точка",\n        2 Checkpoint(CheckpointNumber) "точка",\n        3 Halted(Nothing) "время",\n        4 Time'),
    # реестр и genesis
    ("повтор ключа голоса", "registry.rs", "        order(unique(all().map(|v| &v.vote_key)))?;\n", ""),
    ("повтор ключа узла", "registry.rs", "        order(unique(all().flat_map(|v| v.node_keys.as_slice())))?;\n", ""),
    ("сумма весов", "registry.rs", "        sum(all().map(|v| v.weight))\n", "        Ok(())\n"),
    ("пустая строка карты", "registry.rs", "link(self.start < self.end)", "link(self.start <= self.end)"),
    ("карта не с начала", "registry.rs", "rows.first().is_some_and(|row| row.start == [0; 33])\n                && ", ""),
    ("карта не до конца", "registry.rs", "rows.last().is_some_and(|row| row.end == [0xff; 33])\n                && ", ""),
    ("пробел в карте", "registry.rs", "pair[0].end == pair[1].start", "pair[0].end <= pair[1].start"),
    ("перекрытие в карте", "registry.rs", "pair[0].end == pair[1].start", "pair[0].end >= pair[1].start"),
    ("порядок комитетов", "registry.rs", "name(a) < name(b)", "name(a) <= name(b)"),
    ("порядок прав", "registry.rs", "a.right < b.right", "a.right <= b.right"),
    ("сумма остатков", "registry.rs", "        sum(self.as_slice().iter().map(|grant| grant.amount))\n", "        Ok(())\n"),
    ("порядок планов", "registry.rs", "key(a) < key(b)", "key(a) <= key(b)"),
    ("реестра нет среди комитетов", "registry.rs", "        link(known.contains(&self.registry))?;\n", ""),
    ("реестр в карте", "registry.rs", "row.committee != self.registry && known", "known"),
    ("чужой комитет в карте", "registry.rs", "row.committee != self.registry && known.contains(&row.committee)", "row.committee != self.registry"),
    ("метка переноса не новая", "registry.rs", "link(moves.all(|plan| known.insert(&plan.committee)))?;", "moves.for_each(|plan| {\n            known.insert(&plan.committee);\n        });"),
    ("план неизвестного комитета", "registry.rs", "        link(plans().all(|plan| known.contains(&plan.committee)))?;\n", ""),
    ("genesis длиннее предела собран", "registry.rs", "if write(self).len() <= GENESIS_MAX {", "if write(self).len() <= GENESIS_MAX + 1 {"),
    ("genesis длиннее предела прочитан", "lib.rs", "    if bytes.len() > T::MAX {\n        return Err(Refusal::Limit);\n    }\n", ""),
    ("перенос в записи PLAN", "registry.rs", '        "вид" kind: ChangeKind,\n', '        "вид" kind: PlanKind,\n'),
    ("номер и высота READY", "registry.rs", '"номер" number: Positive,\n        "h" height: Positive,\n        "блок"', '"номер" height: Positive,\n        "h" number: Positive,\n        "блок"'),
    ("план и закрытие HANDOVER", "registry.rs", '"план" plan: Ground,\n        "закрытие" closing: Ground,', '"план" closing: Ground,\n        "закрытие" plan: Ground,'),
    # хеши, подписи, ключи
    ("назначение genesis ID", "registry.rs", "hash(0x01, &write(genesis))", "hash(0x02, &write(genesis))"),
    ("назначение ID узла", "registry.rs", "hash(0x04, &bytes)", "hash(0x05, &bytes)"),
    ("ID узла без алгоритма", "registry.rs", "let mut bytes = write(&Algorithm);", "let mut bytes = Vec::new();"),
    ("комитет готовности из заголовка", "registry.rs", "                committee: self.ready.committee.clone(),\n", ""),
    ("высота готовности из заголовка", "registry.rs", "                height: self.ready.height,\n", ""),
    ("назначение адреса", "proof.rs", "Address = 0x86", "Address = 0x89"),
    ("назначение ответа источника", "proof.rs", "Source = 0x87", "Source = 0x89"),
    ("назначение чтения", "proof.rs", "Slice = 0x88", "Slice = 0x89"),
    ("ключ карты со значением реестра", "root.rs", "    Registry(RegistryValue): Registry;\n    Map(MapValue): Map;", "    Registry(RegistryValue): Registry | Map;\n    Map(MapValue): Map;"),
    ("код ключа плана", "root.rs", '17 Plan(OfCommittee) "план"', '20 Plan(OfCommittee) "план"'),
    ("код входа готовности", "block.rs", "16 Ready(Box<ReadyEntry>)", "17 Ready(Box<ReadyEntry>)"),
    ("код записи POINT", "record.rs", '17 Checkpoint(Box<Checkpoint>) "POINT"', '20 Checkpoint(Box<Checkpoint>) "POINT"'),
    # найдены независимым читателем: раньше их не ловил ни один тест
    ("номер плана 0", "registry.rs", '"номер" number: Positive,\n        "состояние"', '"номер" number: Number,\n        "состояние"'),
    ("высота плана 0", "registry.rs", 'state: PlanState,\n        "высота" height: Positive', 'state: PlanState,\n        "высота" height: Number'),
    ("точка назад 0", "net.rs", 'CheckpointRequest { "номер" number: Positive, }', 'CheckpointRequest { "номер" number: Number, }'),
    ("снимок: хеш раньше h", "registry.rs", '        "h" height: Positive,\n        "хеш" hash: Hash,\n', '        "хеш" hash: Hash,\n        "h" height: Positive,\n'),
    ("высота снимка 0", "registry.rs", '"h" height: Positive,\n        "хеш"', '"h" height: Number,\n        "хеш"'),
    ("заморозка 0", "registry.rs", "freeze: Option<Positive>", "freeze: Option<Number>"),
    ("ответ на 0 прочитан как нет", "net.rs", "Option::<Positive>::get(&mut input)?);", "Option::<Number>::get(&mut input)?.and_then(|n| Positive::new(n.get()).ok()));"),
    ("свидетельство без REFUSE", "net.rs", "TestimonyProof: Prepare | Refuse;", "TestimonyProof: Prepare;"),
    ("ответ клиенту только READ", "net.rs", "AnswerProof: Bind | Link | Deny | Read;", "AnswerProof: Read;"),
    ("PREPARE в ответе клиенту", "net.rs", "AnswerProof: Bind | Link | Deny | Read;", "AnswerProof: Bind | Link | Deny | Read | Prepare;"),
    ("PLAN и HANDOVER вместо точки", "net.rs", "CheckpointProof: Checkpoint;", "CheckpointProof: Checkpoint | Plan | Handover;"),
    ("RESULT вместо применения", "net.rs", "ApplyProof: Apply;", "ApplyProof: Apply | Outcome;"),
    ("пары версий: другой старший", "net.rs", "(pair.wire_v, pair.protection_v)", "(pair.protection_v, pair.wire_v)"),
    ("метка комитета без длины", "registry.rs", "|c: &NamedCommittee| write(&c.committee)", "|c: &NamedCommittee| write(&c.committee)[1..].to_vec()"),
    ("метка плана без длины", "registry.rs", "plan.committee.put(&mut bytes);", "bytes.extend_from_slice(&write(&plan.committee)[1..]);"),
    ("повтор только первого ключа узла", "registry.rs", "flat_map(|v| v.node_keys.as_slice())", "flat_map(|v| &v.node_keys.as_slice()[..1])"),
    ("повтор ключа голоса только у соседей", "registry.rs", "order(unique(all().map(|v| &v.vote_key)))?;", "order(self.as_slice().windows(2).all(|p| p[0].vote_key != p[1].vote_key))?;"),
    ("реестр из плана переноса", "registry.rs", "link(known.contains(&self.registry))?;",
     "let moved = |name: &Label| self.plans.as_slice().iter().any(|p| p.kind == PlanKind::Move && p.committee == *name);\n        link(known.contains(&self.registry) || moved(&self.registry))?;"),
    ("карта на план переноса", "registry.rs", "let mut rows = self.map.as_slice().iter();\n        link(rows.all(|row| row.committee != self.registry && known.contains(&row.committee)))?;",
     "let mut rows = self.map.as_slice().iter();\n        let moved = |name: &Label| self.plans.as_slice().iter().any(|p| p.kind == PlanKind::Move && p.committee == *name);\n        link(rows.all(|row| row.committee != self.registry && (known.contains(&row.committee) || moved(&row.committee))))?;"),
    ("нарушение: голоса разных мест", "net.rs", "                v.message.place.clone(),\n", "                v.message.place.height,\n"),
    ("нарушение: предложения разных мест", "net.rs", "(p.index, p.message.place.clone(), p.message.round)", "(p.index, p.message.place.height, p.message.round)"),
    ("нарушение: предложения с разными подписями", "net.rs", "write(&a.message) < write(&b.message))\n    }\n}\n\nimpl Rule for TwoVotes", "write(a) < write(b))\n    }\n}\n\nimpl Rule for TwoVotes"),
    ("нарушение: голоса с разными подписями", "net.rs", "write(&a.message) < write(&b.message))\n    }\n}\n\n/// Итог", "write(a) < write(b))\n    }\n}\n\n/// Итог"),
    ("готовность: эпоха из номера", "registry.rs", "epoch: self.ready.epoch.into(),", "epoch: self.ready.number.into(),"),
    ("готовность: номер из эпохи", "registry.rs", "plan: self.ready.number,", "plan: self.ready.epoch,"),
    ("память под всё на втором куске", "net.rs", "        message.data.extend_from_slice(data);\n", "        if had > 0 {\n            message.data.reserve(total - had);\n        }\n        message.data.extend_from_slice(data);\n"),
    ("класс метода раньше номера", "net.rs", "        let (number, reply_to) = (Wire", "        link(Method::row(code, class).is_some_and(|(is_allowed, _)| is_allowed))?;\n        let (number, reply_to) = (Wire"),
    ("сумма весов раньше повторов", "registry.rs", "        let all = || self.as_slice().iter();\n", "        let all = || self.as_slice().iter();\n        sum(all().map(|v| v.weight))?;\n"),
    ("сумма остатков раньше порядка", "registry.rs", "        order(self.as_slice().is_sorted_by(|a, b| a.right < b.right))?;\n", "        sum(self.as_slice().iter().map(|grant| grant.amount))?;\n        order(self.as_slice().is_sorted_by(|a, b| a.right < b.right))?;\n"),
    ("приветствие без предела", "lib.rs", "impl Kind for net::Hello {\n    const MAX: usize = net::Class::Hello.limit();\n", "impl Kind for net::Hello {\n"),
    ("подтверждение пары без предела", "lib.rs", "impl Kind for net::Agree {\n    const MAX: usize = net::Class::Hello.limit();\n", "impl Kind for net::Agree {\n"),
    # второй круг читателя: пределы сумм, правила ядра внутри сообщений, правила сети, порядок
    ("сумма ровно на пределе отклонена", "registry.rs", "sum::<u64>() <= MAX", "sum::<u64>() < MAX"),
    ("сумма на единицу больше предела", "registry.rs", "sum::<u64>() <= MAX", "sum::<u64>() <= MAX + 1"),
    ("сертификат раунда без правила", "net.rs", "RoundCertificate(Box<Valid<RoundCertificate>>)", "RoundCertificate(Box<RoundCertificate>)"),
    ("история без правила сертификата", "net.rs", "1 Block(Box<Valid<Decided>>)", "1 Block(Box<Decided>)"),
    ("блок предложения без предела", "net.rs", '"блок" block: Valid<Block>', '"блок" block: Block'),
    ("тело блока без предела", "net.rs", "16 Block(Box<Valid<Block>>)", "16 Block(Box<Block>)"),
    ("голова без правила источника", "net.rs", 'HeadSource { "источник" source: Valid<Source>, }', 'HeadSource { "источник" source: Source, }'),
    ("STALE_MAP без правила источника", "net.rs", 'StaleMap {\n        "источник" source: Valid<Source>', 'StaleMap {\n        "источник" source: Source'),
    ("срез без правила источника", "net.rs", 'Slice {\n        "источник" source: Valid<Source>', 'Slice {\n        "источник" source: Source'),
    ("ключ без правила источника", "net.rs", 'KeyFound {\n        "источник" source: Valid<Source>', 'KeyFound {\n        "источник" source: Source'),
    ("итог и привязка: только связь", "net.rs", "a.op_id == b.binding.op_id", "a.op_id.link == b.binding.op_id.link"),
    ("предложения с одним блоком и разным vr", "net.rs", "link(place(a) == place(b) && write(&a.message) < write(&b.message))\n    }\n}\n\nimpl Rule for TwoVotes", "link(a.message.block != b.message.block && place(a) == place(b) && write(&a.message) < write(&b.message))\n    }\n}\n\nimpl Rule for TwoVotes"),
    ("голоса за два разных блока — не нарушение", "net.rs", "link(place(a) == place(b) && write(&a.message) < write(&b.message))\n    }\n}\n\n/// Итог", "let two = a.message.target.is_some() && b.message.target.is_some();\n        link(!two && place(a) == place(b) && write(&a.message) < write(&b.message))\n    }\n}\n\n/// Итог"),
    ("один ip с другим портом — повтор", "net.rs", "!all[..at].contains(&all[at])", "!all[..at].iter().any(|a| match (a, &all[at]) {\n            (Address::V4(a), Address::V4(b)) => a.ip == b.ip,\n            (Address::V6(a), Address::V6(b)) => a.ip == b.ip,\n            (a, b) => a == b,\n        })"),
    ("повтор только у IPv4", "net.rs", "!all[..at].contains(&all[at])", "!matches!(all[at], Address::V4(_)) || !all[..at].contains(&all[at])"),
    ("повтор ретранслятора принят", "net.rs", "!all[..at].contains(&all[at])", "matches!(all[at], Address::Relay(_)) || !all[..at].contains(&all[at])"),
    ("код метода после номера", "net.rs", "        if Method::row(code, class).is_none() {\n            return Err(Refusal::Code);\n        }\n        let (number, reply_to) = (Wire::get(&mut input)?, Option::<Positive>::get(&mut input)?);\n",
     "        let (number, reply_to) = (Wire::get(&mut input)?, Option::<Positive>::get(&mut input)?);\n"),
    ("класс куска вместе с местом", "net.rs", "        let class = Class::get(input)?;\n        let spot = Spot::get(input)?;\n", "        let bytes: [u8; 2] = input.array()?;\n        let mut pair = Input::new(&bytes);\n        let (class, spot) = (Class::get(&mut pair)?, Spot::get(&mut pair)?);\n"),
]


def limits():
    """Каждый предел каждого списка сети и реестра сдвинут на один в обе стороны, во всём файле сразу."""
    source = pathlib.Path(__file__).resolve().parents[3] / "crates/format/src"
    for file in ("net.rs", "registry.rs"):
        text = (source / file).read_text(encoding="utf8")
        for item, low, high in sorted(set(re.findall(r"List<([\w<>]+), ([\d_]+), ([\d_]+)>", text))):
            if item in ("Signed", "Hash"):                         # типы общие с ядром, их сдвигают в чтении списка, ниже
                continue
            bottom, top = int(low), int(high)
            for a, b in ((bottom - 1, top), (bottom + 1, top), (bottom, top - 1), (bottom, top + 1)):
                if a >= 0:
                    yield f"{item}: {a}–{b}", file, text, text.replace(f"List<{item}, {low}, {high}>", f"List<{item}, {a}, {b}>")


M += limits()
# Соседи: 0–256, подписи: 1–100. 101 подпись отвергнет и предел номера, поэтому такой ошибки тут нет
M += [(f"{name}: число {count} {what}", "wire.rs", "if !(LOW..=HIGH).contains(&count) {", f"if {'' if what == 'отклонено' else '!'}(HIGH == {high} && count == {count}) {'||' if what == 'отклонено' else '&&'} !(LOW..=HIGH).contains(&count) {{")
      for name, high, count, what in (("соседи", 256, 0, "отклонено"), ("соседи", 256, 256, "отклонено"), ("соседи", 256, 257, "принято"),
                                      ("подписи", 100, 0, "принято"), ("подписи", 100, 1, "отклонено"), ("подписи", 100, 100, "отклонено"))]

if __name__ == "__main__":
    run(M)
