"""Намеренные дефекты Д1–Д10: docs/d4/a19-verification.md#mutants. Запуск из корня: python3 ci/defects.py

Дефектов в исходниках нет. Скрипт берёт последний commit во временную папку, вносит туда один
дефект, собирает `p0`, запускает набор или направленный вход и возвращает файл.
Код 0: копия без дефекта прошла, каждый дефект пойман, и ответ равен таблице.
"""
import collections, json, os, pathlib, re, subprocess, sys, tempfile

P0 = ("types", "ledger", "simulator", "integration-tests")
PARTICIPANT = "crates/ledger/src/participant.rs"
STATE = "crates/ledger/src/state.rs"
DECISION = "crates/ledger/src/decision.rs"
LEADER = "crates/simulator/src/leader.rs"
OBSERVER = "crates/integration-tests/src/observer.rs"

HEAD = "trace_v=1 scenario={} profile=M1 queue=Y1 seed=-\nstart A={} h=40 nocredit=-\nheight none\n"
OP = "op X={} from=A to=B m={} fee=0 fee_base=0 fee_limit=0 T=50 replay_key={} tick=0\n"
LIMIT = "limit steps=5000 ticks=5000\n"
INPUTS = {
    "E11 · в": HEAD.format("E11_V", "10 B=999999999994") + OP.format("X1", 3, "K1") + OP.format("X2", 3, "K2")
    + "expect closed=ALL\n" + LIMIT,
} | {
    # Итог второй стороне идёт два такта, поэтому первой применяет другая.
    f"T02 COMMIT, первым {first}": HEAD.format(f"T02_COMMIT_{first}", "100 B=7") + OP.format("X1", 25, "K1")
    + f"decision key=COMMIT:D:{second}:X1:1 lost=0 delay=2 copy=-\ncontrol silent=K\n"
    + "expect X=X1 result=COMMIT A=75 B=32 records=2/2/4\n" + LIMIT
    for first, second in ("AB", "BA")
}

SET = "1 000 seed"
# Имя: что портят, где ловят, верный ответ, правки «файл, было, стало».
DEFECTS = {
    "Д1": ("получатель зачисляет повтор COMMIT второй раз", [SET], {"ONCE"}, [
        (PARTICIPANT, "        (_, Some(phase @ Phase::Applied(done))) if *done == outcome => {\n", """\
        (Outcome::Commit, Some(Phase::Applied(Outcome::Commit)))
            if operation
                .and_then(|o| o.binding.as_ref())
                .is_some_and(|b| b.members.as_slice().get(1) == Some(me)) =>
        {
            let binding = operation.and_then(|o| o.binding.as_ref());
            Posting::Credit(binding.ok_or(Stop::Contradiction)?.intent.fields().amount)
        }
        (_, Some(phase @ Phase::Applied(done))) if *done == outcome => {
"""),
        (STATE, "            (Posting::Nothing, None | Some(Phase::Refused(_))) => {}\n", """\
            (Posting::Nothing, None | Some(Phase::Refused(_))) => {}
            (Posting::Credit(amount), Some(Phase::Applied(Outcome::Commit))) => {
                balances.free = balances.free.checked_add(amount)?;
            }
"""),
    ]),
    "Д2": ("участник не записывает ABORT без подготовки", [SET], {"incomplete"}, [
        (PARTICIPANT, "None | Some(Phase::Refused(_))) => Posting::Nothing,",
         "None | Some(Phase::Refused(_))) => return Ok(send([])),"),
    ]),
    "Д3": ("A возвращает резерв по местным часам", [SET], {"SET"}, [
        (PARTICIPANT, "        Event::Timeout(op_id) => Ok(send(repeat(me, state, &op_id, false))),\n", """\
        Event::Timeout(op_id) => match state.operations.get(&op_id).map(|o| &o.phase) {
            Some(Phase::Prepared(Hold::Reserve(_))) if me.as_str() == "A" => {
                decide(me, state, op_id, Outcome::Abort)
            }
            _ => Ok(send(repeat(me, state, &op_id, false))),
        },
"""),
    ]),
    "Д4": ("A не сверяет replay_key", [SET], {"KEY"}, [
        (PARTICIPANT, "if state.keys.contains_key(&key) {", 'if me.as_str() != "A" && state.keys.contains_key(&key) {'),
        # Свёртка роли отвергла бы второй занятый ключ сама.
        (STATE, "once(&mut self.keys, replay_key(&binding), busy)?;", "self.keys.insert(replay_key(&binding), busy);"),
    ]),
    "Д5": ("D учитывает свидетельство после T", [SET], {"SET"}, [
        (DECISION, "None if counted.is_none() && decider.height <= deadline(binding) => {", "None if counted.is_none() => {"),
    ]),
    "Д6": ("D решает COMMIT по одному PREPARED", [SET], {"SET"}, [
        (DECISION, "members.iter().all(|member| verdict(member).is_some())", "members.iter().any(|member| verdict(member).is_some())"),
    ]),
    "Д7": ("D пишет ABORT уже на высоте T", [SET], {"SET"}, [
        (DECISION, "decider.height > deadline(binding)", "decider.height >= deadline(binding)"),
        (LEADER, "decider.height > binding.intent", "decider.height >= binding.intent"),
    ]),
    "Д8": ("ответ уходит, хотя роль встала раньше границы записи", [SET], {"REPLY", "SET"}, [
        (LEADER, "        let sent = sent.filter(|_| point(stop.point) == Point::Sent);\n", ""),
    ]),
    "Д9": ("B не считает ожидаемые зачисления", ["E11 · в"], {"RANGE"}, [
        (PARTICIPANT, "            balances.pending_credit,\n            intent.amount,\n", "            intent.amount,\n"),
    ]),
    "Д10": ("наблюдатель считает резерв остатком и забывает сумму в пути", list(INPUTS)[1:], {"SUM"}, [
        (OBSERVER, ".map(|s| s.free + s.accrued)", ".map(|s| s.free + s.reserved + s.accrued)"),
        (OBSERVER, "        held + transit\n", "        let _ = transit;\n        held\n"),
    ]),
}


def sealed(copy):
    """Чем обычная сборка P0 могла бы включить дефект. Пустой список — ничем. Пакеты P1 в программы P0 не входят: ci/graph.py."""
    meta = json.loads(run(copy, "cargo", "metadata", "--locked", "--no-deps", "--format-version", "1").stdout)
    packages = [p for p in meta["packages"] if p["name"] in P0]
    found = [f"нет пакета P0: {name}" for name in P0 if name not in {p["name"] for p in packages}]
    found += [f"features у {p['name']}" for p in packages if p["features"]]
    found += [f"build.rs у {p['name']}" for p in packages for t in p["targets"] if "custom-build" in t["kind"]]
    found += [str(path.relative_to(copy)) for path in copy.rglob(".cargo")]
    for path in sorted(p for name in P0 for p in copy.glob(f"crates/{name}/src/**/*.rs")):
        code = path.read_text(encoding="utf-8").split("#[cfg(test)]\nmod tests {")[0].replace("#[cfg(test)]", "")
        words = re.findall(r"\bcfg(?:_attr)?\b!?|\benv::(?!args_os\b|current_exe\b)|\b(?:option_)?env!", code)
        found += [f"{path.relative_to(copy)}: {word}" for word in words]
    return found


def run(copy, *command):
    # При Д2 почти каждый прогон идёт до предела: без оптимизации запуск длился 20 минут, с ней — 5.
    # Остальное в сборке прежнее, проверки переполнения тоже.
    env = os.environ | {"CARGO_PROFILE_DEV_OPT_LEVEL": "2", "CARGO_TARGET_DIR": str(pathlib.Path(copy, "target"))}
    return subprocess.run(command, cwd=copy, capture_output=True, text=True, env=env)


def build(copy):
    built = run(copy, "cargo", "build", "--locked", "-p", "integration-tests", "--bin", "p0")
    if built.returncode:
        sys.exit(f"сборка не прошла\n{built.stderr[-3000:]}")


def play(copy, where):
    """Ответы прогонов, которые не пройдены, со счётом, и слова о первом из них."""
    if where == SET:
        done = run(copy, "target/debug/p0", "set", "Y1", "1", "1000")
        lines = [line for line in done.stdout.splitlines() if line.startswith("seed=")]
        if len(lines) != 1000 or not all(line.endswith(" same=yes") for line in lines):
            sys.exit(f"набор: строк {len(lines)}, или трассы не равны")
    else:
        source = copy / "defect.input"
        source.write_text(INPUTS[where], encoding="utf-8")
        done = run(copy, "target/debug/p0", "replay", source.name)
        lines = done.stdout.splitlines()[:1]
        if not lines:
            sys.exit(f"{where}: {done.stderr}")
    answers = collections.Counter()
    first = None
    for line in lines:
        verdict, code = re.search(r"verdict=(\w+) exit=\d code=(\S+)", line).groups()
        if verdict != "passed":
            answer = verdict if code == "-" else code
            answers[answer] += 1
            first = first or (answer, line.split(" ")[0])
    # Код 2 набора — редкий класс, другие — `p0` упал: строки прогонов об этом молчат.
    right = {1} if first and where == SET else {1, 2} if first else {0}
    if done.returncode not in right:
        sys.exit(f"{where}: код p0 {done.returncode}, непройденных {sum(answers.values())}\n{done.stderr[-500:]}")
    if first and where != SET:
        trace = copy / re.search(r"^трасса: (.+)$", done.stderr, re.M)[1]
        steps = [line for line in trace.read_text(encoding="utf-8").splitlines() if line.startswith("step=")]
        step = dict(field.split("=", 1) for field in steps[-1].split(" "))
        same = sum(f" record={step['record']} " in line for line in steps)
        first = first[0], f"шаг {step['step']}, {step['target']} пишет {step['record']}, такая запись в прогоне по счёту {same}"
    return first, answers


def main():
    commit = run(".", "git", "rev-parse", "HEAD").stdout.strip()
    failed = 0
    with tempfile.TemporaryDirectory(prefix="orvion-defects-") as folder:
        copy = pathlib.Path(folder)
        archive = subprocess.run(["git", "archive", "HEAD"], capture_output=True, check=True).stdout
        subprocess.run(["tar", "-x", "-C", folder], input=archive, check=True)
        print(f"commit {commit}")
        found = sealed(copy)
        print(f"включить дефект в обычной сборке: {', '.join(found) or 'нечем'}")
        failed += bool(found)
        build(copy)
        for where in [SET, *INPUTS]:
            first, _ = play(copy, where)
            print(f"без дефекта · {where}: {'пройден' if first is None else first}", flush=True)
            failed += first is not None
        for name, (words, places, right, edits) in DEFECTS.items():
            saved = {file: (copy / file).read_text(encoding="utf-8") for file, _, _ in edits}
            texts = dict(saved)
            for file, old, new in edits:
                if texts[file].count(old) != 1:
                    sys.exit(f"{name}: фрагмент в {file} найден {texts[file].count(old)} раз:\n{old}")
                texts[file] = texts[file].replace(old, new)
            for file, text in texts.items():
                (copy / file).write_text(text, encoding="utf-8")
            build(copy)
            for where in places:
                first, answers = play(copy, where)
                caught = first is not None and first[0] in right
                # Д10 виден только после первого применения: до него сумма верна.
                caught &= name != "Д10" or first is not None and first[1].endswith("пишет APPLY, такая запись в прогоне по счёту 1")
                failed += not caught
                counted = ", ".join(f"{answer} {count}" for answer, count in answers.most_common())
                print(f"{name} · {words} · {where}: {'пойман' if caught else 'НЕ ПОЙМАН'}, "
                      f"первый — {' '.join(first) if first else 'нет'}, всего {counted or 'нет'}", flush=True)
            if name == "Д9":
                blind = play(copy, SET)[0] is None
                failed += not blind
                print(f"Д9 · {SET}: {'не виден, как и сказано в таблице' if blind else 'ВИДЕН, таблица неверна'}", flush=True)
            for file, text in saved.items():
                (copy / file).write_text(text, encoding="utf-8")
    print(f"дефектов {len(DEFECTS)}, расхождений с таблицей {failed}")
    return failed > 0


if __name__ == "__main__":
    sys.exit(main())
