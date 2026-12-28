"""Намеренные ошибки в чтении журнала голосов, хешах и проверках. Запуск из корня копии: python3 -B records/evidence/orvion-x09.81/mutations.py"""
import importlib.util, pathlib, re

spec = importlib.util.spec_from_file_location("mutations", pathlib.Path(__file__).resolve().parent.parent / "orvion-x09.6/mutations.py")
core = importlib.util.module_from_spec(spec)
spec.loader.exec_module(core)

P, V, N = "proof.rs", "votes.rs", "node.rs"
drop = lambda name, file, part: (f"без проверки: {name}", file, part, "true")
M = [
    # Правила связи
    ("голос без своей блокировки", V, "link(own && past(&self.locked)", "link((own || true) && past(&self.locked)"),
    ("раунд блокировки", V, "past(&self.locked) &&", ""),
    ("раунд возможного решения", V, " && past(&self.candidate)", ""),
    ("раунд строго меньше", V, "point.round <= round", "point.round < round"),
    ("предголос тоже блокировка", V, "Message::Vote(message) if message.kind == VoteKind::Prevote", "Message::Vote(message) if message.kind == VoteKind::Prevote && false"),
    drop("комитет истории", V, "first.place.committee == second.place.committee"),
    drop("высота истории", V, "first.place.height == second.place.height"),
    ("порядок истории", V, "block_id(first) < block_id(second)", "block_id(first) != block_id(second)"),
    ("равные истории", V, "block_id(first) < block_id(second)", "block_id(first) <= block_id(second)"),
    ("вид набора", V, "self.quorum.kind == VoteKind::Prevote", "self.quorum.kind != VoteKind::Prevote || true"),
    ("таймеры", V, '2 Prevote "предголоса", 3 Precommit "голоса"', '2 Precommit "предголоса", 3 Prevote "голоса"'),
    ("блокировка и решение", V, '"блокировка" locked: Option<Point>,\n        "возможное решение" candidate: Option<Point>,', '"блокировка" candidate: Option<Point>,\n        "возможное решение" locked: Option<Point>,'),
    ("раунд у предложения", V, "Message::Proposal(message) => (message.round, None)", "Message::Proposal(_) => (crate::Num::new(u32::MAX.into()).unwrap(), None)"),
    ("раунд у предголоса", V, "== VoteKind::Prevote => (message.round, None)", "== VoteKind::Prevote => (crate::Num::new(u32::MAX.into()).unwrap(), None)"),
    ("одна сеть у двух историй", V, "first.place.height == second.place.height", "first.place.height == second.place.height && first.place.genesis_id == second.place.genesis_id"),
    ("одно имя сети у двух историй", V, "first.place.height == second.place.height", "first.place.height == second.place.height && first.place.chain_id == second.place.chain_id"),
    # Рамка
    ("код после обрыва", N, "!D::CODES.contains(&code)", "false && !D::CODES.contains(&code)"),
    # Хеши и подписанные байты
    *((f"назначение {code}", P, before + code, before + "0x7f") for before, code in
      [("hash(", c) for c in ("0x02", "0x03", "0x30", "0x31", "0x42", "0x14", "0x20", "0x22", "0x10", "0x11")] + [("Ready = ", "0x83"), ("Action = ", "0x84"), ("Appeal = ", "0x85")]),
    ("назначение листа", P, "let own = |value: Vec<u8>| pair(0x12", "let own = |value: Vec<u8>| pair(0x7f"),
    ("назначение чужого листа", P, "pair(0x12, &other.path", "pair(0x7f, &other.path"),
    ("набор подписал пустой голос", P, "target: Some(self.block)", "target: None"),
    ("вид подписи сертификата", P, "kind: vote.kind", "kind: crate::block::VoteKind::Precommit"),
    ("цель подписи сертификата", P, "target: vote.target", "target: None"),
    ("число записей в одном байте", P, "&count.to_be_bytes()", "&u32::from(count as u8).to_be_bytes()"),
    # Дерево записей
    ("деление пополам", P, "count.next_power_of_two() / 2", "count / 2"),
    ("деление в другую сторону", P, "count.next_power_of_two() / 2", "count - count.next_power_of_two() / 2"),
    ("лишний сосед", P, "_ if count == 1 => None", "_ if count == 1 => Some(leaf)"),
    ("мало соседей", P, "(count == 1).then_some(leaf)", "Some(leaf)"),
    ("сторона соседа", P, "Some(if place < left", "Some(if place <= left"),
    # Проверка пути
    drop("genesis ID", P, "place.genesis_id == trusted.genesis_id"),
    drop("chain_id", P, "place.chain_id == trusted.chain_id"),
    drop("блок сертификата", P, "certificate.block == block_id(header)"),
    drop("место сертификата", P, "certificate.place == *place"),
    ("место записи", P, "path.place.get() < count", "path.place.get() <= count"),
    ("хеш журнала", P, "&root) == header.journal", "&root) != [0; 32]"),
    drop("комитет записи", P, "path.record.owner == place.committee"),
    ("комитет заголовка", P, "path.record.owner == place.committee\n            && place.committee == trusted.committee", "path.record.owner == trusted.committee"),
    drop("ожидаемый комитет", P, "place.committee == trusted.committee"),
    drop("ожидаемая запись", P, "wanted(&path.record.content)"),
    ("шаг 2 раньше шага 1", P, "    need(\n        place.genesis_id", "    need(certificate.block == block_id(header), PathFault::Certificate)?;\n    need(\n        place.genesis_id"),
    ("шаг 4 раньше шага 2", P, "    need(\n        certificate.block", "    need(path.place.get() < header.records.get(), PathFault::Place)?;\n    need(\n        certificate.block"),
    # Доказательство ключа
    ("ключ не тот, что спрашивали", P, "if head.key != *wanted", "if false"),
    ("диапазон по ключу доказательства", P, "match wanted {", "match &head.key {"),
    ("только первый бит чужого пути", P, "(0..siblings.len()).all(", "(0..siblings.len().min(1)).all("),
    ("без последнего бита чужого пути", P, "(0..siblings.len()).all(", "(0..siblings.len().saturating_sub(1)).all("),
    ("пустое дерево вместо любого", P, "if climbed == tree &&", "if (climbed == tree || climbed == EMPTY) &&"),
    ("начало диапазона не входит", P, "row.start[..] <= at[..]", "row.start[..] < at[..]"),
    ("конец диапазона входит", P, "at[..] < row.end[..]", "at[..] <= row.end[..]"),
    ("свой лист назван чужим", P, "other.path == way || !near", "!near"),
    ("начало чужого пути", P, "other.path == way || !near", "other.path == way"),
    ("порядок битов", P, "(7 - depth % 8)", "(depth % 8)"),
    ("дерево ключа", P, "climbed == tree && ", ""),
    ("корень комитета", P, " && committee_root(&head.roots) == *root", " && *root != [0; 32]"),
    ("сжигание по диапазону", P, "Key::Burned(_) => Some(head.roots.service)", "Key::Burned(_) => head.roots.rows.as_slice().first().map(|row| row.root)"),
]

if __name__ == "__main__":
    core.run(M)
