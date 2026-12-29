"""Образцы ML-KEM-768, X25519, AES-256-GCM и сверка двух реализаций:
python3 -I check.py ПАПКА_ПРОГРАММ OPENSSL ПАПКА_ОБРАЗЦОВ

В папке программ лежат `samples` (Rust) и `go`. OPENSSL — программа 3.5, она разворачивает затравку ML-KEM.
Код 0: все ответы ожидаемые, у каждой группы больше нуля случаев, намеренные ошибки пойманы.
"""
import collections, concurrent.futures, hashlib, json, pathlib, subprocess, sys

data = bytes.fromhex
failed = []
quiet = False


def note(name, right, total):
    ok = right == total and total > 0
    if not quiet:
        print(f"{'совпало' if ok else 'РАСХОЖДЕНИЕ'}: {name}: {right} из {total}")
    if not ok:
        failed.append(name)


def runner(program):
    def ask(lines):
        text = "".join(" ".join([task] + [f.hex() or "-" for f in fields]) + "\n" for task, *fields in lines)
        run = subprocess.run([program], input=text, capture_output=True, text=True, check=True)
        answers = run.stdout.split("\n")[:-1]
        assert len(answers) == len(lines), "число ответов"
        return answers
    return ask


def expect(name, side, lines, wanted):
    """`wanted` — точный ответ, `None` — любой ответ, кроме отказа."""
    answers = side(lines)
    note(name, sum(a != "отказ" if w is None else a == w for a, w in zip(answers, wanted)), len(wanted))
    return answers


def load(folder, name):
    return json.loads((folder / name).read_text())["testGroups"]


def tests(groups, **chosen):
    """Случаи нужных групп и число пропущенных."""
    used = [(g, t) for g in groups for t in g["tests"] if all(g.get(k) == v for k, v in chosen.items())]
    return used, sum(len(g["tests"]) for g in groups) - len(used)


def expanded(openssl, seeds):
    """Закрытый ключ ML-KEM-768 в полном виде: `aws-lc-rs` 1.20.0 затравку не читает."""
    def one(seed):
        run = subprocess.run([openssl, "genpkey", "-algorithm", "ML-KEM-768", "-pkeyopt", "hexseed:" + seed.hex(),
                              "-provparam", "ml-kem.output_formats=priv-only", "-outform", "DER"], capture_output=True, check=True)
        assert len(run.stdout) == 2428
        return run.stdout[-2400:]
    with concurrent.futures.ThreadPoolExecutor(4) as pool:
        return list(pool.map(one, seeds))


def mlkem(folder, openssl, rust, go):
    used, skipped = tests(load(folder, "acvp/ML-KEM-keyGen-FIPS203.json"), parameterSet="ML-KEM-768")
    print(f"ACVP ML-KEM keyGen: пропущено {skipped}, другие наборы параметров")
    seeds, wanted = [data(t["d"] + t["z"]) for _, t in used], [t["ek"].lower() for _, t in used]
    expect("ACVP ML-KEM keyGen, Go, открытый ключ из затравки", go, [("public", s) for s in seeds], wanted)
    # Из загруженного закрытого ключа обёртка открытый не отдаёт, поэтому пару проверяют делом.
    sent = [line.split() for line in rust([("encapsulate", data(t["ek"])) for _, t in used])]
    expect("ACVP ML-KEM keyGen, aws-lc-rs, пара ключей подходит", rust, [("decapsulate", data(t["dk"]), data(s[0])) for s, (_, t) in zip(sent, used)], [s[1] for s in sent])
    full = expanded(openssl, seeds)
    note("ACVP ML-KEM keyGen, OpenSSL, закрытый ключ из затравки", sum(a == data(t["dk"]) for a, (_, t) in zip(full, used)), len(used))

    groups = load(folder, "acvp/ML-KEM-encapDecap-FIPS203.json")
    print(f"ACVP ML-KEM encapDecap: пропущено {tests(groups, parameterSet='ML-KEM-768')[1]}, другие наборы параметров")
    used, _ = tests(groups, parameterSet="ML-KEM-768", function="encapsulation")
    expect("ACVP ML-KEM шифрование, Go", go, [("encapsulate", data(t["ek"]), data(t["m"])) for _, t in used],
           [f"{t['c']} {t['k']}".lower() for _, t in used])
    expect("ACVP ML-KEM шифрование, aws-lc-rs расшифровал", rust, [("decapsulate", data(t["dk"]), data(t["c"])) for _, t in used],
           [t["k"].lower() for _, t in used])
    used, _ = tests(groups, parameterSet="ML-KEM-768", function="decapsulation")
    expect("ACVP ML-KEM расшифровка, aws-lc-rs", rust, [("decapsulate", data(t["dk"]), data(t["c"])) for _, t in used],
           [t["k"].lower() for _, t in used])
    used, _ = tests(groups, parameterSet="ML-KEM-768", function="encapsulationKeyCheck")
    for name, side in (("aws-lc-rs", rust), ("Go", go)):
        expect(f"ACVP ML-KEM проверка открытого ключа, {name}", side, [("encapsulate", data(t["ek"])) for _, t in used],
               [None if t["testPassed"] else "отказ" for _, t in used])
    used, _ = tests(groups, parameterSet="ML-KEM-768", function="decapsulationKeyCheck")
    expect("ACVP ML-KEM проверка закрытого ключа, aws-lc-rs", rust, [("decapsulate", data(t["dk"]), bytes(1088)) for _, t in used],
           [None if t["testPassed"] else "отказ" for _, t in used])
    print("ACVP ML-KEM, Go: пропущено 20, нет затравки: 10 расшифровок и 10 проверок закрытого ключа")

    used, _ = tests(load(folder, "wycheproof/mlkem_768_test.json"))
    good = [(t, len(data(t["seed"])) == 64) for _, t in used]
    wanted = [t["K"].lower() if t["result"] == "valid" else "отказ" for t, _ in good]
    expect("Wycheproof ML-KEM расшифровка, Go", go, [("decapsulate", data(t["seed"]), data(t["c"])) for t, _ in good], wanted)
    pairs = [(t, w) for (t, is_seed), w in zip(good, wanted) if is_seed]
    full = expanded(openssl, [data(t["seed"]) for t, _ in pairs])
    expect("Wycheproof ML-KEM расшифровка, aws-lc-rs", rust, [("decapsulate", k, data(t["c"])) for k, (t, _) in zip(full, pairs)], [w for _, w in pairs])
    print(f"Wycheproof ML-KEM расшифровка, aws-lc-rs: пропущено {len(good) - len(pairs)}, длина затравки неверна")

    used, _ = tests(load(folder, "wycheproof/mlkem_768_encaps_test.json"))
    wanted = [f"{t['c']} {t['K']}".lower() if t["result"] == "valid" else "отказ" for _, t in used]
    expect("Wycheproof ML-KEM шифрование, Go", go, [("encapsulate", data(t["ek"]), data(t["m"])) for _, t in used], wanted)
    expect("Wycheproof ML-KEM открытый ключ, aws-lc-rs", rust, [("encapsulate", data(t["ek"])) for _, t in used],
           ["отказ" if w == "отказ" else None for w in wanted])


def x25519(folder, rust, go):
    used, _ = tests(load(folder, "wycheproof/x25519_test.json"))
    # Нулевой общий секрет стандарт TLS велит отвергать. Остальное «допустимое» обязано дать верный секрет.
    wanted = ["отказ" if set(t["shared"]) == {"0"} else t["shared"].lower() for _, t in used]
    print(f"Wycheproof X25519: ждут отказ {wanted.count('отказ')}, нулевой секрет")
    for name, side in (("aws-lc-rs", rust), ("Go", go)):
        expect(f"Wycheproof X25519, {name}", side, [("x25519", data(t["private"]), data(t["public"])) for _, t in used], wanted)


def gcm(folder, rust, go):
    used, skipped = tests(load(folder, "wycheproof/aes_gcm_test.json"), keySize=256, ivSize=96, tagSize=128)
    print(f"Wycheproof AES-GCM: пропущено {skipped}, другая длина ключа или nonce")
    fields = [[data(t[k]) for k in ("key", "iv", "aad")] for _, t in used]
    sealed = [t["ct"] + t["tag"] for _, t in used]
    wanted = [t["msg"].lower() or "-" if t["result"] == "valid" else "отказ" for _, t in used]
    for name, side in (("aws-lc-rs", rust), ("Go", go)):
        expect(f"Wycheproof AES-256-GCM открыть, {name}", side, [("open", *f, data(s)) for f, s in zip(fields, sealed)], wanted)
        valid = [(f, t, s) for f, (_, t), s in zip(fields, used, sealed) if t["result"] == "valid"]
        expect(f"Wycheproof AES-256-GCM закрыть, {name}", side, [("seal", *f, data(t["msg"])) for f, t, _ in valid], [s.lower() for *_, s in valid])


def cross(openssl, rust, go, count=1000):
    """Свежие ключи и секреты: одна сторона шифрует, другая расшифровывает."""
    for a, b, first, second in (("aws-lc-rs", "Go", rust, go), ("Go", "aws-lc-rs", go, rust)):
        keys = [line.split() for line in second([("generate",)] * count)]
        sent = [line.split() for line in first([("encapsulate", data(k[1])) for k in keys])]
        got = second([("decapsulate", data(k[0]), data(s[0])) for k, s in zip(keys, sent)])
        note(f"ML-KEM-768, шифрует {a}, расшифровал {b}", sum(g == s[1] for g, s in zip(got, sent)), count)
        note(f"ML-KEM-768, шифрует {a}, секреты разные", len({s[1] for s in sent}), count)
        # Испорченный шифртекст отказа не даёт: стандарт велит вернуть другой секрет.
        got = second([("decapsulate", data(k[0]), flip(data(s[0]))) for k, s in zip(keys, sent)])
        note(f"ML-KEM-768, испорчен шифртекст от {a}, секрет другой", sum(g not in (s[1], "отказ") for g, s in zip(got, sent)), count)
    texts = [bytes([n % 251]) * n for n in range(300)]
    wanted = [hashlib.sha256(t).hexdigest() for t in texts]
    for name, side in (("aws-lc-rs", rust), ("Go", go)):
        expect(f"SHA-256 длин 0–299 против Python, {name}", side, [("sha256", t) for t in texts], wanted)


def flip(value):
    return bytes([value[0] ^ 1]) + value[1:]


def everything(folder, openssl, rust, go):
    mlkem(folder, openssl, rust, go)
    x25519(folder, rust, go)
    gcm(folder, rust, go)
    cross(openssl, rust, go)


def controls(folder, openssl, rust, go):
    """Намеренные ошибки: каждую обязана назвать хотя бы одна строка."""
    global failed, quiet

    def spoiled(change):
        return lambda lines: [change(line, answer) for line, answer in zip(lines, rust(lines))]

    zero = "00" * 32
    cases = {
        "ML-KEM не отвергает плохой ключ": spoiled(lambda line, a: "00 00" if line[0] == "encapsulate" and a == "отказ" else a),
        "ML-KEM на плохой шифртекст отвечает отказом": spoiled(lambda line, a: "отказ" if line[0] == "decapsulate" and line[2][0] & 1 else a),
        "X25519 отдаёт нулевой секрет": spoiled(lambda line, a: zero if line[0] == "x25519" and a == "отказ" else a),
        "AES-GCM не смотрит на метку": spoiled(lambda line, a: "-" if line[0] == "open" and a == "отказ" else a),
        "SHA-256 с другим последним битом": spoiled(lambda line, a: a[:-1] + "0" if line[0] == "sha256" else a),
    }
    kept, caught = failed, {}
    for name, side in cases.items():
        failed, quiet = [], True
        x25519(folder, side, go) if "X25519" in name else gcm(folder, side, go) if "GCM" in name else cross(openssl, side, go, 50) if "SHA" in name else mlkem(folder, openssl, side, go)
        caught[name] = failed
    # Образец с изменённым битом: ждут другого ответа.
    failed, quiet = [], True
    used, _ = tests(load(folder, "acvp/ML-KEM-encapDecap-FIPS203.json"), parameterSet="ML-KEM-768", function="encapsulation")
    t = used[0][1]
    expect("испорчен", rust, [("decapsulate", data(t["dk"]), flip(data(t["c"])))], [t["k"].lower()])
    caught["испорчен образец"] = failed
    failed, quiet = kept, False
    for name, lines in caught.items():
        note(f"намеренная ошибка поймана: {name}", int(bool(lines)), 1)


def main():
    programs, openssl, folder = pathlib.Path(sys.argv[1]), sys.argv[2], pathlib.Path(sys.argv[3])
    for line in pathlib.Path(__file__).with_name("samples.sha256").read_text().splitlines():
        digest, name = line.split()
        assert hashlib.sha256((folder / name).read_bytes()).hexdigest() == digest, "другой файл: " + name
    rust, go = runner(programs / "samples"), runner(programs / "go")
    everything(folder, openssl, rust, go)
    controls(folder, openssl, rust, go)
    print("ВСЁ СОВПАЛО" if not failed else f"РАСХОЖДЕНИЙ {len(failed)}")
    return bool(failed)


if __name__ == "__main__":
    sys.exit(main())
