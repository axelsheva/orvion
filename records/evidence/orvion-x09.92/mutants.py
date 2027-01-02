"""Намеренные ошибки правил прав в журнале комитета: тесты `ledger` обязаны каждую поймать.

Запуск из корня: python3 records/evidence/orvion-x09.92/mutants.py
Берёт последний commit во временную папку и вносит по одной ошибке. Код 0: копия без ошибки
прошла, каждая ошибка собралась и уронила хотя бы один тест.
"""
import os, pathlib, re, subprocess, sys, tempfile

PARTICIPANT = "crates/ledger/src/participant.rs"
STATE = "crates/ledger/src/state.rs"

# Первое право журнала вместо своего: в P0 право одно, и это то же самое.
OTHER = "self.accounts.keys().next().unwrap_or(&right).clone()"

# Имя: что портят, правки «файл, было, стало».
MUTANTS = {
    "переход смотрит остаток чужого права": [
        (PARTICIPANT, "let balances = state.balances(&intent.source);",
         "let balances = state.balances(state.accounts.keys().next().unwrap_or(&intent.source));"),
    ],
    "подготовка пишет остаток чужого права": [
        (STATE, "                self.account(&right).balances = balances;\n",
         f"                let other = {OTHER};\n                self.account(&other).balances = balances;\n"),
    ],
    "проводка по остатку чужого права": [
        (STATE, "            let account = self.account(&right);\n",
         f"            let other = {OTHER};\n            let account = self.account(&other);\n"),
    ],
    "отмена зачисления создаёт право": [
        (STATE, "account.exists |= matches!(posting, Posting::Credit(_));", "account.exists = true;"),
    ],
    "резерв берут по всем правам": [
        (PARTICIPANT, "        let balances = state.balances(&intent.source);\n",
         "        let mut balances = state.balances(&intent.source);\n"
         "        for (right, other) in &state.accounts {\n"
         "            if *right != intent.source {\n"
         "                balances.reserved = balances.reserved.checked_add(other.balances.reserved)?;\n"
         "            }\n        }\n"),
    ],
    "ожидание берут по всем правам": [
        (PARTICIPANT, "        let balances = state.balances(&intent.recipient);\n",
         "        let mut balances = state.balances(&intent.recipient);\n"
         "        for other in state.accounts.values() {\n"
         "            balances.pending_credit = balances.pending_credit.checked_add(other.balances.pending_credit)?;\n"
         "        }\n"),
    ],
    "сторона по members, а не по карте": [
        (PARTICIPANT, "let own = state.own(me, intent).ok_or(Stop::Contradiction)?;",
         "let own = if binding.members.as_slice().first() == Some(me) { &intent.source } else { &intent.recipient };"),
    ],
    "свёртка подготовки не сверяет карту": [
        (STATE, "                if I::home(&self.homes, &right) != *me {\n"
         "                    return Err(Stop::Contradiction);\n                }\n", ""),
    ],
    "replay_key чужого права": [
        (PARTICIPANT, "if state.keys.contains_key(&key) {",
         "if state.keys.keys().any(|(_, used)| *used == intent.replay_key) {"),
    ],
    "пропуск общего seq: номер не проверяют": [
        (STATE, "            return Err(Stop::Seq);\n", ""),
    ],
    "пропуск общего seq: записи прав его не двигают": [
        (STATE, "        self.position = record.seq.number();\n",
         "        if !matches!(self.role, Role::Committee(..)) || reply.is_none_or(|r| !matches!(r.answer, Answer::Prepared)) {\n"
         "            self.position = record.seq.number();\n        }\n"),
    ],
}


def tests(copy):
    env = os.environ | {"CARGO_TARGET_DIR": str(pathlib.Path(copy, "target")), "CARGO_BUILD_JOBS": "2"}
    done = subprocess.run(["cargo", "test", "-p", "ledger", "--locked"], cwd=copy,
                          capture_output=True, text=True, env=env, timeout=900)
    result = re.search(r"^test result: \w+\. (\d+) passed; (\d+) failed", done.stdout, re.M)
    if not result:
        sys.exit(f"тесты не собрались\n{done.stderr[-3000:]}")
    failed = re.findall(r"^test (\S+) \.\.\. FAILED$", done.stdout, re.M)
    return int(result[1]), failed


def main():
    commit = subprocess.run(["git", "rev-parse", "HEAD"], capture_output=True, text=True, check=True).stdout.strip()
    missed = 0
    with tempfile.TemporaryDirectory(prefix="orvion-mutants-") as folder:
        copy = pathlib.Path(folder)
        archive = subprocess.run(["git", "archive", "HEAD"], capture_output=True, check=True).stdout
        subprocess.run(["tar", "-x", "-C", folder], input=archive, check=True)
        print(f"commit {commit}")
        passed, failed = tests(copy)
        print(f"без ошибки: пройдено {passed}, упало {len(failed)}", flush=True)
        missed += bool(failed)
        for name, edits in MUTANTS.items():
            saved = {file: (copy / file).read_text(encoding="utf-8") for file, _, _ in edits}
            for file, old, new in edits:
                if saved[file].count(old) != 1:
                    sys.exit(f"{name}: фрагмент в {file} найден {saved[file].count(old)} раз:\n{old}")
                (copy / file).write_text(saved[file].replace(old, new), encoding="utf-8")
            passed, failed = tests(copy)
            missed += not failed
            print(f"{name}: {'поймана' if failed else 'НЕ ПОЙМАНА'}, упало {len(failed)}: {', '.join(failed)}", flush=True)
            for file, text in saved.items():
                (copy / file).write_text(text, encoding="utf-8")
    print(f"ошибок {len(MUTANTS)}, расхождений {missed}")
    return missed > 0


if __name__ == "__main__":
    sys.exit(main())
