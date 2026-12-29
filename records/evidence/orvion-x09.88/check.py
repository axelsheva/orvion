"""Сверка подписи голоса трёх реализаций и образцы: python3 check.py ПАПКА_СБОРКИ OPENSSL [ПАПКА_ОБРАЗЦОВ]

В папке сборки лежат `rust` и `go`. OPENSSL — полный путь к программе 3.5. Сеть не нужна.
Код 0: все ответы ожидаемые, у каждой группы больше нуля случаев. Код 2: образцов не дали.
"""
import collections, concurrent.futures, hashlib, json, os, pathlib, subprocess, sys, tempfile

PURPOSES = {0x80: "предложение", 0x81: "предголос", 0x82: "голос", 0x83: "готовность"}
COUNT = 1000  # подписей от каждой реализации
SEEDS = [hashlib.sha256(b"orvion-x09.88/key/%d" % i).digest() for i in range(16)]
SPKI = bytes.fromhex("308207b2300b0609608648016503040312038207a100")
PKCS8 = bytes.fromhex("3034020100300b060960864801650304031204228020")  # ключ в виде затравки, RFC 9881
def spki(key):
    """DER открытого ключа любой длины: неверную длину обязана отвергнуть сама реализация."""
    bits = b"\x03\x82" + (len(key) + 1).to_bytes(2, "big") + b"\0" + key
    return b"\x30\x82" + (len(bits) + 13).to_bytes(2, "big") + SPKI[4:17] + bits


failed = []
quiet = False


def note(name, right, total):
    ok = right == total and total > 0
    if not quiet:
        print(f"{'совпало' if ok else 'РАСХОЖДЕНИЕ'}: {name}: {right} из {total}")
    if not ok:
        failed.append(name)


def ctx(purpose):
    return b"ORVION" + bytes([purpose, 1])


def message(purpose, i):
    """Байты формы docs/d2/format.md#votes: вид, алгоритм, место, раунд, необязательный ID блока."""
    place = hashlib.sha256(b"genesis").digest() + b"\x04TEST" + b"\x02KA" + (3).to_bytes(8, "little") + (1).to_bytes(2, "little")
    block = hashlib.sha256(b"block/%d" % i).digest()
    return bytes([purpose, 1]) + place + (i + 1).to_bytes(8, "little") + (i % 7).to_bytes(4, "little") + b"\x01" + block


def ask(program, lines):
    data = "".join(" ".join([task] + [f.hex() or "-" for f in fields]) + "\n" for task, *fields in lines)
    run = subprocess.run([program], input=data, capture_output=True, text=True, check=True, env=os.environ | {"GODEBUG": "fips140=off"})
    answers = run.stdout.split("\n")[:-1]
    assert len(answers) == len(lines), "число ответов"
    return answers


class OpenSSL:
    def __init__(self, program):
        self.program = program

    def one(self, line):
        task, *fields = line
        with tempfile.TemporaryDirectory() as folder:
            path = lambda name, data: (pathlib.Path(folder, name).write_bytes(data), f"{folder}/{name}")[1]
            if task == "verify":
                key, context, text, signature = fields
                command = ["pkeyutl", "-verify", "-rawin", "-pubin", "-keyform", "DER", "-inkey", path("k", spki(key)),
                           "-in", path("m", text), "-sigfile", path("s", signature), "-pkeyopt", "hexcontext-string:" + context.hex()]
                run = subprocess.run([self.program] + command, capture_output=True, timeout=60)
                good = run.returncode == 0 and b"Verified Successfully" in run.stdout
                # Отказ бывает и до проверки: ключ неверной длины или `ctx` длиннее 255 байт.
                early = len(key) != 1952 or len(context) > 255
                assert good or early or b"Verification Failure" in run.stdout + run.stderr, run.stderr
                return "верно" if good else "неверно"
            key = path("k", PKCS8 + fields[0])
            if task == "key":
                run = subprocess.run([self.program, "pkey", "-inform", "DER", "-in", key, "-pubout", "-outform", "DER"], capture_output=True, check=True)
                assert run.stdout.startswith(SPKI)
                return run.stdout[len(SPKI):].hex()
            command = ["pkeyutl", "-sign", "-rawin", "-keyform", "DER", "-inkey", key, "-in", path("m", fields[2]),
                       "-pkeyopt", "hexcontext-string:" + fields[1].hex()]
            return subprocess.run([self.program] + command, capture_output=True, check=True).stdout.hex()

    def __call__(self, lines):
        with concurrent.futures.ThreadPoolExecutor(6) as pool:
            return list(pool.map(self.one, lines))


def flip(data, at):
    return data[:at] + bytes([data[at] ^ 1]) + data[at + 1:]


def cross(sides, count=COUNT):
    keys = {name: side([("key", seed) for seed in SEEDS]) for name, side in sides.items()}
    first = [bytes.fromhex(k) for k in keys["aws-lc-rs"]]
    for name in sides:
        note(f"открытый ключ из затравки, {name}", sum(bytes.fromhex(a) == b for a, b in zip(keys[name], first)), len(SEEDS))
    jobs = [(i % 16, purpose, message(purpose, i)) for i in range(count) for purpose in [0x80 + i % 4]]
    for signer, sign in sides.items():
        signatures = [bytes.fromhex(s) for s in sign([("sign", SEEDS[k], ctx(p), m) for k, p, m in jobs])]
        note(f"подписи {signer} разные", len(set(signatures)), count)
        cases = {"верная": [(first[k], ctx(p), m, s) for (k, p, m), s in zip(jobs, signatures)]}
        some = [(k, p, m, s) for (k, p, m), s in zip(jobs, signatures)][:80]
        cases["другое назначение"] = [(first[k], ctx(q), m, s) for k, p, m, s in some for q in PURPOSES if q != p]
        cases["пустой ctx"] = [(first[k], b"", m, s) for k, p, m, s in some]
        cases["другое сообщение"] = [(first[k], ctx(p), flip(m, n % len(m)), s) for n, (k, p, m, s) in enumerate(some)]
        cases["чужой ключ"] = [(first[(k + 1) % 16], ctx(p), m, s) for k, p, m, s in some]
        cases["испорченная подпись"] = [(first[k], ctx(p), m, flip(s, n * 41 % len(s))) for n, (k, p, m, s) in enumerate(some)]
        for name, verify in sides.items():
            lines = [("verify", *case) for group in cases.values() for case in group]
            answers = iter(verify(lines))
            for case, group in cases.items():
                expected = "верно" if case == "верная" else "неверно"
                note(f"подписал {signer}, проверил {name}, {case}", sum(next(answers) == expected for _ in group), len(group))


def without_ctx(side):
    """Ошибка: `ctx` забыли при подписи и при проверке."""
    return lambda lines: side([(task, *(b"" if task != "key" and i == 1 else f for i, f in enumerate(fields))) for task, *fields in lines])


def controls(sides):
    """Намеренные ошибки: сверка обязана назвать каждую."""
    global failed, quiet
    real, right = sides["aws-lc-rs"], sides["Go"]
    spoiled = {
        "принимает любую подпись": lambda lines: ["верно" if line[0] == "verify" else a for line, a in zip(lines, real(lines))],
        "отвергает любую подпись": lambda lines: ["неверно" if line[0] == "verify" else a for line, a in zip(lines, real(lines))],
        "забыли ctx": without_ctx(real),
        "одна подпись на все сообщения": lambda lines: [real(lines[:1])[0] if line[0] == "sign" else a for line, a in zip(lines, real(lines))],
        "ключ из другой затравки": lambda lines: real([("key", flip(line[1], 0)) if line[0] == "key" else line for line in lines]),
    }
    kept, caught = failed, {}
    for name, side in spoiled.items():
        failed, quiet = [], True
        cross({"aws-lc-rs": side, "Go": right}, 96)
        caught[name] = len(failed)
    failed, quiet = kept, False
    for name, count in caught.items():
        note(f"намеренная ошибка поймана: {name}, строк с расхождением {count}", int(count > 0), 1)


def samples(folder, sides):
    """Файлы скачивают отдельно: имя, commit и сумма стоят в samples.sha256. Ответ образца сверяют у каждой реализации."""
    for line in pathlib.Path(__file__).with_name("samples.sha256").read_text().splitlines():
        digest, name = line.split()
        assert hashlib.sha256((folder / name).read_bytes()).hexdigest() == digest, "другой файл: " + name
    load = lambda name: json.loads((folder / name).read_text())["testGroups"]
    data = bytes.fromhex
    lists = {}
    # ACVP, ключи: открытый ключ из затравки.
    groups = load("acvp/ML-DSA-keyGen-FIPS204.json")
    ours = [t for g in groups if g["parameterSet"] == "ML-DSA-65" for t in g["tests"]]
    lists["ACVP keyGen"] = ([("key", data(t["seed"])) for t in ours], [t["pk"].lower() for t in ours])
    print(f"ACVP keyGen: всего {sum(len(g['tests']) for g in groups)}, пропущены другие наборы параметров")
    # ACVP, проверка: внешний интерфейс, чистый режим. Остальное в узле не используют.
    groups = load("acvp/ML-DSA-sigVer-FIPS204.json")
    skipped = collections.Counter()
    tasks, expected = [], []
    for g in groups:
        reason = ("другой набор параметров" if g["parameterSet"] != "ML-DSA-65" else "внутренний интерфейс" if g["signatureInterface"] != "external"
                  else "режим с предварительным хешем" if g["preHash"] != "pure" else None)
        if reason:
            skipped[reason] += len(g["tests"])
            continue
        tasks += [("verify", data(t["pk"]), data(t["context"]), data(t["message"]), data(t["signature"])) for t in g["tests"]]
        expected += ["верно" if t["testPassed"] else "неверно" for t in g["tests"]]
    lists["ACVP sigVer"] = tasks, expected
    print(f"ACVP sigVer: всего {sum(len(g['tests']) for g in groups)}, пропущены {dict(skipped)}")
    # Wycheproof: испорченные длины, подсказки, пределы норм и `ctx`.
    tests = [(g, t) for g in load("wycheproof/mldsa_65_verify_test.json") for t in g["tests"]]
    assert {t["result"] for _, t in tests} == {"valid", "invalid"} and all(set(t) <= {"tcId", "comment", "msg", "ctx", "sig", "result", "flags"} for _, t in tests)
    lists["Wycheproof verify"] = ([("verify", data(g["publicKey"]), data(t.get("ctx", "")), data(t["msg"]), data(t["sig"])) for g, t in tests],
                                  ["верно" if t["result"] == "valid" else "неверно" for _, t in tests])
    for title, (tasks, expected) in lists.items():
        if "верно" in expected:
            print(f"{title}: ждут «верно» {expected.count('верно')}, «неверно» {expected.count('неверно')}")
        for name, side in sides.items():
            # Командная строка OpenSSL не читает пустой файл сообщения.
            chosen = [i for i, task in enumerate(tasks) if name != "OpenSSL" or task[0] == "key" or task[3]]
            if len(chosen) < len(tasks):
                print(f"{title}, {name}: пропущено {len(tasks) - len(chosen)}, пустое сообщение")
            pairs = list(zip(chosen, side([tasks[i] for i in chosen]), [expected[i] for i in chosen]))
            note(f"{title}, {name}", sum(a == b for _, a, b in pairs), len(pairs))
            for i, a, b in pairs:
                if a != b:
                    print(f"  случай {i}: ответ {a[:16]}, ждали {b[:16]}")
        # Намеренная ошибка: бит меняют в образце, где ждут ключ или «верно».
        at = next(i for i, answer in enumerate(expected) if answer != "неверно")
        task, *fields = tasks[at]
        spoiled = (task, *fields[:-1], flip(fields[-1], 0))
        note(f"{title}: испорченный образец пойман", int(sides["aws-lc-rs"]([spoiled])[0] != expected[at]), 1)


def main():
    build, openssl = sys.argv[1:3]
    print(subprocess.run([openssl, "version"], capture_output=True, text=True, check=True).stdout.strip())
    sides = {"aws-lc-rs": lambda lines: ask(f"{build}/rust", lines), "Go": lambda lines: ask(f"{build}/go", lines), "OpenSSL": OpenSSL(openssl)}
    if len(sys.argv) > 3:
        samples(pathlib.Path(sys.argv[3]), sides)
    cross(sides)
    controls(sides)
    if not failed and len(sys.argv) < 4:
        print("НЕПОЛНАЯ ПРОВЕРКА: образцов нет")
        return 2
    print("ВСЁ СОВПАЛО" if not failed else f"РАСХОЖДЕНИЙ {len(failed)}")
    return bool(failed)


if __name__ == "__main__":
    sys.exit(main())
