# Обзор готовых ZK-схем для утверждений (A) и (B)

Дата доступа: 27 декабря 2026. Код не клонировали, не собирали и не запускали. Все замеры ниже — заявления авторов.

(A): «знаю r и p, 1 ≤ p ≤ max, C = H(ctx,p,r)». (B): «знаю r, C = H(ctx,p,r)», p открыт.
Пределы: 90 000 байт (остаток сообщения рядом с оплатой) и 196 608 байт.
Ни один вариант не даёт готового утверждения A или B. Везде надо написать отношение (схему) из готовых гаджетов или программу для zkVM. Считается ли это своим примитивом по PRIV-01, решает не этот обзор.

Пометки: [источник] — прочитано в коде или на странице; [поиск] — только пересказ поисковой выдачи, первоисточник не открыт; [расчёт] — мой вывод, не замер.

## Сводка

| Вариант | 90 000 | 196 608 | Чем подтверждено | Годится |
|---|---|---|---|---|
| voleith-minikey (VOLEitH, SHA-256) | да | да | таблица авторов: 13,6 KiB на один блок SHA-256 | да, прототип |
| votura-io/voleith (VOLEitH, SHAKE256) | да | да | таблица авторов: 14,3 / 21,2 kB на SHAKE256 | да, прототип; хеш не SHA-256 |
| FAEST-EM-256 как подпись (только B) | да | да | faest.info: 14 554 / 18 084 байта | только нестандартной конструкцией |
| Longfellow-zk | нет данных | нет данных | авторы не дают размер для SHA-256 | кандидат на замер |
| Plonky3 + HidingFriPcs | нет данных | нет данных; с готовым sha256-air — нет [расчёт] | — | только после замера, с Poseidon2 |
| ark0-rescue (VOLEitH, HMAC-SHA256) | нет (130 218) | да | README и пост автора | нет: другое утверждение |
| Winterfell 0.13.1 | нет данных | нет данных | ZK в библиотеке нет | нет |
| Triton VM | нет | нет | ≥ 417 280 только строки [расчёт проекта] | нет |
| RISC Zero | нет | нет | ~219 KB, замер третьих лиц | нет |
| SP1 без обёртки | — | — | не ZK | нет |
| Miden VM prove_zk | нет (≥154 KiB без маскировки) | да до 2^18 без маскировки | README | нет: ZK не гарантируется |
| Stwo | — | — | не ZK | нет |
| Binius64 | нет | нет | ~0,35 MB, SHA-256 ZK ~364 КБ [поиск] | нет |
| Ligetron | нет данных | нет данных | — | нет |
| swanky schmivitz | нет данных | нет данных | — | нет: дефект Fiat–Shamir |
| mpz | — | — | интерактивный | нет |
| LaZer / LaBRADOR | нет данных | нет данных | — | нет |
| libiop (Aurora/Ligero) | нет данных | нет данных | — | нет |
| ZKBoo / ZKB++ | нет (~644 KB) | нет | README стороннего проекта [поиск] | нет |

## Варианты

### 1. BlockstreamResearch/voleith-minikey
- Что: VOLE-in-the-head + QuickSilver, по FAEST. Rust, MIT, commit [`c34ada6`](https://github.com/BlockstreamResearch/voleith-minikey/tree/c34ada6aed67b71ac1761c4c9c206e36eaf5472174c887ce339f7ad249c5c2ac) (16.12.2026), релизов нет, на crates.io не публикуется (`publish.workspace`), репозиторий с 09.12.2026, 3 участника.
- ZK заявлено: `crates/voleith/src/lib.rs` строка 1 и строка 423 («Proves in zero knowledge…»). Оговорки: [README, Caveats, строки 166–172](https://github.com/BlockstreamResearch/voleith-minikey/blob/c34ada6aed67b71ac1761c4c9c206e36eaf5472174c887ce339f7ad249c5c2ac/README.md#L166): не проверен, не constant-time, для этого варианта нет формального доказательства (степень до 10, grinding до 28 бит, свои free-XOR метки), стойкость ~125 бит. [источник]
- PQ: только симметричные примитивы (AES-CTR, BLAKE3), параметры по FAEST-128, цель — категория NIST 1.
- A/B: отношение — это Rust-код поверх гаджетов (trait `Relation`, `crates/voleith/src/relation.rs`). Готовы SHA-256 (`assert_compress` с любым IV и `hash` для сообщения любой длины, `crates/gadgets/src/sha256.rs` строки 28 и 87), сложение с переносами, готовое отношение `Sha256Preimage` (один блок, ≤ 55 байт). Диапазон p надо дописать (сравнение через перенос). Приём [расчёт]: если ctx — ровно 64 открытых байта, его состояние SHA-256 считается вне схемы, и в схеме одно сжатие над p‖r (40 байт).
- Размер и время ([README, Benchmarks](https://github.com/BlockstreamResearch/voleith-minikey/blob/c34ada6aed67b71ac1761c4c9c206e36eaf5472174c887ce339f7ad249c5c2ac/README.md), Apple M4 Pro, 14 потоков): один SHA-256, `FAST`: 13,6 KiB, prove 1,3 мс, verify 0,55 мс; tau=7: 7,3 KiB, 6,3 мс; SHA-512 `FAST`: 31,6 KiB. BIP32: 25–53 KiB. Для нашего утверждения [расчёт, экстраполяция]: ~14 KiB с приёмом выше, меньше 53 KiB без него. 90 000 — да, 196 608 — да.
- Связь с X: `prove(p, rel, witness, msg: &[u8;32])`; msg и открытые входы входят в транскрипт (lib.rs строки 423–467). Готово. Кодировка доказательства единственная (README), это важно для номера операции.
- Свою схему безопаснее писать с `witness_labels = false` (значение по умолчанию) и без CRT (`with_tau(22)`), чтобы не опираться на непроверенные оптимизации [расчёт]; размер тогда ~21 KiB.
- Аудит: нет. Предупреждений безопасности не найдено.
- Итог: ближе всех к A и B с SHA-256; годится для прототипа, не для настоящих ценностей.

### 2. votura-io/voleith
- Что: общая система VOLEitH для полиномиальных ограничений на битах, плюс FAEST v3. Rust, Apache-2.0, crate [`voleith` 0.5.0](https://crates.io/crates/voleith), commit [`f870927`](https://github.com/votura-io/voleith/tree/f8709270b7b68f68f0aa472ebfe83761426db38a) (19.12.2026). Репозиторий с 01.12.2026, один участник.
- ZK заявлено: README строка 13 («reveals nothing else about it»). Оговорки: строки 28 и 201 «not audited»; не защищён от атак по потреблению энергии. Доказательство ZK для самой библиотеки в документах не нашли (grep `docs/specification.md`, `docs/design.md`); искали не всё.
- PQ: «rest on symmetric primitives only, AES and SHAKE» (README, строка 15 и рядом).
- A/B: trait `Statement`; готовый гаджет — один блок SHAKE256, вход ≤ 135 байт (`docs/design.md` строка 111), пример `examples/timing.rs` — прообраз 40 байт. SHA-256 гаджета нет. ctx‖p‖r помещается в блок, если ctx ≤ 95 байт (или взять хеш ctx). Диапазон p — обычные ограничения.
- Размер и время (README, Apple M4, 1 поток, small / fast): SHAKE256, степень 16: 14,3 / 21,2 kB; prove 5,38 / 2,48 мс; verify 3,31 / 0,57 мс. Степень 2: 53,6 / 82,0 kB. 90 000 — да, 196 608 — да.
- Связь с X: параметр context в `prove`/`verify`, плюс открытые данные через `write_public` (spec строки 376, 527, 548). Готово.
- Защита: авторы заявляют constant-time и zeroize, проверки в CI (README, Security).
- Итог: годится для прототипа, если H может быть SHAKE256. Очень молодой код одного автора.

### 3. FAEST как подпись (и Picnic)
- Что: FAEST — кандидат 3-го раунда NIST для дополнительных подписей ([NIST, 14.05.2026](https://csrc.nist.gov/News/2026/nist-advances-9-candidates-to-the-3rd-round-of-pqc)), **не стандарт**. Спецификация 3.0; [faest-ref v3.1.1](https://github.com/faest-sign/faest-ref/tree/33f1f7c8c106cddc7a495e7bb49f0ea118b18061) (21.12.2026, C++, MIT); [ait-crypto/faest-rs](https://github.com/ait-crypto/faest-rs/tree/2f4ea3b31539e018c266a0151b1543090ca4d29b) (Rust, Apache-2.0; аудит — нет данных); votura тоже воспроизводит KAT. `faest-sign/faest-rs` — старый код 2023 года, не брать.
- ZK/PQ: подпись — это NIZK знания секрета AES через VOLEitH; «designed to be secure against quantum computers» ([faest.info](https://faest.info/index.html)).
- Размеры (faest.info): 128s 4 066, 128f 5 170, EM-128s 3 466, EM-256s 14 554, EM-256f 18 084 байта; verify 0,2–12 мс.
- Можно ли доказать B без своей схемы. Прямо — нет: FAEST доказывает знание ключа AES для открытой пары (x, y), а не прообраза H(ctx,p,r). Обход [расчёт, авторы такого не заявляют]:
  - FAEST-128 с x = H(ctx,p)[..16], ключ = r, C = AES_r(x): **плохо**. Связывание обязательства — только коллизии 128-битного выхода (~2^64): участник может подготовить две цены.
  - FAEST-EM-256: открытая пара (x, y), где y = E_x(k) ⊕ k (votura `docs/design.md`, строка ~127: ключ x открыт, k секрет). Взять x = H(ctx,p), k = r, C = y; подписать хеш операции. Это функция вида Davies–Meyer на Rijndael-256 с 256-битным выходом, 14,5–18 КБ. Но это своя конструкция обязательства: x по спецификации случаен, ограничения на k из keygen не проверял, связывание опирается на модель идеального шифра. Нужна независимая проверка.
  - A так не доказать: p скрыт, диапазона нет.
- Picnic: MPC-in-the-head на LowMC; [IAIK `5230096` (v3.0.18, 2022)](https://github.com/isec-tugraz/Picnic), [Microsoft `192cc04`](https://github.com/microsoft/Picnic), MIT, C, не развивается. Не стандартизован (нет среди кандидатов NIST 2026). Тот же довод: доказывает ключ LowMC. Не брать.
- SDitH ([`ce7adf0`](https://github.com/sdith/sdith)), MQOM: другие односторонние функции (синдромное декодирование, MQ), для прообраза хеша бесполезны.

### 4. Longfellow-zk (Google, теперь в PQCA)
- Sumcheck + Ligero. Apache-2.0; [v0.9 (31.03.2026), HEAD `fde2947`](https://github.com/longfellow-zk/longfellow-zk/tree/fde2947ad7d3b9a7ea603711da63739faf26ae21) (28.11.2026). Реализация C++; в `docs/specs/rust` — эталон на Rust, сами авторы: «slow and not intended for performance». Отдельный Rust [ISRG zk-cred-longfellow `59709c4`](https://github.com/abetterinternet/zk-cred-longfellow) (MPL-2.0) заточен под mdoc; произвольную схему через него не проверял.
- ZK: README строка 8; в `formal/` — Lean-доказательства ZK и soundness (README, Security). [IETF draft-google-cfrg-libzk-03](https://www.ietf.org/archive/id/draft-google-cfrg-libzk-03.html): профили ≥ 115 бит; разделы безопасности прочитаны не полностью.
- PQ: только хеш SHA-256 и случайный оракул (слайды IETF [поиск]; статья Frigo–shelat: «only assumes the existence of a cryptographic hash function» — о Ligero). Открытая (не ZK) часть подписи ECDSA к нам не относится.
- A/B: схема. Готовы SHA-256 (C++), диапазон надо дописать.
- Замеры: [benchmarks.md](https://github.com/longfellow-zk/longfellow-zk/blob/fde2947ad7d3b9a7ea603711da63739faf26ae21/docs/content/en/docs/benchmarks.md) — ZK SHA-256, 1 блок ≈ 5,3 мс, 2 блока 9,6 мс (Mac M4). Статья (копия на [semanticscholar](https://pdfs.semanticscholar.org/e950/0002c5c4c01d2d415c2d311cbcc30edd4bb1.pdf)), табл. 7: x86 1 блок prove 10,7 мс, verify transcript 6,1 мс. **Размер доказательства для SHA-256 не опубликован в найденном** (для mdoc ~300 KB, для игрушечной схемы на 276 тыс. квадратичных членов 291 kB). 90 000 — нет данных; 196 608 — нет данных.
- Связь с X: транскрипт принимает session ID и открытые входы (draft §3.3).
- Аудит: [Trail of Bits (08.2025), ISRG, группа Ligero](https://github.com/longfellow-zk/longfellow-zk/blob/fde2947ad7d3b9a7ea603711da63739faf26ae21/docs/content/en/docs/reviews.md) — самый проверенный из подходящих; README: изменения Rust V2 не покрыты. Были реальные дефекты недоограниченности в mdoc-схеме (исправлены).
- Итог: самая зрелая база; минусы — нужна своя FFI-привязка к C++ и неизвестен размер.

### 5. Plonky3 со скрывающим FRI
- Rust, MIT/Apache-2.0, [HEAD `0d80373`](https://github.com/Plonky3/Plonky3/tree/0d803737b681774186cd283b1fd2d8e493655c82) (26.10.2026); последний тег-релиз p3-word-backend-v0.9.0-rc.2 (16.10.2026).
- ZK: `fri/src/hiding_pcs.rs` строки 57–59 и 77 (обе схемы коммитов должны быть скрывающими; нужна N ≥ 2·(queries + D·points)). Оговорка авторов: [docs/architecture.md строка 46](https://github.com/Plonky3/Plonky3/blob/0d803737b681774186cd283b1fd2d8e493655c82/docs/architecture.md#L46): скрывающий PCS **сам по себе не делает** систему ZK. Открытый [issue #2590](https://github.com/Plonky3/Plonky3/issues/2590): batch-stark с lookup раскрывает суммы LogUp; PR #2591 не влит.
- PQ: хеш-коммиты (Keccak); явного заявления «post-quantum» в README не нашёл.
- A/B: AIR (ограничения). Готовы `sha256-air`, `poseidon2-air`; пример `poseidon2-air/examples/prove_poseidon2_baby_bear_keccak_zk.rs` использует HidingFriPcs (в нём фиксированный seed — для боевого кода нельзя). Диапазон и связь строк — своё.
- Размер: авторского замера нет. [расчёт] `sha256-air` — одна строка на сжатие, ~7 700 колонок (`sha256-air/src/columns.rs`): одно открытие строки ≈ 31 КБ, при десятках запросов это мегабайты — **в 196 608 не помещается**. Poseidon2 AIR (~300 колонок) может поместиться в 196 608; в 90 000 — под вопросом; нужен замер. Пост на bitcoindev называет 70 KiB / 2,2 мс для minikey на Plonky3 [поиск; сообщение не открылось, ZK ли — неизвестно].
- Связь с X: транскрипт `challenger`, в него можно добавить 32 байта (дело вызывающего).
- Аудит: в `audits/` отчёт Least Authority; покрывает ли hiding — не проверял. Advisories: [GHSA-vj64-rjf3-w3v7](https://github.com/Plonky3/Plonky3/security/advisories/GHSA-vj64-rjf3-w3v7), GHSA-3g92-f9ch-qjcm, GHSA-f69f-5fx9-w9r9, GHSA-m23j-cj9m-ppg9.
- Итог: запасной путь; много своей работы и своя ответственность за ZK.

### 6. Winterfell 0.13.1
- MIT, Rust, commit `2f78ee9` (19.07.2025), с тех пор без изменений.
- Готовой маскировки нет: [README строка 40](https://github.com/facebook/winterfell/blob/v0.13.1/README.md?plain=1#L40) «NOT perfect zero-knowledge»; строка 12 «not been audited… NOT ready for production». [PR #293 «Adding zero-knowledge»](https://github.com/facebook/winterfell/pull/293) открыт (последний комментарий 13.01.2026).
- Хеш Rescue (Rp64_256) готов. Genoryn делает [свою маскировку](https://github.com/genoryn/genoryn/blob/b0bfd44db341/docs/spec/spend-circuit.md#L37): ~92 КБ, verify ~2 мс (их более крупное утверждение), «not yet formally reviewed». Для нас: 90 000 — нет данных, 196 608 — вероятно да [расчёт].
- Итог: не годится как готовое.

### 7. Triton VM
- v9.1.0 (04.12.2026), commit [`2eb529e`](https://github.com/TritonVM/triton-vm/tree/2eb529e6840a35f77bc21292a3b637f5056f602d), Apache-2.0/MIT, Rust.
- ZK: [`specification/src/zero-knowledge.md`](https://github.com/TritonVM/triton-vm/blob/2eb529e6840a35f77bc21292a3b637f5056f602d/specification/src/zero-knowledge.md) строка 9, доказательство в модели случайного оракула. PQ: STARK, 160 бит предположительно (`stark.rs` строка 108).
- Программа; хеш Tip5 родной, SHA-256 — tasm-lib (не проверял строки).
- Размер: ≥ 417 280 байт только открытые строки (docs/d2/privacy-candidates.md#k1, расчёт проекта). Не помещается ни в 90 000, ни в 196 608 при параметрах по умолчанию.
- Был критический дефект GHSA-6649-f4rh-52g9 (≤ 7.0.0). Внешнего аудита не найдено.

### 8. RISC Zero
- v3.2.0 (15.12.2026), `31f6d18`, Apache-2.0, Rust/C++. Обычная программа, SHA-256 ускорен.
- ZK: [README v3.2.0 строки 60 и 71](https://github.com/risc0/risc0/blob/v3.2.0/README.md) «perfect zero-knowledgeness», 98 бит предположительно; [docs.rs](https://docs.rs/risc0-zkvm/latest/risc0_zkvm/enum.InnerReceipt.html): все внутренние receipts — ZK. То есть без Groth16 ZK заявлено.
- PQ: Succinct receipt — STARK; обёртка Groth16 — не PQ. Доказательство «perfect ZK» не проверял.
- Размер: succinct ~219 KB, verify ~10 мс ([замер третьих лиц](https://hackmd.io/@u2135/keep-the-keys-change-the-proof), v3.1.0, Ryzen 9950X3D). 90 000 — нет, 196 608 — нет.
- Связь с X: записать в journal.
- Безопасность: [GHSA-2hwm-f3w3-mqh4](https://github.com/risc0/risc0/security/advisories/GHSA-2hwm-f3w3-mqh4) (15.12.2026) — подделка receipts в ≤ 3.1.0.

### 9. SP1
- v6.10.0 (23.10.2026), HEAD `7534b7c`, Apache-2.0/MIT, Rust.
- [Security model](https://docs.succinct.xyz/docs/sp1/security/security-model): «individual STARK proofs in SP1 do not currently satisfy the zero-knowledge property». ZK только у Groth16/PLONK на кривых. Не годится.

### 10. Miden VM
- v0.36.7 (03.12.2026), HEAD [`d5e8175`](https://github.com/0xMiden/miden-vm/tree/d5e81757e76722ad6eeda3bc6c98aad2718dff6f), Apache-2.0/MIT, Rust. Программа MASM; SHA-256 — precompile (отдельное отложенное доказательство), Poseidon2 есть.
- README строка 10 называет VM zero-knowledge, но [`prover.rs` строки 139–141](https://github.com/0xMiden/miden-vm/blob/d5e81757e76722ad6eeda3bc6c98aad2718dff6f/prover/src/prover.rs#L140): «blinding alone does not guarantee zero knowledge» (открытые входы, высоты трасс и суммы LogUp видны). Deferred precompile witness включается открытым текстом — SHA-256 через precompile раскрыл бы секрет.
- Размер без маскировки: 154,4 KiB при 2^14, 192 KiB при 2^20 (README, 96 бит). 90 000 — нет; с prove_zk — нет данных. Не годится.

### 11. Stwo
- v1.0.0 (18.07.2025), HEAD `d5a6afa`, Apache-2.0, Rust. [stwo-cairo README строка 251](https://github.com/starkware-libs/stwo-cairo/blob/2b1fb4ded5496fb2db4e8261cd5ee5ef6b710839/README.md#L251): «not zero-knowledge by default». Готового ZK-режима не нашёл. Не годится.

### 12. Binius64
- MIT/Apache, Rust, HEAD [`bd4114b`](https://github.com/binius-zk/binius64/tree/bd4114b262316b87ab9764ee71770399c4d8000e) (26.12.2026), релизов нет. README строка 5: «zero-knowledge … zk-SNARK». SHA-256 гаджет есть.
- [PR #2505](https://github.com/binius-zk/binius64/pull/2505) (10–11.2026): ZK-доказательства раскрывали приватные слова; PR закрыт с ответом «The ZK compiler has been rewritten» (16.11.2026). ePrint 2026/3591: авторы не нашли ни доказательства ZK, ни атаки [поиск].
- Размер: SHA-256 ZK ~364–408 КБ, verify ~156 мс (цифры из PR [поиск]); 0,35 MB, 78 мс (hackmd). Ни в один предел. Не годится.

### 13. Ligetron (ligero-prover)
- v1.7.0 (04.08.2026), `4b1cdef`, Apache-2.0; SDK C++/Rust (гостевая программа WASM), SHA-256 готов (`sdk/rust/examples/sha256`).
- ZK: `sdk/rust/src/lib.rs` строка 3 «zero-knowledge proof system»; подробной формулировки в коде не нашёл. PQ: Ligero — только хеш [поиск].
- Нужен WebGPU без запасного пути (README строка 330). Размер для SHA-256 — нет данных (в чужой задаче 5,4 МБ [поиск]). Не годится для проверки на процессоре.

### 14. Другие VOLE / MPC-in-the-head
- **swanky/schmivitz** (`5652ac2`, MIT, Rust): [`edge/schmivitz/src/proof.rs` строки 140–143 и 263–266](https://github.com/GaloisInc/swanky/blob/5652ac2b96db291dbcc3674cdd1e0ef7252e3c0e/edge/schmivitz/src/proof.rs#L140): «TODO: Replace these placeholders with hashes of the circuit and its public inputs» — в Fiat–Shamir идут нули. README: research, не для production. Не годится. `trailofbits/schmivitz` не существует.
- **mpz** (`a56adf8`, репозиторий теперь tlsnotary/mpz2): крейт `zk` — интерактивные Prover/Verifier; «should not be used in production» (README строка 17). Не публично проверяемо. Не годится.
- **ark0-rescue** ([`0f31fa9`](https://github.com/duncan0k/ark0-rescue/tree/0f31fa9e690fa7562d1cbe8c175874cf1c60641d), MIT, Rust/Python/Go): готовое «HMAC-SHA256(K, x‖suffix) = y» в ZK, 130 218 байт, verify 33–38 мс ([пост автора](https://delvingbitcoin.org/t/cryptographic-review-request-ark0-rescue-vole-in-the-head-seed-preimage-proofs-on-the-ark-0-signet/3771)). Без внешней проверки. 90 000 — нет. Утверждение другой формы.
- **libtalos_voleith** (C, SHA-3/SHAKE/AES/Grøstl схемы): есть; версию, commit, лицензию не проверял.
- OneVec (ePrint 2026/3220, SHA3, ~16 КБ, prover ~20 с) — кода не нашли [поиск].

### 15. Решётки: LaZer / LaBRADOR
- [LaZer `b958e24`](https://github.com/lazer-crypto/lazer) (09.10.2026, MIT, C/Python): только Linux x86-64 с AVX-512 (README строки 11–13), нет Rust, нет SHA-256. [LaBRADOR `8b6626b`](https://github.com/lattice-dogs/labrador) (C, 2024). Предназначены для решёточных отношений; хеш-прообраз — неестественная задача. ZK самого LaBRADOR и размеры — нет данных (не проверял статьи). Не годится по платформам.

### 16. libiop (Aurora, Ligero, Fractal)
- [`a2ed2ec`](https://github.com/scipr-lab/libiop) (2021), v0.2.0, MIT, C++. README: PQ в модели квантового случайного оракула (строка 27), флаг `make_zk` (строка 136), «NOT ready for production» (строка 17). R1CS; нет Rust; заброшен. Размер для SHA-256 — нет данных (не искал в статье Aurora). Не годится.

### 17. ZKBoo / ZKB++
- [Sobuno/ZKBoo `beecb45`](https://github.com/Sobuno/ZKBoo) (C, 2023), [geometryxyz/zkboo `5285b6b`](https://github.com/geometryxyz/zkboo) (Rust, 2023). SHA-256 ZKB++ ~644 KB ([bitr00t/mih](https://github.com/bitr00t/mih), [поиск]). Не помещается.

### 18. ProveKit / WHIR, SmallWood
- ProveKit v1.2.1 (21.12.2026, MIT, Noir + WHIR): заявления ZK для всей системы в README не нашёл. [whir `c6512dc`](https://github.com/worldfnd/whir) имеет `Mode::ZeroKnowledge` (README строки 8, 112) на уровне PCS. Размеры — нет данных. Кандидат на отдельное изучение.
- SmallWood: по статьям < 25 КБ для малых свидетельств [поиск]; реализации авторов — Python/C (NIST TCall preview), готовой библиотеки на Rust с SHA-256 не нашёл. Реализация внутри Hegemon (кандидат K4) привязана к его отношению.

## Лучшие

1. **votura-io/voleith + SHAKE256** — если H можно выбрать. Опубликованный crate с общим интерфейсом, context, constant-time заявлен, 14–21 КБ, проверка единицы мс. Писать надо только отношение из готового гаджета.
2. **voleith-minikey** — если нужен SHA-256. Готовые гаджеты, привязка к 32-байтовому msg, ~14–53 КБ.
3. **Longfellow** — если важнее зрелость (внешние проверки, IETF draft, формальные доказательства). Сначала замерить размер; нужна привязка к C++.

Уверенность: что VOLEitH помещается в 90 000 байт — высокая (замеры авторов, не мои; для нашего отношения экстраполяция). Что эти две библиотеки безопасны — низкая: им недели, аудита нет. Полнота обзора — средняя.

## Что не проверено
- ePrint и cic.iacr.org отвечали 403: статьи 2026/3591, 2026/2880, 2024/2010 (прочитана копия) напрямую не открыты.
- Размеры Longfellow и Plonky3 для нашего отношения; ZK-аргументы авторов не проверялись по существу.
- Квантовая стойкость Fiat–Shamir для VOLEitH у двух библиотек: отдельного доказательства не нашёл (ark0 прямо пишет: «conjectured»).

## Журнал поиска (WebSearch)
| Запрос (кратко) | Итог |
|---|---|
| Plonky3 hiding FRI zero-knowledge | issue #2590, PR #2591, документации по is_zk нет |
| PQ ZK SHA-256 preimage benchmark | OneVec, minikey-пост, ZKB++ 644 КБ |
| longfellow-zk size, audit | draft, слайды, обзоры |
| OneVec code | кода нет |
| bitcoindev minikey VOLEitH | пост, ark0 review request |
| VOLEitH Rust library | vole_in_rust, assay; нужных гаджетов не показал (нашёл через `gh search repos voleith`) |
| Ligetron SHA-256 size/license; повтор про S&P | данных Ligetron нет; Ligero 2017: ~44 КБ при 2^-40 |
| SP1 / RISC Zero ZK | SP1: не ZK |
| Stwo / Binius64 ZK | Stwo не ZK; утечка Binius64 |
| SmallWood implementation | статьи, библиотеки нет |
| FAEST / Picnic NIST status | FAEST в 3-м раунде; по Picnic ничего |
| RISC Zero receipt size; ZK receipts | ~220 КБ; docs.rs: ZK |
| Anonymous credentials SHA-256 table | размера нет |
| Binius64 ZK size | цифры из PR, >350 КБ |

`gh`: метаданные, commits, файлы на закреплённых ревизиях, security-advisories, `search repos voleith|zkboo|sdith|smallwood zero knowledge`. `gh search code` по ProveKit, RISC Zero, Ligetron вернул пусто/ошибку разбора.
