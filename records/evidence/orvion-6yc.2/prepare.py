"""Рабочая папка прототипа вне Git: чужие пакеты и исходники со сверкой сумм, наш код рядом.

python3 -I prepare.py <новая папка> <папка файлов .crate> <копия Genoryn на b0bfd44db341>
Сети не касается. Списки: packages.tsv (SHA-256 архивов), sources.tsv (хеши git файлов Genoryn).
"""
import csv, hashlib, json, pathlib, shutil, sys, tarfile

HERE = pathlib.Path(__file__).resolve().parent
work, crates, genoryn = (pathlib.Path(a).resolve() for a in sys.argv[1:4])
work.mkdir(parents=True)


def table(name):
    with open(HERE / name, encoding="utf-8") as f:
        return list(csv.DictReader(f, delimiter="\t"))


packages = table("packages.tsv")
for p in packages:
    top = f"{p['пакет']}-{p['версия']}"
    data = (crates / f"{top}.crate").read_bytes()
    if hashlib.sha256(data).hexdigest() != p["sha256"]:
        raise SystemExit(f"сумма не совпала: {top}")
    with tarfile.open(crates / f"{top}.crate") as t:
        if any(m.name.split("/")[0] != top for m in t.getmembers()):
            raise SystemExit(f"файл вне своей папки: {top}")
        t.extractall(work / "vendor", filter="data")
    # Сумму архива сверили выше. Cargo сверит её с Cargo.lock.
    (work / "vendor" / top / ".cargo-checksum.json").write_text(json.dumps({"files": {}, "package": p["sha256"]}))

# Форк winterfell (решение владельца orvion-6yc.53, находка orvion-6yc.52). Проект не обновлялся
# больше года, лицензия MIT. Чиним корень отказа в обслуживании: нечитанная длина больше не задаёт
# ёмкость наперёд, растём через try_reserve, а разбор метаданных доказательства возвращает ошибку
# вместо паники. Правим четыре точки в закреплённых исходниках, архивы в Git не меняем. Список files
# в .cargo-checksum.json пуст, поэтому Cargo не сверяет содержимое файлов.
FORK = [
    (
        "winter-utils-0.13.1/src/serde/byte_reader.rs",
        "        let mut result = Vec::with_capacity(num_elements);\n"
        "        for _ in 0..num_elements {\n"
        "            let element = D::read_from(self)?;\n"
        "            result.push(element)\n"
        "        }",
        "        let mut result = Vec::new();\n"
        "        for _ in 0..num_elements {\n"
        "            let element = D::read_from(self)?;\n"
        "            result\n"
        "                .try_reserve(1)\n"
        "                .map_err(|_| DeserializationError::InvalidValue(\"insufficient memory\".into()))?;\n"
        "            result.push(element)\n"
        "        }",
    ),
    (
        "winter-crypto-0.13.1/src/merkle/proofs.rs",
        "        let mut nodes = Vec::with_capacity(num_node_vectors);\n"
        "        for _ in 0..num_node_vectors {\n"
        "            // read the digests and add them to the node vector\n"
        "            let digests = Vec::<_>::read_from(source)?;\n"
        "            nodes.push(digests);\n"
        "        }",
        "        let mut nodes = Vec::new();\n"
        "        for _ in 0..num_node_vectors {\n"
        "            let digests = Vec::<_>::read_from(source)?;\n"
        "            nodes\n"
        "                .try_reserve(1)\n"
        "                .map_err(|_| DeserializationError::InvalidValue(\"insufficient memory\".into()))?;\n"
        "            nodes.push(digests);\n"
        "        }",
    ),
    (
        # winter-air ProofOptions::read_from отдаёт нечитанные байты прямо в new, где assert падает
        # на непарной степени двойки и прочих границах. Проверяем границы до new и возвращаем ошибку.
        "winter-air-0.13.1/src/options.rs",
        "        let result = ProofOptions::new(\n"
        "            source.read_u8()? as usize,\n"
        "            source.read_u8()? as usize,\n"
        "            source.read_u8()? as u32,\n"
        "            FieldExtension::read_from(source)?,\n"
        "            source.read_u8()? as usize,\n"
        "            source.read_u8()? as usize,\n"
        "            BatchingMethod::read_from(source)?,\n"
        "            BatchingMethod::read_from(source)?,\n"
        "        );\n"
        "        Ok(result.with_partitions(source.read_u8()? as usize, source.read_u8()? as usize))",
        "        let num_queries = source.read_u8()? as usize;\n"
        "        let blowup_factor = source.read_u8()? as usize;\n"
        "        let grinding_factor = source.read_u8()? as u32;\n"
        "        let field_extension = FieldExtension::read_from(source)?;\n"
        "        let fri_folding_factor = source.read_u8()? as usize;\n"
        "        let fri_remainder_max_degree = source.read_u8()? as usize;\n"
        "        let batching_constraints = BatchingMethod::read_from(source)?;\n"
        "        let batching_deep = BatchingMethod::read_from(source)?;\n"
        "        if num_queries == 0\n"
        "            || num_queries > MAX_NUM_QUERIES\n"
        "            || !blowup_factor.is_power_of_two()\n"
        "            || blowup_factor < MIN_BLOWUP_FACTOR\n"
        "            || blowup_factor > MAX_BLOWUP_FACTOR\n"
        "            || grinding_factor > MAX_GRINDING_FACTOR\n"
        "            || !fri_folding_factor.is_power_of_two()\n"
        "            || fri_folding_factor < FRI_MIN_FOLDING_FACTOR\n"
        "            || fri_folding_factor > FRI_MAX_FOLDING_FACTOR\n"
        "            || !(fri_remainder_max_degree + 1).is_power_of_two()\n"
        "            || fri_remainder_max_degree > FRI_MAX_REMAINDER_DEGREE\n"
        "        {\n"
        "            return Err(DeserializationError::InvalidValue(\n"
        "                \"invalid proof options\".into(),\n"
        "            ));\n"
        "        }\n"
        "        let num_partitions = source.read_u8()? as usize;\n"
        "        let hash_rate = source.read_u8()? as usize;\n"
        "        if !(1..=16).contains(&num_partitions) || !(1..=256).contains(&hash_rate) {\n"
        "            return Err(DeserializationError::InvalidValue(\n"
        "                \"invalid partition options\".into(),\n"
        "            ));\n"
        "        }\n"
        "        let result = ProofOptions::new(\n"
        "            num_queries,\n"
        "            blowup_factor,\n"
        "            grinding_factor,\n"
        "            field_extension,\n"
        "            fri_folding_factor,\n"
        "            fri_remainder_max_degree,\n"
        "            batching_constraints,\n"
        "            batching_deep,\n"
        "        );\n"
        "        Ok(result.with_partitions(num_partitions, hash_rate))",
    ),
    (
        # winter-air TraceInfo::read_from проверяет непустой сегмент, но не обратный случай: пустой
        # сегмент с ненулевым числом элементов падал на assert в new_multi_segment. Закрываем дыру.
        "winter-air-0.13.1/src/air/trace_info.rs",
        "        } else if num_aux_segment_rands > TraceInfo::MAX_RAND_SEGMENT_ELEMENTS {",
        "        } else if aux_segment_width == 0 && num_aux_segment_rands != 0 {\n"
        "            return Err(DeserializationError::InvalidValue(\n"
        "                \"number of random elements for an empty auxiliary trace segment must be zero\"\n"
        "                    .to_string(),\n"
        "            ));\n"
        "        } else if num_aux_segment_rands > TraceInfo::MAX_RAND_SEGMENT_ELEMENTS {",
    ),
]
for rel, old, new in FORK:
    f = work / "vendor" / rel
    text = f.read_text(encoding="utf-8")
    if text.count(old) != 1:
        raise SystemExit(f"форк: не нашёл место в {rel}")
    f.write_text(text.replace(old, new), encoding="utf-8")

sources = table("sources.tsv")
for s in sources:
    data = (genoryn / s["файл"]).read_bytes()
    if hashlib.sha1(b"blob %d\0" % len(data) + data).hexdigest() != s["хеш git"]:
        raise SystemExit(f"хеш git не совпал: {s['файл']}")
    to = work / "genoryn" / s["файл"]
    to.parent.mkdir(parents=True, exist_ok=True)
    to.write_bytes(data)

shutil.copytree(HERE / "code", work / "code", ignore=shutil.ignore_patterns("target"))
(work / ".cargo").mkdir()
(work / ".cargo/config.toml").write_text(
    '[source.crates-io]\nreplace-with = "saved"\n[source.saved]\ndirectory = "vendor"\n[net]\noffline = true\n')
print(f"сверено: пакетов {len(packages)}, файлов Genoryn {len(sources)}")
