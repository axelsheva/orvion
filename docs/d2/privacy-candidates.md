# PRIV: кандидаты приватной схемы и их совместимость

Материал автора ORV-06 к [таблице совместимости A12.4](privacy-study.md#compat), состояние на 25 декабря 2026 года.

[Правило отбора](#rule) · [Кандидаты](#list) · [Отклонённые](#rejected) · [Совместимость](#answers) · [Что неизвестно](#gaps) · [Выводы](#conclusion) · [Журнал поиска](#search)

**Что это.** Названы четыре опубликованные схемы, и для каждой заполнены все строки совместимости. Схему для прототипа позже выбрал [ADR 0005](../adr/0005-private-outputs.md). Прототипа, замеров и независимой оценки нет.
Ни один ответ не проверен запуском. Вид «по документам» означает, что прочитаны спецификация, статья, README или исходный код названной версии.
Предпосылки безопасности приведены как заявления авторов. Оценки им здесь нет. До отчёта с независимой оценкой остаётся запрет реальных средств ([ТЗ 118](../../Orvion_SRS_RU_v0.1.md#L118), [D04](../d1/decisions.md#d04)).

<a id="rule"></a>

## Правило отбора

Кандидат — полная схема: обязательства, доказательство, метка расхода, шифрование выходов, ключи просмотра. Берут от двух до четырёх кандидатов, и каждый проходит все пункты.

- **(а)** Скрывает сумму и получателя.
- **(б)** Все зависимости имеют заявленные постквантовые предпосылки ([D04](../d1/decisions.md#d04), [ТЗ 118](../../Orvion_SRS_RU_v0.1.md#L118)).
- **(в)** Есть открытая спецификация с версией.
- **(г)** Есть открытая реализация хотя бы доказательства.

Кандидат — опубликованный протокол целиком или «сборка» из опубликованных частей. **Сборок в списке нет**: все четыре — протоколы целиком. Недостающую часть не придумывали, в её строке стоит «нет данных».
Если прототип соединит части разных схем, безопасность такого соединения никто не подтвердил.

<a id="list"></a>

## Кандидаты

| № | Схема и версия | Первоисточник | Зрелость по первоисточнику |
|---|---|---|---|
| K1 | **Neptune Cash**: neptune-core v0.21.0 (`ebfeacf`), Triton VM 9.1.0, twenty-first 3.2.0 | [neptune-core](https://github.com/Neptune-Crypto/neptune-core/tree/ebfeacf388eb) и его [документы](https://github.com/Neptune-Crypto/neptune-core/tree/ebfeacf388eb/docs/src), [спецификация Triton VM](https://github.com/TritonVM/triton-vm/tree/2eb529e6840a/specification/src), [whitepaper от 23.04.2021](https://neptune.cash/whitepaper/) | Действующая сеть. Ошибки корректности доказательства исправляли [дважды хардфорком](https://github.com/Neptune-Crypto/neptune-core/blob/ebfeacf388eb/docs/src/consensus/consensus_rule_sets.md). Внешнего аудита поиск не нашёл |
| K2 | **Mozaga v2**: протокол v2, crate 0.2.0 (`60440e4`) | [PROTOCOL_V2.md](https://github.com/MozagaFoundation/Mozaga/blob/60440e46d7fe/docs/PROTOCOL_V2.md), статус «draft for testnet», и [репозиторий](https://github.com/MozagaFoundation/Mozaga/tree/60440e46d7fe) | Живой сети нет, в репозитории один commit, [внешнего аудита нет](https://github.com/MozagaFoundation/Mozaga/blob/60440e46d7fe/SECURITY.md#L9) |
| K3 | **Genoryn Krypton**: схема StarkSpend v1, `main` на `b0bfd44`, после релиза v1.0.86 | [spend-circuit.md](https://github.com/genoryn/genoryn/blob/b0bfd44db341/docs/spec/spend-circuit.md), [addresses-and-p2p.md](https://github.com/genoryn/genoryn/blob/b0bfd44db341/docs/spec/addresses-and-p2p.md), [репозиторий](https://github.com/genoryn/genoryn/tree/b0bfd44db341) | Репозиторий создан в ноябре 2026. Авторы пишут, что [полного независимого аудита не было](https://github.com/genoryn/genoryn/blob/b0bfd44db341/README.md#L335) |
| K4 | **Hegemon**: отношение `PrivateSpend.BoundedPolicy.CompFF01.Packed.v4` (кандидат к запуску), main `bc5864c`, последний релиз v0.12.5 | [README](https://github.com/HegemonProtocol/Hegemon/blob/bc5864c5c1b2/README.md), [METHODS.md](https://github.com/HegemonProtocol/Hegemon/blob/bc5864c5c1b2/METHODS.md), [репозиторий](https://github.com/HegemonProtocol/Hegemon/tree/bc5864c5c1b2) | Alpha. Авторы пишут, что [развёртывания и разрешения для публичной сети не заявляют](https://github.com/HegemonProtocol/Hegemon/blob/bc5864c5c1b2/README.md#L61). Документы описывают несколько поколений отношения сразу |

### Части схем

| Часть | K1 Neptune | K2 Mozaga | K3 Genoryn | K4 Hegemon |
|---|---|---|---|---|
| Обязательства | Записи mutator set на хеше Tip5 | Дерево глубины 32 на Hardened Armored Poseidon | Дерево глубины 40 на Rescue-Prime Rp64_256 | Poseidon2 шириной 16 |
| Доказательство | STARK в Triton VM, заявлено нулевое разглашение | Plonky3 0.9, скрывающий FRI | Winterfell 0.13 и своя маскировка следа | SmallWood (профиль SMZL) |
| Метка расхода | Набор из 45 индексов фильтра Блума | `nf = H48(nk, seed, j)`, 24 байта | `nf = H(NF; nk, p)`, `p` — позиция в дереве | `nf = H(nk, rho, pos)` |
| Шифрование выходов | Решётчатый KEM из twenty-first и AES-256-GCM | ML-KEM-1024 и Classic McEliece 460896, AES-256-GCM | X25519 и ML-KEM-1024, XChaCha20-Poly1305 | ML-KEM, ChaCha20-Poly1305 |
| Ключи просмотра | [Ключи просмотра адресов](https://github.com/Neptune-Crypto/neptune-core/blob/ebfeacf388eb/neptune-wallet/src/address/generation_address.rs#L52) и `ViewingAddress` | [Full viewing key](https://github.com/MozagaFoundation/Mozaga/blob/60440e46d7fe/docs/PROTOCOL_V2.md#L117) | Отдельного ключа просмотра не найдено: «нет данных», [G7](#gaps) | [Входящий и полный](https://github.com/HegemonProtocol/Hegemon/blob/bc5864c5c1b2/METHODS.md#L2036) |

### Предпосылки безопасности: заявления авторов

| № | Что заявляют авторы |
|---|---|
| K1 | «All cryptographic primitives in Neptune offer post-quantum security» ([whitepaper](https://neptune.cash/whitepaper/)). Ключи `Generation` — [решётчатое шифрование](https://github.com/Neptune-Crypto/neptune-core/blob/ebfeacf388eb/docs/src/neptune-core/keys.md#L41), заявленно стойкое и к квантовым атакам. Стойкость STARK — [предположительная](https://github.com/TritonVM/triton-vm/blob/2eb529e6840a/triton-vm/src/stark.rs#L108), 160 бит. Нулевое разглашение доказано [в модели случайного оракула](https://github.com/TritonVM/triton-vm/blob/2eb529e6840a/specification/src/zero-knowledge.md). Вариант адреса `EcHybrid` использует эллиптическую кривую и в кандидата **не входит** |
| K2 | Всё на хешах или решётках ([§1](https://github.com/MozagaFoundation/Mozaga/blob/60440e46d7fe/docs/PROTOCOL_V2.md#L13)): алгебраическая губка и FRI, доказанная стойкость 129 бит; заметки скрыты, пока держится ML-KEM или McEliece. Hardened Armored Poseidon — собственный хеш проекта |
| K3 | Расход — знание прообраза хеша в STARK, около 160 предположительных бит; шифрование гибридное и держится, пока держится X25519 или ML-KEM ([README](https://github.com/genoryn/genoryn/blob/b0bfd44db341/README.md#L644)). Маскировка для нулевого разглашения [формально не проверена](https://github.com/genoryn/genoryn/blob/b0bfd44db341/docs/spec/spend-circuit.md#L37) |
| K4 | Пути расхода «avoid elliptic-curve, pairing, and factoring assumptions», но зависят от предпосылок хеша и квантового случайного оракула, семантического уточнения и проверки компиляции; авторы не называют это сквозной постквантовой гарантией ([README](https://github.com/HegemonProtocol/Hegemon/blob/bc5864c5c1b2/README.md#L242)) |

<a id="rejected"></a>

## Отклонённые

| Схема | Нарушен пункт | Основание |
|---|---|---|
| Zcash (Sapling, Orchard) | (б) | [Спецификация v2026.9.1-399-g57c24c](https://zips.z.cash/protocol/protocol.pdf), §5.4.9 и §5.4.10: кривые Jubjub, Pallas и Vesta, Groth16 и Halo 2; предпосылка — дискретный логарифм |
| Monero (RingCT) | (б) | [Документация](https://docs.getmonero.org/cryptography/asymmetric/public-key/): кривая edwards25519 |
| Penumbra | (б) | [Спецификация](https://protocol.penumbra.zone/main/crypto/proofs.html): Groth16 на BLS12-377 |
| Aztec | (б) | [Barretenberg, `17ebb0e`](https://github.com/AztecProtocol/aztec-packages/tree/17ebb0e7dbd9/barretenberg/cpp/src/barretenberg/ecc/curves): BN254 и Grumpkin |
| Aleo | (б) | [snarkVM, `63d2d4c`](https://github.com/ProvableHQ/snarkVM/tree/63d2d4ccfb4a/curves/src): BLS12-377 |
| NØNOS Shield | (б) | [README, `34fa23b`](https://github.com/NON-OS/STARKs/blob/34fa23bed3fa/README.md): «no quantum security level is claimed here» |
| mistcash/pq (`34b6114`) | (а), (б) | [README](https://github.com/mistcash/pq/blob/34b6114a5a6a/README.md): защищённая переписка, а не перевод; доказательство Groth16 на BN254 |
| Celar | (б) | [Сайт](https://celar.com/): пул на Groth16 и BLS12-381 |
| Opaque | (а) | [README, `4b29e07`](https://github.com/minrawsjar/Opaque/blob/4b29e0706666/README.md): при расчёте открыты номинал и получатель |
| Quantus (wormhole) | (а) | [`output_amount`](https://github.com/Quantus-Network/qp-zk-circuits/blob/1d375106618b/wormhole/inputs/src/lib.rs#L383) — открытый вход доказательства |
| Miden (protocol `03daa34`, VM `d5e8175`) | (а) | Доказывающий транзакций [вызывает `prove`](https://github.com/0xMiden/protocol/blob/03daa344c243/crates/miden-tx/src/prover/mod.rs#L64), а ослепление даёт только [`prove_zk`](https://github.com/0xMiden/miden-vm/blob/d5e81757e767/prover/src/prover.rs#L136). Шифрование частной заметки при передаче [не сделано](https://github.com/0xMiden/rust-sdk/blob/8119bceade08/crates/rust-client/src/note_transport/mod.rs#L65). Вернуться, когда транзакции будут ослеплены |
| MatRiCT+ (`b24f317`) | (а) | [В коде](https://gitlab.com/raykzhao/matrict_plus) нет шифрования выхода и одноразовых адресов. Статью прочитать не удалось (403), поэтому скрытие получателя не подтверждено |
| MatRiCT | (г) | Открытый репозиторий по проверенному адресу не найден. Его развитие — MatRiCT+ |
| Lattice RingCT v1.0 (ePrint 2018/379) | (г) | Открытой реализации поиск не нашёл |
| Anonymous Zether (`be12ba6`) | (б) | [Контракты](https://github.com/jpmorganchase/anonymous-zether/blob/be12ba633660/packages/protocol/contracts/Utils.sol) на эллиптической кривой BN128 |
| Shielded CSV | (г) | Описан псевдокодом, реализации поиск не нашёл. Отдельно от Compact-варианта постквантовые предпосылки не проверяли |
| Parallax (LAX) | (г) | [Статья проекта](https://parallaxprotocol.org/en/blog/payments-and-privacy-without-a-fork): кода пула ещё нет; вход и выход подписывают ECDSA, что нарушает и (б) |
| SMILE; Gao и др., PKC 2025 | (г) | Открытой реализации авторов поиск не нашёл. [Статья CALLA](https://github.com/BlockstreamResearch/calla/blob/b0a47bd82327/calla.pdf), таблица 4: эти схемы для сравнения писали сами авторы CALLA |
| CALLA (`b0a47bd`) | (а), (г) | [Статья](https://github.com/BlockstreamResearch/calla/blob/b0a47bd82327/calla.pdf), §3: скрывает суммы и активы; подписи, двойную трату и доставку раскрытий оставляет реестру. В репозитории статья и формализация в Lean, доказывающего нет |
| Lether (ePrint 2026/076) | (г) | Код не найден |
| Abelian (`pqringctx` `a5290eb`) | (в) | [Реализация](https://github.com/pqabelian/pqringctx/tree/a5290eb8e5b8) называет себя схемой, выросшей из PQRingCT v0.11.11; спецификацию этой схемы поиск не нашёл. [Whitepaper 1.0 от 18.02.2022](https://www.pqabelian.io/docs/whitepaper.pdf) описывает блоки и структуры данных без конкретного доказательства. Кроме того, это Go без привязки Rust |
| Compact Shielded CSV ([arXiv:2609.32015](https://arxiv.org/abs/2609.32015)) | (г) | Ссылки на реализацию в статье не нашли |
| siworld | (г) | Репозиторий из выдачи поиска отвечает «Not Found», проверить нечего |
| pq-shielded-pool (`757f01a`) | (в) | [Репозиторий](https://github.com/NicoSerranoP/pq-shielded-pool/tree/757f01a6126b) без спецификации с версией |

Репозиторий `Spirittocrack/efmopv` из выдачи повторяет README Genoryn и отдельной схемой не считается.

<a id="answers"></a>

## Совместимость

Ответы — по строкам [таблицы A12.4](privacy-study.md#compat). Вторая строка имеет отдельные ответы о вердикте и о создании доказательства, шестая — о получателе и о сумме.
Проверка доказательства во всех четырёх случаях — функция узла, а не контракт: в [A13](../d3/a13-contracts.md#modes) его проверяет комитет B до открытой части.

<a id="k1"></a>

### K1. Neptune Cash

| Строка | Ответ | Основание и источник | Вид |
|---|---|---|---|
| Wasm | совместим | Проверка — библиотека Rust, её [зовут из узла](https://github.com/Neptune-Crypto/neptune-core/blob/ebfeacf388eb/neptune-consensus/src/proof_abstractions/verifier.rs#L89), в контракт A13 её не переносят. Расход и память — «нет данных», [G1](#gaps) | по документам |
| Две архитектуры: вердикт | нет данных | [CI](https://github.com/Neptune-Crypto/neptune-core/blob/ebfeacf388eb/.github/workflows/main.yml#L45) идёт на Linux, Windows и macOS; сборки для Linux ARM64 [нет](https://github.com/Neptune-Crypto/neptune-core/blob/ebfeacf388eb/dist-workspace.toml#L13). Сверки вердиктов между платформами не нашли. [G2](#gaps) | по документам |
| Две архитектуры: создание на H и C | нет данных | Замеров на таких средах не нашли. [G3](#gaps) | по документам |
| Предел сообщения | **несовместим** | С параметрами по умолчанию ([160 бит, расширение 4](https://github.com/TritonVM/triton-vm/blob/2eb529e6840a/triton-vm/src/stark.rs#L2394)) доказательство открывает 160 / 2 = 80 строк трассы, по [379 основных и 91 вспомогательному столбцу](https://github.com/TritonVM/triton-vm/blob/2eb529e6840a/specification/src/arithmetization-overview.md#L20). Наша арифметика: 80 × (379 × 8 + 91 × 24) = **417 280 байт** только на строки, без путей Меркла и FRI. Это больше 196 608 и больше 256 КиБ. Комментарий в узле: каждое доказательство [около мегабайта](https://github.com/Neptune-Crypto/neptune-core/blob/ebfeacf388eb/neptune-p2p/src/peer.rs#L635). Деления доказательства схема не описывает | по документам и наша арифметика |
| Карта шардов и повтор расхода | нет данных | Набор индексов [определён расходуемым выходом](https://github.com/Neptune-Crypto/neptune-core/blob/ebfeacf388eb/neptune-mutator-set/src/removal_record/absolute_index_set.rs#L85), и от карты не зависит. Но узел ищет повтор в общем фильтре Блума по всей сети. Замена на набор меток `H(индексы)` описана [как возможность](https://github.com/Neptune-Crypto/neptune-core/blob/ebfeacf388eb/docs/src/consensus/succinct-mutator-set-update.md#L549) и не сделана. [G4](#gaps) | по документам |
| Библиотеки | совместим | neptune-core 0.21.0 (Apache-2.0), triton-vm 9.1.0 (MIT или Apache-2.0), twenty-first 3.2.0, всё на Rust. Срок сопровождения не назван: [исправления только для последней версии](https://github.com/Neptune-Crypto/neptune-core/blob/ebfeacf388eb/SECURITY.md#L24). Внешней проверки поиск не нашёл. KEM и Tip5 — собственные разработки: это вопрос к [PRIV-01](../../Orvion_SRS_RU_v0.1.md#L114) | по документам |
| Расчёт комитета: получатель | нет данных | Пути, где третья сторона без случайности создаёт выход получателю, в документах не нашли. [G6](#gaps) | по документам |
| Расчёт комитета: сумма | **несовместим** | Комитет считает сумму сам, и её видит каждый валидатор ([A12](a12-protection.md#settlements)). Выход с открытой суммой её не скроет | по документам |

Дополнительно к пункту (а). Получателя в цепи выдаёт открытый [`receiver_id`](https://github.com/Neptune-Crypto/neptune-core/blob/ebfeacf388eb/docs/src/neptune-core/utxo_notification.md#L61): платежи на один ключ связываются. Для старых выходов правило lustration [требует раскрыть сумму](https://github.com/Neptune-Crypto/neptune-core/blob/ebfeacf388eb/docs/src/consensus/block.md#L74).

<a id="k2"></a>

### K2. Mozaga v2

| Строка | Ответ | Основание и источник | Вид |
|---|---|---|---|
| Wasm | совместим | Проверка — библиотека Rust на Plonky3, [шаг 5 проверки транзакции](https://github.com/MozagaFoundation/Mozaga/blob/60440e46d7fe/docs/PROTOCOL_V2.md#L403) в узле. Расход и память — «нет данных», [G1](#gaps) | по документам |
| Две архитектуры: вердикт | нет данных | [CI](https://github.com/MozagaFoundation/Mozaga/blob/60440e46d7fe/.github/workflows/ci.yml#L43) — Linux, Windows, macOS; Linux ARM64 нет. [G2](#gaps) | по документам |
| Две архитектуры: создание на H и C | нет данных | Авторы мерили на Apple M5: 0,67–2,66 с и около 314 МиБ ([замеры](https://github.com/MozagaFoundation/Mozaga/blob/60440e46d7fe/docs/BENCHMARKS_V2.md)). Это не H и не C. [G3](#gaps) | по документам |
| Предел сообщения | **несовместим** | Протокол называет [405–444 КБ](https://github.com/MozagaFoundation/Mozaga/blob/60440e46d7fe/docs/PROTOCOL_V2.md#L1132) для доказательства, три запуска авторов дали 403 661–445 541 байт. Это больше 192 КиБ и 256 КиБ. Подача в 1 048 576 байт помещается. Деления доказательства схема не описывает | по документам |
| Карта шардов и повтор расхода | совместим | Метка зависит от ключа и `(seed, j)`, а не от позиции или карты; у каждой заметки [ровно одна метка](https://github.com/MozagaFoundation/Mozaga/blob/60440e46d7fe/docs/PROTOCOL_V2.md#L149), узел держит [множество меток](https://github.com/MozagaFoundation/Mozaga/blob/60440e46d7fe/docs/PROTOCOL_V2.md#L194). Владелец по метке права не узнаёт | по документам |
| Библиотеки | нет данных | Crate 0.2.0, Apache-2.0, Rust, `ml-kem`, `classic-mceliece-rust` (авторы: без аудита), Plonky3 0.9.0-rc.2. Один commit и ни одного релиза: сопровождается ли код, неизвестно. [G5](#gaps) | по документам |
| Расчёт комитета: получатель | совместим | Coinbase публикует [`inner = H(pk, r)`](https://github.com/MozagaFoundation/Mozaga/blob/60440e46d7fe/docs/PROTOCOL_V2.md#L501), и получателя скрывает `r`. Для выплаты получатель заранее даёт свежий `inner`. Этот путь для комитета протоколом не описан. Coinbase передаёт получателю ещё шифртекст `kem`, и выход без него готовый кошелёк не найдёт | по документам |
| Расчёт комитета: сумма | **несовместим** | Сумма coinbase открыта, а сумму комитета видит каждый валидатор ([A12](a12-protection.md#settlements)) | по документам |

<a id="k3"></a>

### K3. Genoryn Krypton

| Строка | Ответ | Основание и источник | Вид |
|---|---|---|---|
| Wasm | совместим | Проверка — crate `krypton-zk` на [Winterfell](https://github.com/genoryn/genoryn/blob/b0bfd44db341/docs/spec/spend-circuit.md#L37), работает в узле. Авторы называют около 2 мс. Расход и память — «нет данных», [G1](#gaps) | по документам |
| Две архитектуры: вердикт | нет данных | [CI](https://github.com/genoryn/genoryn/blob/b0bfd44db341/.github/workflows/ci.yml#L13) — Linux, Windows, macOS; Linux ARM64 нет. [G2](#gaps) | по документам |
| Две архитектуры: создание на H и C | нет данных | Авторы называют около 0,5 с без названия машины. [G3](#gaps) | по документам |
| Предел сообщения | совместим | Доказательство [около 92 КБ](https://github.com/genoryn/genoryn/blob/b0bfd44db341/docs/spec/spend-circuit.md#L34), код ограничивает его [150 КиБ](https://github.com/genoryn/genoryn/blob/b0bfd44db341/crates/krypton-core/src/params.rs#L240) = 153 600 байт, а обычную транзакцию 160 КиБ. Меньше 192 КиБ, 256 КиБ и 1 048 576 байт | по документам |
| Карта шардов и повтор расхода | совместим | Одна заметка на позиции `p` даёт [одну метку](https://github.com/genoryn/genoryn/blob/b0bfd44db341/docs/spec/spend-circuit.md#L12), повтор [отклоняется](https://github.com/genoryn/genoryn/blob/b0bfd44db341/docs/spec/consensus.md#L56). Условие: дерево одно, позиция при смене карты и формула метки при смене версии не меняются | по документам |
| Библиотеки | совместим | v1.0.86, MIT или Apache-2.0, Rust, Winterfell 0.13. Срок сопровождения не назван. [Полного независимого аудита нет](https://github.com/genoryn/genoryn/blob/b0bfd44db341/README.md#L335); схема и маскировка написаны авторами | по документам |
| Расчёт комитета: получатель | **несовместим** | Похожий путь — выплата майнерам: заметка [строится из открытых `owner` и суммы](https://github.com/genoryn/genoryn/blob/b0bfd44db341/docs/spec/rewards.md#L55), получатель виден | по документам |
| Расчёт комитета: сумма | **несовместим** | Там же, и [A12](a12-protection.md#settlements) | по документам |

<a id="k4"></a>

### K4. Hegemon

| Строка | Ответ | Основание и источник | Вид |
|---|---|---|---|
| Wasm | совместим | Проверка — Rust в `circuits/transaction`, работает в узле ([README](https://github.com/HegemonProtocol/Hegemon/blob/bc5864c5c1b2/README.md#L37)). Расход и память — «нет данных», [G1](#gaps) | по документам |
| Две архитектуры: вердикт | нет данных | Есть сборки Linux x86-64, Windows x86-64 и macOS ARM64 в [релизах](https://github.com/HegemonProtocol/Hegemon/releases), Linux ARM64 нет. Сверки вердиктов не нашли. [G2](#gaps) | по документам |
| Две архитектуры: создание на H и C | нет данных | Расписка закреплённой версии даёт [27,99–29,91 с](https://github.com/HegemonProtocol/Hegemon/blob/bc5864c5c1b2/release-evidence/v0.12-smzl-8773b738/generation-receipt.json#L38), машину не называет. Числа README, 73–108 с, относятся к [предшественнику](privacy-estimates.md#e-k4). [G3](#gaps) | по документам |
| Предел сообщения | совместим | Измерено авторами: [171 281 байт доказательства, 177 065 байт носителя](https://github.com/HegemonProtocol/Hegemon/blob/bc5864c5c1b2/README.md#L37), пределы кода 171 848 и 177 632. Меньше 192 КиБ, 256 КиБ и 1 048 576 байт; запас доказательства 24 760 байт (наша арифметика) | по документам |
| Карта шардов и повтор расхода | совместим | Метка определена [ключом, `rho` и позицией](https://github.com/HegemonProtocol/Hegemon/blob/bc5864c5c1b2/METHODS.md#L223) ([код](https://github.com/HegemonProtocol/Hegemon/blob/bc5864c5c1b2/circuits/transaction/src/private_spend/helpers.rs#L94)). Условие то же, что у K3: дерево одно, позиция не меняется | по документам |
| Библиотеки | совместим | Релиз v0.12.5 от 23.12.2026, MIT, Rust. Срок сопровождения не назван. Авторы: [независимого одобрения в копии нет](https://github.com/HegemonProtocol/Hegemon/blob/bc5864c5c1b2/docs/releases/SMZL_REVIEW.md); SmallWood и отношение реализованы в проекте | по документам |
| Расчёт комитета: получатель | **несовместим** | Coinbase несёт [`recipient_address` и `amount` открыто](https://github.com/HegemonProtocol/Hegemon/blob/bc5864c5c1b2/protocol/shielded-pool/src/types.rs#L391) | по документам |
| Расчёт комитета: сумма | **несовместим** | Там же, и [A12](a12-protection.md#settlements) | по документам |

<a id="gaps"></a>

## Что неизвестно

Всё записано 25 декабря 2026 года. «До P2» — до начала прототипа; [GATE-02](../d1/register.md#r-gate-02) до этого открыт.

| № | Что неизвестно | Где | Опыт | Роль | Срок |
|---|---|---|---|---|---|
| G1 | Расход, пиковая память и потоки проверки в узле | Wasm, K1–K4 | Собрать проверяющего библиотекой в узле, отключить параллельность, замерить CPU-мс и пик памяти на честных и испорченных доказательствах | Исследователь с независимым специалистом | До P2 |
| G2 | Один ли вердикт на четырёх платформах | Две архитектуры, K1–K4 | Один набор доказательств, включая испорченные, проверить на Linux x86-64, Linux ARM64, Windows x86-64 и macOS ARM64 и сверить вердикты | Ответственный за верификацию | До P2 |
| G3 | Создаётся ли доказательство на H и C, за какое время и память | Две архитектуры, K1–K4 | Профиль [ОП1](../d4/a19-verification.md#priv) на H (Linux и Windows) и C (Linux и macOS ARM64) | Исследователь | До P2 |
| G4 | Проверяет ли повтор один владелец | Карта, K1 | В модели заменить фильтр Блума набором `H(индексы)` и подать повтор до и после смены карты; убедиться, что доказательство принимается без изменений | Исследователь | До P2 |
| G5 | Сопровождается ли реализация | Библиотеки, K2 | Запросить у авторов план выпусков и сопровождающих, проверить лицензии и аудит зависимостей | Ответственный за безопасность | До P2 |
| G6 | Может ли комитет создать выход получателю | Расчёт, K1 | Описать выход из открытой суммы и заранее данных получателем значений и проверить, что они не связывают платежи | Автор ORV-06 | До P2 |
| G7 | Есть ли ключ только для просмотра | Части, K3 | Спросить авторов и проверить, можно ли найти входящие выходы без права расхода и что при этом раскрыто | Автор ORV-06 | До P2 |

<a id="conclusion"></a>

## Выводы

| № | Вывод | Причина | Что изменить |
|---|---|---|---|
| K1 | **не брать** | Строка «Предел сообщения»: нижняя граница 417 280 байт | Либо порог доказательства [192 КиБ](privacy-study.md#budgets) и предел сообщения К3 [N1](../d3/a07-network.md#n1) не меньше настоящего размера (около мегабайта по комментарию авторов, не замер) с делением на части, либо другие параметры доказательства. Второе — уже другая схема |
| K2 | **не брать** | Строка «Предел сообщения»: 405–444 КБ | Поднять порог доказательства [192 КиБ](privacy-study.md#budgets) и предел сообщения К3 не меньше 469 000 байт ([оценка кошелька для четырёх входов](https://github.com/MozagaFoundation/Mozaga/blob/60440e46d7fe/docs/PROTOCOL_V2.md#L1132)) плюс служебные поля или ввести деление доказательства в сообщении |
| K3 | **в прототип, после опытов G1, G2, G3, G7** | В пяти первых строках «несовместим» нет | — |
| K4 | **в прототип, после опытов G1, G2, G3** | В пяти первых строках «несовместим» нет | Чтение истории: восстановление 100 000 выходов нынешним кошельком [превышает порог ОП1](privacy-estimates.md#restore-k4) |

**Выбор.** [ADR 0005](../adr/0005-private-outputs.md#choice) от 27 декабря 2026 года берёт в прототип K3, K4 оставляет запасной.
Шестая строка кандидатов не отклоняет. «Несовместим» по сумме у всех четырёх: [запрет внешних заказов и приложений](a12-protection.md#settlements) остаётся.
Ни один кандидат не имеет независимой оценки постквантовых предпосылок. До неё действует исследовательский режим без реальных средств, без автоматического перехода к открытому переводу ([ТЗ 118](../../Orvion_SRS_RU_v0.1.md#L118)).

### Вне шести строк

- **Одно дерево обязательств.** Все четыре доказывают членство в одном общем дереве или наборе. [A09](../d3/a09-shards.md#private) отводит приватным выходам отдельный раздел, порядок такого дерева при нескольких диапазонах описал [ADR 0005](../adr/0005-private-outputs.md#trees). Прототип это проверит.
- **Смена версии схемы.** Ни один первоисточник не подтверждает, что после смены версии тот же выход даст ту же метку. Прототип не переносит выходы между версиями, пока это не проверено.
- **Бюджет времени K4.** 27,99–29,91 с создания и 0,181–0,189 с проверки, если подтвердятся на H и V, превышают пороги [ОП1](../d4/a19-verification.md#priv) 5 с и 100 мс. Машину авторы не называют, поэтому вердикт пока «нет данных». Оценка — в [отчёте о размерах, времени и утечках](privacy-estimates.md).
- **Молодые репозитории.** Репозитории K2, K3 и K4 на GitHub созданы в ноябре и декабре 2026 года. Срок сопровождения не называет ни один из четырёх кандидатов.

<a id="search"></a>

## Журнал поиска

Дата всех запросов — 25 декабря 2026 года. Поиск — веб-поиск и поиск репозиториев GitHub. Пункт — тот, на котором схема отсеяна; «взята» — вошла в список.

| № | Запрос или источник | Схемы и пункт |
|---:|---|---|
| 1 | `post-quantum confidential transactions protocol hides amount and recipient, open source implementation` | CALLA (а), (г); Opaque (а); mistcash/pq (а), (б); Celar (б) |
| 2 | `post-quantum RingCT lattice-based confidential transactions implementation ePrint MatRiCT+ SMILE` | MatRiCT (г); MatRiCT+ (а); SMILE (г); Gao и др. (г) |
| 3 | `STARK-based private payments post-quantum shielded notes client-side proving open source Rust` | Genoryn взята; Mozaga взята; Hegemon взята; NØNOS (б); siworld (г); Parallax (б), (г); efmopv — копия Genoryn |
| 4 | `Neptune Cash specification Triton VM zero-knowledge STARK UTXO encryption lattice-based KEM addresses neptune-core release` | Neptune взята |
| 5 | `Miden private notes zero-knowledge proof miden-vm ZK not yet private transaction kernel specification 2026`; `Miden VM zero-knowledge not yet implemented lifted STARK hiding salt 2026 issue "zero-knowledge" 0xMiden miden-vm proofs leak witness` | Miden (а) |
| 6 | `Abelian blockchain PQRingCT specification post-quantum privacy stealth address confidential amount github pqringct`; `Abelian ABEL whitepaper PQRingCT specification version lattice-based linkable ring signature Kyber pqabelian.io technical paper`; `"PQRingCT" OR "PQRingCTX" post-quantum ring confidential transaction paper ePrint Abelian protocol specification Liu Yang Wong` | Abelian (в) |
| 7 | `Compact Shielded CSV post-quantum private client-side validation 2026 implementation` | Compact Shielded CSV (г); Shielded CSV (г) |
| 8 | `lattice-based account model confidential payments Lether anonymous Zether post-quantum implementation github`; `Lether ePrint 2026/076 account-based post-quantum private payments implementation code github LaZer` | Lether (г); Anonymous Zether (б); Lattice RingCT v1.0 (г, по запросу 6) |
| 9 | `CALLA post-quantum confidential assets ePrint 2026/3211 recipient privacy lattice implementation` | CALLA (а), (г) |
| 10 | `Quantus network wormhole private transfers amounts visible plonky2 post-quantum` | Quantus (а) |
| 11 | `LaZer library lattice zero-knowledge confidential transaction demo LaBRADOR RingCT code` | Готовой схемы перевода не найдено: LaZer — библиотека |
| 12 | `OtterSec Triton VM soundness vulnerability Neptune Cash 2026 disclosure fix audit`; `Neptune Cash audit Triton VM security audit report 2025 2026`; `Triton VM proof size kilobytes STARK Neptune transaction proof size MB verification time` | Neptune: аудита и замера размера не найдено |
| 13 | `MatRiCT+ post-quantum private blockchain payments stealth address recipient anonymity paper PDF arxiv OR monash`; `Esgin MatRiCT "stealth address" lattice RingCT recipient unlinkability not covered complementary construction Kyber one-time address for lattice confidential transactions` | MatRiCT+ (а): первоисточник о получателе не получен |
| 14 | `docs privacy protocol elliptic curve assumption quantum: Monero RingCT Pedersen commitments not post-quantum getmonero; Penumbra decaf377; Aleo BLS12-377; Aztec BN254 Grumpkin documentation` и первоисточники из таблицы отклонённых | Zcash, Monero, Penumbra, Aztec, Aleo (б) |
| 15 | GitHub: `lether`, `shielded CSV post-quantum`, `SMILE lattice confidential transaction`, `post-quantum shielded pool` | pq-shielded-pool (в) |

**Что не открылось.** `eprint.iacr.org` и `research.monash.edu` ответили 403. Страницы MatRiCT+, MatRiCT, SMILE и Lether на них не прочитаны; статью CALLA прочитали из репозитория.
Поиск не полон: закрытые и неиндексированные работы, не английские источники и схемы без открытого репозитория в нём могли остаться незамеченными.
