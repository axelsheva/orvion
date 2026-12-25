# orvion-kls.22: независимый последовательный эталон и корень

**Результат.** В commit `8fda633` пакет `integration-tests` получил [последовательный эталон](../../crates/integration-tests/src/reference.rs). Он сам считает остатки, расход ключей и [корень](../../docs/d2/records.md#root), а переходы `ledger` не вызывает.

## Отчёт о проверке

| № | Графа | Ответ |
|---:|---|---|
| 1 | Проверка | Тесты эталона по восьми критериям задачи. Требования [DEV-05](../../docs/d1/register.md#r-dev-05), [INV-02](../../docs/d1/register.md#r-inv-02). Сам эталон применит T02 в orvion-kls.30 |
| 2 | Итог | Пройдено, этап P0. Гипотезы нет |
| 3 | Не доказано | Эталон не сравнивали с прогоном ролей: правил и прогона на этой ветке нет. Журналы тестов собраны руками и не проходили свёртку `ledger`. Порядок для нескольких комитетов, байты и хеш корня — P1. `ci/vm.sh` на x86-64 не запускали. Поиск по D15 не делали |
| 4 | Версия | Commit выше, Rust 1.100.1, внешних пакетов 0. SHA-256 программ нет: проверка исполняет только тесты. Набора подписей нет |
| 5 | Среда | Машина разработки: macOS 27.3, `aarch64-apple-darwin`, `rustc` 1.100.1, `cargo` 1.100.1, `rustfmt` 1.11.0, `clippy` 0.1.100. Это не образ [СБ1](../../docs/d2/a18-development.md#toolchain). Сети, узлов и часов нет |
| 6 | Вход | [Тесты эталона](../../crates/integration-tests/src/reference/tests.rs): начальные остатки, намерения, пары комиссии и записи в коде. Seed, файла опыта и сбоев нет |
| 7 | Команда | Команды 4–6 и 9 [A18](../../docs/d2/a18-development.md#commands): `cargo fmt --all -- --check`, `cargo build --workspace --locked`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo test --workspace --locked 2>&1 \| python3 ci/tests.py` |
| 8 | Ожидалось и получено | Команды 4–6: код 0. Команда 9: пройдено 168, упало 0, пропущено 0, ошибок сверки 0. Из них в `integration-tests` 30, тестов эталона 18. Числа по документам — в таблице критериев |
| 9 | Намеренные ошибки и контроль | Десять порч, пойманы все. [Таблица](#defects) ниже |
| 10 | Измерения | Нет: проверка сравнивает ответы, а не время |
| 11 | Пропуски и сбои | Пропусков нет. До первого commit: 12 новых тестов были красными на пустых функциях. Поиск AC-1 нашёл имя документа `a10-ledger.md` в комментариях, теперь тест пропускает только это имя. В `c7d941e` эталон брал намерение из привязки D, исправлено в `a6edcf0`. Чтение другим агентом нашло в `a6edcf0` четыре дефекта: комиссию и базу брали из записи роли без сверки, перевод на то же право терял деньги без ошибки, отказ по уже подготовленной X проходил, два исключения своей X не проверял ни один тест. Все четыре исправлены в `8fda633`: четыре новых теста сначала были красными |
| 12 | Артефакты | Код и тесты в Git. Выводы прогонов и порч не сохранены |
| 13 | Остаточный риск | Если вход предлагает для X две пары, эталон примет любую из них и не сравнит пару участника с парой в привязке D: `check_refusal` журнала D не получает. Повторный BIND той же X после её итога эталон принял бы как новый. APPLY без подготовки проверка отказа чужой X пропускает. Такие наборы должны находить проверки наблюдателя |
| 14 | Кто | Исполнитель — агент. Код `a6edcf0` прочитал другой агент, его замечания приняты. Повторного чтения `8fda633` в этом отчёте нет. 25 декабря 2026 года |

## Критерии приёмки

Имена тестов — из модуля `reference::tests`.

| AC | Ответ | Свидетельство |
|---|---|---|
| AC-1 | Да | `ac1_the_reference_names_only_record_types` читает исходный текст и находит шесть видов чужого упоминания. `ac1_a_broken_apply_sum_changes_nothing` |
| AC-2 | Да | `ac2_c1_commit_and_abort`: [C1](../../docs/d1/answers.md#c1), 75 и 32 при COMMIT, 100 и 7 при ABORT |
| AC-3 | Да | `ac3_every_reason_true_and_false`: REPLAY, CONFLICT, INSUFFICIENT, RECIPIENT, LIMIT по [порядку строк](../../docs/d3/a10-ledger.md#limits). `the_limit_counts_reserved_and_accrued`, `a_refusal_of_a_recorded_x_is_an_error` |
| AC-4 | Да | `ac4_c1_roots_after_commit`: пример словаря |
| AC-5 | Да | `ac5_a_total_above_max`: сумма 1 999 999 999 997 |
| AC-6 | Да | `ac6_m3_fee`: [f = 14, база 11](../../docs/d3/a10-ledger.md#fee), m = 2 500. A: 7 486, начислено 9, сожжено 5 |
| AC-7 | Да | `ac7_commit_without_funds_or_above_the_limit`: ошибки `Funds(X)` и `Limit(X)` на границе |
| AC-8 | Да | `ac8_an_abort_and_open_holds_leave_no_trace_in_the_root` |

Независимость от записей роли проверяют `a_wrong_intent_in_the_records_changes_nothing`, `a_fee_that_the_input_does_not_offer_is_an_error` и `a_fee_in_m1_is_an_error`. Перевод [на то же право](../../docs/d3/a10-ledger.md#same-right) — `a_transfer_to_the_same_right_is_an_error`.

<a id="defects"></a>

## Намеренные ошибки

Порчи 1–4 сделаны на `c7d941e`, порча 5 — на `a6edcf0`, после этого их не повторяли. Порчи 6–10 — на `8fda633`. Порчи 3 и 4, а также 8 и 9 внесли парами, каждый красный тест относится к своей порче.

| Порча | Красный тест |
|---|---|
| Сжигание округляют вверх | `ac6_m3_fee`, `the_limit_counts_reserved_and_accrued` |
| REPLAY называют только при достаточных деньгах | `ac3_every_reason_true_and_false` |
| Предел получателя без m | `ac7_commit_without_funds_or_above_the_limit` |
| `pending_credit` попал в корень | `ac8_an_abort_and_open_holds_leave_no_trace_in_the_root` |
| Намерение берут из записи, а не из входа | `a_wrong_intent_in_the_records_changes_nothing` |
| Комиссию не сравнивают с `fee_limit` | `a_fee_that_the_input_does_not_offer_is_an_error` |
| Пару комиссии не ищут во входе | `a_fee_that_the_input_does_not_offer_is_an_error` |
| Перевод на то же право не отвергают | `a_transfer_to_the_same_right_is_an_error` |
| Связанное получателя занимает `replay_key` A | `ac3_every_reason_true_and_false` |
| Отказ по уже записанной X не отвергают | `a_refusal_of_a_recorded_x_is_an_error` |

## Решения

Это решения агента там, где задача и документ молчат.

- Намерения эталон получает отдельным входом `Start::intents`, как в [шагах эталона](../../docs/d3/a10-ledger.md#reference). Из привязки он берёт X, комиссию и базу.
- Пару комиссии и базы эталон принимает, только если она есть в `Start::fees` для этой X и комиссия не выше `fee_limit`. Пар несколько, потому что строка `op` и строки `request` с той же суммой [входа](../../docs/d4/a19-verification.md#input) могут назвать разные. [Другая сумма](../../docs/d4/a19-verification.md#request-rule) — другое намерение.
- Отказ по X отвергается, если у участника уже есть PREPARE, REFUSE или APPLY по ней: по [таблице участника](../../docs/d3/a10-ledger.md#participant) новой записи тогда нет.
- Числа подготовки и суммы проводок эталон не читает. Из APPLY он берёт только вид проводки: COMMIT или ABORT.
- `total()` складывает свободное, связанное и начисленную комиссию. Сожжённое и ожидаемое зачисление в сумму не входят.

## Для следующих задач

- Функции для orvion-kls.23: `expected`, `check_refusal`, `root`. Типы: `Start` (`free`, `intents`, `fees`, `no_credit`), `Expected`, `Spent`, `Error`, `Key`, `Value`, `Root`. Ошибки `Error`: `Unbound`, `NoIntent`, `Fee`, `SameRight`, `Repeat`, `Funds`, `Limit`, `Refusal`, `NotRefusal`.
- orvion-kls.23 называет пакет `simulator`, а [`simulator` не зависит от `integration-tests`](../../docs/d2/a18-development.md#layout). Наблюдатель, который вызывает эталон, должен жить в `integration-tests` или получать ожидаемое от вызывающего.
