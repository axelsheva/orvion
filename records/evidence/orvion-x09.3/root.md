# Корень состояния: деревья и хеш (проверено 2026-12-26)

## Деревья

1. Двоичное дерево по отсортированным парам (RFC 9162 §2.1.1: лист H(0x00||d), узел H(0x01||l||r), разбиение по наибольшей степени двойки; разделение доменов нужно против второго прообраза) https://www.rfc-editor.org/rfc/rfc9162.html
   - Порядок: не зависит после сортировки. Наличие: путь O(log n). Отсутствие: два соседних листа + индексы и размер дерева в обязательстве (конструкция наша; RFC даёт только inclusion/consistency).
   - Изменение значения O(log n) при хранении узлов; вставка/удаление сдвигает листья, до O(n).
   - Атака: дублирование последнего листа, CVE-2012-2459 https://github.com/bitcoin/bitcoin/blob/master/src/consensus/merkle.cpp (страница NVD отдала пустой текст). RFC-разбиение не дублирует.
   - crate: ct-merkle 0.3.0 (2026-05-23, MIT/Apache; RFC 6962, append-only), rs_merkle 1.5.0 (2025-02-24, MIT/Apache; без доказательств отсутствия - по описанию, исходник не читался).
2. Разреженное 256 уровней, сжатое: sparse-merkle-tree 0.6.1 (nervos, MIT, релиз 2022-11-22). Нулевые поддеревья сворачиваются (MERGE_NORMAL / MERGE_ZEROS, src/merge.rs). Открыты PR #63, #65, #66 (2026-12-24): проверка siblings, повторные ключи, длины в C-верификаторе https://github.com/nervosnetwork/sparse-merkle-tree/pulls . Спецификации кроме README/кода не найдено. Caching/non-membership: eprint 2016/683 (403, не прочитано).
3. JMT: jmt 0.12.0 (crates 2025-10-28, Apache-2.0; последний push 2026-01-07), зависит от digest/sha2 0.10, borsh, serde.
   - Хеши: internal = H("JMT::IntrnalNode"||L||R), leaf = H("JMT::LeafNode"||key_hash||value_hash), пустое = 32 байта "SPARSE_MERKLE_PLACEHOLDER_HASH__" (src/types/proof.rs#L23-L24, #L77, #L152; lib.rs#L149). Поддерево с одним листом заменяется листом -> корень зависит только от множества пар (вывод из конструкции).
   - Доказательства наличия и отсутствия: verify_existence / verify_nonexistence, не более 256 siblings https://github.com/penumbra-zone/jmt/blob/v0.12.0/src/types/proof/definition.rs#L102-L200
   - Цена: O(глубины), ожидаемо ~log2 n для хешированных ключей; ключи H(key) защищают от подбора глубоких путей.
   - Описание: бумага Diem https://developers.diem.com/papers/jellyfish-merkle-tree/2021-01-14.pdf (../src/papers/jmt.pdf; текст извлечён плохо). Байтовой спецификации вне кода не найдено. Аудит: не установлено.
4. Merkle Patricia: alloy-trie 0.9.9 (2026-10-27, MIT/Apache), cita_trie 6.0.2. Узлы branch(17)/extension/leaf, RLP + Keccak-256; детерминирован; ключи secure trie хешируются https://ethereum.org/en/developers/docs/data-structures-and-encoding/patricia-merkle-trie/ ; формальная спецификация - Yellow Paper, приложение D (не открывалось). Отсутствие: alloy verify_proof с expected_value=None (src/proof/verify.rs). Вторая реализация самая громоздкая.
- GitHub advisory DB (ecosystem rust) по jmt, sparse-merkle-tree, rs_merkle, alloy-trie, ct-merkle: записей не выдала. Это не аудит.
- Прочее: nomt 1.0.5, monotree 0.4.0 - не изучались.

## Хеш

- NIST IR 8547 (Oct 2026), таблица 8: SHA-256 и SHA-512/256: коллизии 128 бит (категория 2), прообраз 256 (категория 5); SHA3-256 то же; SHAKE128 128/128 (кат. 2/2); SHAKE256 256/256 (кат. 5/5). https://nvlpubs.nist.gov/nistpubs/ir/2026/NIST.IR.8547.pdf
- Категории: https://csrc.nist.gov/projects/post-quantum-cryptography/post-quantum-cryptography-standardization/evaluation-criteria/security-(evaluation-criteria)
- Квантовые коллизии: CNS Õ(2^(2n/5)) с малой квантовой памятью https://eprint.iacr.org/2017/847 (по поиску, PDF не открывался); BHT 2^(n/3) требует большой QRAM.
- BLAKE3: цель 128 бит для прообраза и коллизий, спецификация авторов §4.1 https://github.com/BLAKE3-team/BLAKE3-specs/blob/master/blake3.pdf ; квантовой оценки у авторов не найдено (слова quantum в тексте нет); не стандарт NIST.
- Стандарты: SHA-2 FIPS 180-4, SHA-3/SHAKE FIPS 202 (https://nvlpubs.nist.gov/nistpubs/FIPS/NIST.FIPS.202.pdf, таблица 4).
- Аппаратно (по backends crate): sha2 0.11.3 (MIT/Apache): SHA-256 x86 SHA-NI, arm64 sha2; SHA-512(/256) arm64 (feature sha3), x86 только AVX2 (инструкции x86 SHA512 в crate не используются). sha3 0.12.0 + keccak 0.2.4: arm64 SHA3 инструкции; x86 только SIMD. blake3 1.8.9 (CC0/Apache): SIMD SSE/AVX2/AVX-512/NEON, спец. инструкций нет; сборка по умолчанию вызывает C-компилятор, feature pure отключает C/asm (NEON на aarch64 - C intrinsics).
- Контрольные суммы журнала: crc32c 0.6.9, crc32fast 1.5.6, xxhash-rust 0.8.21.
