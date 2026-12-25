# orvion-kls.8: состояние A, B и D из принятых записей

**Результат.** В commit `d6d002d55cf7a3585b12c351a2f08203b13fc1ed` пакет `ledger` получил содержание десяти видов записей, начальное состояние ролей, предложение записи и свёртку принятого префикса. Выбора перехода по событию и проверок A10 в этом коде нет.

Контракт — [виды записей](../../docs/d2/records.md#kinds), [порядок до ответа](../../docs/d2/a11-data.md#a11-2), [остатки](../../docs/d3/a10-ledger.md#balances) и [префиксы C1](../../docs/d2/recovery.md#cuts).

## Что могут брать следующие задачи

- `record`: `Record { owner, seq, prev, content }`, `Record::read(строка журнала, содержание)`, `Content` с десятью вариантами, `Binding`, `Balances`, `Hold`, `Posting`, `Verdict`, `Basis`, `Denial`, `Status`. Поля открыты для чтения.
- `state`: `Ledger::participant`, `Ledger::decider`, `propose` (состояние не меняет), `accept` (один принятый переход и ответ), `recover` (префикс), `owner`, `position`, `role`. Состояние — `Participant` или `Decider`, у D сохранённый ответ даёт `saved(key)`. Остановка — `Stop`.

## Проверка

Среда: macOS 27.3, arm64, `rustc 1.100.1` (20ddd0171), `cargo 1.100.1`. Это не образ [СБ1](../../docs/d2/a18-development.md#toolchain). Команды выполнены из корня дерева.

| Команда | Ответ |
|---|---|
| `cargo fmt --all -- --check` | Код 0 |
| `cargo build --workspace --locked` | Код 0 |
| `cargo clippy --workspace --all-targets --locked -- -D warnings` | Код 0 |
| `cargo metadata --locked --format-version 1 \| python3 ci/graph.py` | Пакетов 4, прямых связей 6, внешних пакетов 0, ошибок 0 |
| `cargo test --workspace --locked 2>&1 \| python3 ci/tests.py` | Пройдено 60, упало 0, пропущено 0, ошибок сверки 0. Из них в `ledger` 22: 21 тест и прежний пустой |

## Критерии приёмки

| AC | Ответ | Тесты |
|---|---|---|
| AC-1 | Выполнен | `ac1_*`: по тесту на вид. EVIDENCE — PREPARED и отказ RECIPIENT в одном тесте |
| AC-2 | Выполнен | `ac2_balances_of_every_cut`: 26 строк четырёх ветвей. Остатки взяты из таблиц документа |
| AC-3 | Выполнен | `ac3_no_state_and_no_answer_before_acceptance`. `propose` берёт состояние только на чтение, ответ даёт только `accept` |
| AC-4 | Выполнен | `ac4_a_broken_prefix_stops_the_role`, `ac4_every_kind_of_another_role_stops`, `ac4_an_unknown_kind_stops_the_role` |
| AC-5 | Выполнен | `ac5_types_is_the_only_direct_dependency` и команда сверки графа |
| AC-6 | Выполнен | `ac6_transfer_from_b_to_a_with_a_fee` |
| AC-7 | Выполнен | `ac7_saved_answers_after_d6`, `ac7_a_later_height_leaves_the_saved_answer`, `ac7_replay_key_is_busy_then_spent_or_free` |

## Намеренные ошибки и контроль

Тесты написаны после кода, поэтому их силу проверили порчей. Семь порч подали одним прогоном `cargo test -p ledger --locked`: пройдено 14, упало 8. Потом код вернули.

| Порча | Кто поймал |
|---|---|
| Нет проверки предшественника | `ac4_a_broken_prefix_stops_the_role` |
| ABORT не возвращает сумму в свободный остаток | `ac2_balances_of_every_cut` |
| ABORT не освобождает `replay_key` | `ac7_replay_key_is_busy_then_spent_or_free` |
| Отказ записан как PREPARED | `ac1_evidence_keeps_participant_verdict_and_height` |
| Новая высота переписывает сохранённые ответы | `ac7_a_later_height_leaves_the_saved_answer`, `ac7_saved_answers_after_d6` |
| Начисление и сжигание перепутаны | `ac6_transfer_from_b_to_a_with_a_fee` |
| Вторая секция зависимостей | `ac5_types_is_the_only_direct_dependency` |

Тест AC-3 порчей не проверен: изменить состояние из `propose` не даёт его сигнатура.

## Решения

- Участник записей PREPARE, REFUSE и APPLY — это владелец записи. Отдельного поля нет, поэтому разойтись им не с чем.
- Ответы BIND и LINK («X принята») и ответы PREPARE, REFUSE, APPLY следуют из вида и содержания. Постоянное значение в записи не хранится.
- Итог RESULT следует из основания, итог APPLY — из проводки.
- «Основание PREPARED» — сама запись подготовки. Отдельной ссылки в ней нет.
- «Неизменённые остатки» лежат в REFUSE и сверяются с состоянием.
- Кроме случаев AC-4 роль останавливает запись, которая противоречит префиксу: вторая запись одного факта (привязка, ключ обращения, свидетельство, итог, подготовка, занятый `replay_key`), проводка не той суммы, что связала эта X, отрицательный остаток, высота не по порядку. Это [дефект внутри принятого префикса](../../docs/d2/recovery.md#restart), а не проверки A10.
- Остатков по заказу и залога в состоянии нет: в P0 они [не появляются](../../docs/d4/a19-verification.md#p0-out).

## Не доказано

- `ci/vm.sh` на образе СБ1 не запускали. По заданию его выполняют один раз на сведённой ветке.
- Свёртка не проверяет полномочия и правила A10: срок свидетельства, основание итога против учтённых свидетельств, `position` и `height` в READ, доли комиссии в проводке. Их выбирают переходы, а сверяют эталон и наблюдатель.
- Поиск по D15 и чтение кода другим агентом не делали.
