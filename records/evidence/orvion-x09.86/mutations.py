"""Намеренные ошибки в пакете votes и в ошибках store: каждую обязаны поймать тесты.

Запуск из корня копии: python3 -B records/evidence/orvion-x09.86/mutations.py [слова из названий]
Правит временную копию файлов из git, рабочую копию не трогает. Код 0 — пойманы все."""
import os, re, shutil, subprocess, sys, tempfile

L, S, D = "crates/votes/src/lib.rs", "crates/votes/src/state.rs", "crates/store/src/lib.rs"
COMMIT = "            self.commit()?;\n"
PLACE = "|| !self.state.is_our_place(state::place(&message))"
BEGIN = """        let journal = create()?.commit(vec![first], Vec::new)?;
        keys.create(NUMBER, &number)?;
        keys.sync_dir()?;
"""
NUMBER_FIRST = """        keys.create(NUMBER, &number)?;
        keys.sync_dir()?;
        let journal = create()?.commit(vec![first], Vec::new)?;
"""
M = [
    ("подпись раньше границы", L, "Signed(Box::new(signed)));\n" + COMMIT, "Signed(Box::new(signed)));\n"),
    ("готовность раньше границы", L, "Ready(Box::new(ready)));\n" + COMMIT, "Ready(Box::new(ready)));\n"),
    ("прежняя подпись без границы", L, "self.state.signature(&message).cloned() {\n" + COMMIT, "self.state.signature(&message).cloned() {\n"),
    ("прежняя готовность без границы", L, "ready_signature(&message).cloned() {\n" + COMMIT, "ready_signature(&message).cloned() {\n"),
    ("остановка без записи", L, "match self.commit() {", "match Ok(()) {"),
    ("выход без записи", L, "Exit(exit));\n        self.commit()", "Exit(exit));\n        Ok(())"),
    ("новая часть без подписи", S, "        out.extend(\n            self.last()", "        out.extend(\n            None::<&Valid<Signed>>"),
    ("новая часть без готовности", S, "        out.extend(\n            self.ready()", "        out.extend(\n            None::<&Ready>"),
    ("новая часть без остановок", S, "        out.extend(self.stops.iter().cloned().map(VoteData::Stop));\n", ""),
    ("номер остаётся после ошибки записи", L, "=> return Err(forget(&mut self.keys, error)),", "=> return Err(Error::Disk(error)),"),
    ("номер остаётся после ошибки при запуске", L, "=> return Err(forget(&mut keys, error)),", "=> return Err(Error::Disk(error)),"),
    ("номер остаётся без остановки", L, "Err(Error::Full(error)) => Err(forget(&mut self.keys, error)),", "Err(Error::Full(error)) => Err(Error::Full(error)),"),
    ("номер отнят не навсегда", L, "            keys.rename(NUMBER, LOST)?;\n        }\n        keys.sync_dir()", "            keys.rename(NUMBER, LOST)?;\n        }\n        Ok(())"),
    ("новый журнал ключу без номера", L, "name == NUMBER || name == LOST", "name == NUMBER"),
    ("новый журнал ключу с номером", L, "name == NUMBER || name == LOST", "name == LOST"),
    ("номер при выпуске не зафиксирован", L, "        keys.sync_dir()?;\n        Ok(Self {", "        Ok(Self {"),
    ("номер не сверяют", L, "Journal::open(disk, Some(number), each)", "Journal::open(disk, Some(number).filter(|_| false), each)"),
    ("голос на том же месте", S, "order(message) > order(&last.message)", "order(message) >= order(&last.message)"),
    ("готовность на тот же план", S, "message.plan > last.message.plan", "message.plan >= last.message.plan"),
    ("раунд не сравнивают", S, "(m.place.height.get(), m.round.get(), kind)", "(m.place.height.get(), 0, kind)"),
    ("вид не сравнивают", S, "{ 1 } else { 2 }", "{ 1 } else { 1 }"),
    ("без допуска", L, "if !admitted || self.state.is_stopped() || !self.state.is_our_place(state", "if self.state.is_stopped() || !self.state.is_our_place(state"),
    ("готовность без допуска", L, "if !admitted || self.state.is_stopped() || !self.state.is_our_place(&message", "if self.state.is_stopped() || !self.state.is_our_place(&message"),
    ("подпись после остановки", L, "if !admitted || self.state.is_stopped() || !self.state.is_our_place(state", "if !admitted || !self.state.is_our_place(state"),
    ("готовность после остановки", L, "if !admitted || self.state.is_stopped() || !self.state.is_our_place(&message", "if !admitted || !self.state.is_our_place(&message"),
    ("голос чужой сети", L, PLACE, ""),
    ("готовность чужой сети", L, "|| !self.state.is_our_place(&message.place)", ""),
    ("блокировка и возможное решение местами", L, "                locked,\n                candidate,\n", "                locked: candidate,\n                candidate: locked,\n"),
    ("группа без предела", L, "self.pending_size >= GROUP", "self.pending_size == usize::MAX"),
    ("вторая остановка той же причины", L, "mem::discriminant(kept) == reason", "mem::discriminant(kept) != reason && false"),
    ("своё сообщение: первая высота", S, "height >= self.summary.first", "height > self.summary.first"),
    ("своё сообщение: старое — чужое", L, "let checked = state.is_kept(place.height) || state.is_later(&vote);", "let checked = true;"),
    ("своё сообщение: позже последней — своё", L, "|| state.is_later(&vote);", ";"),
    ("своя готовность: старая — чужая", L, "if past || state", "if state"),
    ("первая высота новой части", S, "highest.unwrap_or(0).saturating_add(1)", "highest.unwrap_or(0).saturating_add(0)"),
    ("сжатие удаляет решённую высоту", S, "part.highest >= decided", "part.highest > decided"),
    ("после сжатия первая высота прежняя", S, "            self.summary.first = first;\n", ""),
    ("журнал: подпись не позже последней", S, "if order(&signed.message) <= order(&last.message)", "if order(&signed.message) < order(&last.message)"),
    ("журнал: подпись после остановки", S, 'if self.is_stopped() {\n            return Err("подпись', 'if false {\n            return Err("подпись'),
    ("журнал: чужая сеть", S, "if !self.is_ours(&data) {", "if false {"),
    ("журнал: основание выхода", S, "if ground == ExitGround::BlockValid &&", "if false &&"),
    ("журнал: младший кворум", S, "kept.round < round", "kept.round > round"),
    ("журнал: решение не меняет высоту", S, "self.reach(self.height.saturating_add(1));", ""),
    ("журнал: первая высота против первой сводки", S, "        self.latest = first;\n", ""),
    ("номер при запуске не фиксируют", L, "        keys.sync_dir()?;\n        let mut state", "        let mut state"),
    ("номер раньше первой сводки", L, BEGIN, NUMBER_FIRST),
    ("сжатие за концом ничего не удаляет", S, ".or(self.parts.last_key_value())", ".or(self.parts.first_key_value())"),
    ("сжатие оставляет готовности в памяти", S, "        self.ready.retain(|(at, _)| *at >= part);\n", ""),
    ("первая запись — не сводка", L, 'Err("первая запись — не сводка")', "Ok(None)"),
    ("высота части — последняя", S, "here.highest.max(height.unwrap_or(0))", "height.unwrap_or(here.highest)"),
    ("своя сеть без цепи", S, "(&place.genesis_id, &place.chain_id, &place.committee)\n            == (&mine.genesis_id, &mine.chain_id,", "(&place.genesis_id, &place.genesis_id, &place.committee)\n            == (&mine.genesis_id, &mine.genesis_id,"),
    ("комитет сертификата блока", S, "vec![&decided.block.header.place, &decided.certificate.place]", "vec![&decided.block.header.place]"),
    ("ошибка записи внутри add", L, "GROUP {\n            self.commit()?;", "GROUP {\n            let _ = self.commit();"),
    ("чужая сеть в сверке своих сообщений", L, "if !state.is_our_place(place) {", "if false {"),
    ("store: ошибка каталога при починке", D, "let names = self.disk.list().map_err(Error::Unread)?;", "let names = self.disk.list()?;"),
    ("store: ошибка каталога при удалении", D, "for name in self.disk.list().map_err(Error::Unread)? {", "for name in self.disk.list()? {"),
    ("store: нехватка места как сбой", D, "ErrorKind::StorageFull => Error::Full(error)", "ErrorKind::StorageFull => Error::Disk(error)"),
    ("store: сбой чтения как сбой записи", D, "(Err(error), _) | (_, Err(error)) => Err(Error::Unread(error))", "(Err(error), _) | (_, Err(error)) => Err(Error::Disk(error))"),
]

SLOW = "released_signatures_survive_every_fault"


def main():
    chosen = [m for m in M if len(sys.argv) < 2 or any(word in m[0] for word in sys.argv[1:])]
    names = subprocess.run(["git", "ls-files", "-co", "--exclude-standard", "-z"], capture_output=True, check=True).stdout
    missed = 0
    with tempfile.TemporaryDirectory() as root:
        for name in filter(os.path.isfile, names.decode().split("\0")):
            os.makedirs(os.path.join(root, os.path.dirname(name)), exist_ok=True)
            shutil.copy(name, os.path.join(root, name))
        env = os.environ | {"AWS_LC_SYS_USE_SYSTEM": "0", "CARGO_TARGET_DIR": os.environ.get("CARGO_TARGET_DIR", os.path.join(root, "target"))}
        for name, file, old, new in [("без ошибки", L, "", "")] + chosen:
            file = os.path.join(root, file)
            text = open(file, encoding="utf8").read()
            assert not old or text.count(old) == 1, (name, text.count(old))
            open(file, "w", encoding="utf8").write(text.replace(old, new) if old else text)
            # Долгий перебор сбоев и тесты store нужны, только если короткие тесты ошибку пропустили.
            short = ["cargo", "test", "-q", "-p", "votes", "--", "--skip", SLOW]
            every = ["cargo", "test", "-q", "-p", "votes", "-p", "store"]
            for command in [short, every] if old else [every]:
                result = subprocess.run(command, cwd=root, env=env, capture_output=True, text=True)
                if result.returncode:
                    break
            open(file, "w", encoding="utf8").write(text)
            output = result.stdout + result.stderr
            failed = sorted(set(re.findall(r"^    (tests::\w+)$", output, re.M)))
            if not old:
                assert result.returncode == 0, output[-3000:]
                print("исходный код: тесты прошли", flush=True)
                continue
            verdict = "поймана" if failed else "НЕ СОБРАЛАСЬ" if result.returncode else "ПРОПУЩЕНА"
            missed += not failed
            print(f"{verdict}: {name}", *failed[:3], *([] if failed else re.findall(r"^error.*", output, re.M)[:2]), flush=True)
    print(f"ошибок {len(chosen)}, не пойманы {missed}")
    return missed > 0


if __name__ == "__main__":
    sys.exit(main())
