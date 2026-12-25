# orvion-kls.18: ведущий и шаг роли от события до ответа

**Результат.** В commit `146da7b3cdf967613a718a2b2f2d5dbd53bae153` пакет `simulator` получил ведущего, [leader.rs](../../crates/simulator/src/leader.rs), и события с именами трассы, [event.rs](../../crates/simulator/src/event.rs). Один ведущий проводит A, B, D и K по одной очереди. Ответ уходит только после принятой записи. T02 без остановок даёт такты [Z03](../../docs/d4/a19-verification-examples.md#answers) · а: 1, 2, 2, 3, 3, 3, 4, 5.

Отказов ролей, текста трассы, возврата ведущего и вердикта здесь нет: это следующие задачи.

## Что могут брать следующие задачи

- `Leader::new(&Input, Mode)` отказывает до первого шага, если вход просит часть, которой ещё нет: `fault`, `inject` или `point5`.
- `Leader::run` вызывает наблюдателя после каждого шага и даёт причину конца: `Observer`, `Rest` или `Limit`. Действует верхняя. `Leader::open` называет открытые X по ролям.
- `Step` — всё, что видит наблюдатель о шаге. Журналы он получает отдельно, как `&Journal`: неизвестная граница остаётся ошибкой, а не пустым журналом.
- Граница ведущего — закрытый тип `Boundary`: шаг, очередь, судьбы, состояние K. Набор ответивших о применении и отметки остановки A, B и D — память ролей, в границу они не входят.
- Ошибка носителя останавливает роль. Причина стоит в шаге, где она случилась.

## Отчёт о проверке

| № | Графа | Ответ |
|---:|---|---|
| 1 | Проверка | Тесты одного пакета. Требования DEV-03 и DEV-04, проверка Z03 · а, в, г и записи из б |
| 2 | Итог | Пройдено, У3, этап P0. Гипотезы нет |
| 3 | Не доказано | Остановки ролей из входа, закрытый канал, потеря кворума и возврат ведущего. Сумму в пути и срез Z03 · б считает наблюдатель, его ещё нет. Равенство двух прогонов в разных процессах не проверено |
| 4 | Версия | Commit выше, Rust 1.100.1 из `rust-toolchain.toml`, внешних пакетов 0 |
| 5 | Среда | Машина разработки, macOS на ARM64, и образ [СБ1](../../docs/d2/a18-development.md#toolchain) |
| 6 | Вход | Тесты в [tests.rs](../../crates/simulator/src/leader/tests.rs): вход T02 из [примера](../../docs/d4/a19-verification.md#trace), направленные случаи и 300 случайных входов с seed 0–299 |
| 7 | Команда | `cargo metadata --locked --format-version 1 \| python3 ci/graph.py`, `cargo fmt --all -- --check`, `cargo build --workspace --locked`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `set -o pipefail; cargo test --workspace --locked 2>&1 \| python3 ci/tests.py`, `python3 -B records/evidence/orvion-w59/check_links.py`, `bash ci/vm.sh` |
| 8 | Ожидалось и получено | Код 0 у всех. Выполнено 289 тестов, из них в `simulator` 158: 124 прежних и 34 новых. Упавших, пропущенных и отфильтрованных 0, ошибок сверки 0. `ci/vm.sh`: код 0, «ВСЁ СОВПАЛО» на этом commit |
| 9 | Намеренные ошибки и контроль | 39 порч по одной, пойманы все, [таблица](#mutants) |
| 10 | Измерения | Нет: задача сверяет ответы |
| 11 | Пропуски и сбои | Первая редакция тестов пропускала 11 неверных ведущих, их нашёл читатель. Команды 7 и 8 [A18](../../docs/d2/a18-development.md#commands) ждут цели T02 |
| 12 | Артефакты | Только файлы в Git. Журналы команд не сохраняют |
| 13 | Остаточный риск | Каждый шаг копирует всю границу ведущего: на длинных прогонах время растёт быстрее числа шагов. Повторы остановленной роли не удаляют, они выходят пустыми шагами: решает orvion-kls.19 |
| 14 | Кто | Исполнитель — агент. Проверяющий — другой агент, он прочитал первый commit, `10c36c0`. Второй commit отдельно не читали, его тесты проверены порчами. 25 декабря 2026 года |

**Что нашёл читатель.** Нарушений спецификации нет: 11 000 случайных прогонов без отказов входа, его собственная модель очереди. Исправлено по его замечаниям: 11 пробелов в тестах, вход с `fee_base` больше `fee`, паника при пределе от 10 000 шагов, такт и высота выше MAX.

## Критерии приёмки

| AC | Свидетельство |
|---|---|
| AC-1 | `t02_commit_writes_on_the_ticks_of_z03`, `after_a_applies_the_journals_are_two_one_four`, `t02_refusal_aborts_in_seventeen_steps` |
| AC-2 | `a_lost_message_is_repeated_after_twenty_five_ticks`, `the_retry_of_a_closed_operation_does_nothing`. Один повтор на роль и X сверяет помощник `advance` после каждого шага |
| AC-3 | `the_first_refusal_aborts_without_the_second_evidence`, `a_passed_deadline_is_checked_in_binding_order` и два теста T02 по 17 шагов |
| AC-4 | `y1_heights_come_every_ten_ticks`, `an_unrecorded_height_comes_again`, `a_height_below_the_recorded_one_does_not_come_again` |
| AC-5 | Граф — команда 3. `the_observer_stops_the_run`, `the_step_is_finished_only_after_the_observer`, `without_a_record_nothing_is_sent` |
| AC-6 | `a_halted_participant_neither_writes_nor_answers`, `a_halted_decider_takes_no_request`, `a_halted_sender_names_its_state_and_goes_silent` |
| AC-7 | `k_asks_until_both_sides_applied`, `after_an_abort_k_asks_only_the_source`, `a_refused_side_has_not_applied_yet` |
| AC-8 | `a_goes_before_b_when_the_money_goes_back`, `fates_are_drawn_in_the_order_of_numbers` |
| AC-9 | `rest_wins_over_the_limit`, `y1_heights_come_every_ten_ticks`, `the_observer_stops_the_run` |
| AC-10 | `the_answer_to_a_request_row_does_not_reach_k`, `a_request_row_brings_its_own_fee_and_does_not_open_k`, `a_request_row_binds_its_own_fee_base`, `parts_of_later_tasks_are_refused` |
| AC-11 | `the_first_two_steps_match_the_document`, `every_message_name_is_in_the_document` |
| AC-12 | `the_same_input_gives_the_same_steps` |
| AC-13 | `a_lost_applied_repeats_the_outcome_to_that_side_only` |
| AC-14 | `the_labels_match_the_document` |

`random_runs_agree_with_a_queue_rebuilt_from_steps` строит очередь заново из шагов и журналов. Она сверяет такт, номер, причину и имя каждого события, один итог на X, одно применение на сторону и неизменную сумму денег.

<a id="mutants"></a>

## Намеренные ошибки

У каждой порчи назван один красный тест, у многих их больше. «Случайные» — `random_runs_agree_with_a_queue_rebuilt_from_steps`.

| Порча | Красный тест |
|---|---|
| Проверку итога ставит только последнее свидетельство | `the_first_refusal_aborts_without_the_second_evidence` |
| Порядок X по имени, а не по привязке | `a_passed_deadline_is_checked_in_binding_order` |
| Срок прошёл уже на высоте T | `a_passed_deadline_is_checked_in_binding_order` |
| Проверка на такт позже | `t02_commit_writes_on_the_ticks_of_z03` |
| Проверка и для X с итогом | Случайные |
| Второй повтор при живом первом | 23 теста |
| A и B не повторяют после своего повтора | Случайные |
| X у D закрыта после одного ответа | Случайные |
| Ответившие о применении не помнятся | `a_lost_applied_repeats_the_outcome_to_that_side_only` |
| K открыта до подачи | `a_request_row_brings_its_own_fee_and_does_not_open_k` |
| Явная высота повторяется и после записи | `a_height_below_the_recorded_one_does_not_come_again` |
| Y1 повторяет незаписанную высоту через такт | `an_unrecorded_height_comes_again` |
| Высоты получают номера раньше строк `request` | Случайные |
| Граница меняется до ответа наблюдателя | `the_observer_stops_the_run` |
| Память меняют до записи носителя | `without_a_record_nothing_is_sent` |
| Остановка не помнится: A, B, D, K, четыре порчи | Три теста AC-6 |
| Остановленная K подаёт | `a_halted_sender_names_its_state_and_goes_silent` |
| Ответ на строку доходит до K | `the_answer_to_a_request_row_does_not_reach_k` |
| Комиссия строки из операции | `a_request_row_brings_its_own_fee_and_does_not_open_k` |
| База строки из её комиссии | `a_request_row_binds_its_own_fee_base` |
| STATUS строки с действующей картой или всегда с разрешением, две порчи | `every_message_name_is_in_the_document` |
| Сторона отвечает «применён» по подготовке или по отказу, две порчи | `a_refused_side_has_not_applied_yet` |
| Предел раньше покоя, такт предела не выполняют, две порчи | `rest_wins_over_the_limit` |
| Места A и B переставлены, судьба до упорядочивания, две порчи | `a_goes_before_b_when_the_money_goes_back` |
| Вторая копия не попала в очередь | Случайные |
| Причина шага: прежний шаг, пустая у внутренних событий, пустая с шага 5, три порчи | Случайные |
| Отказ разрешения назван FORM | `every_message_name_is_in_the_document` |
| Вход с `fault` или с пределом 10 000 шагов принят, две порчи | `parts_of_later_tasks_are_refused` |
| База больше комиссии принята | `a_fee_base_above_the_fee_is_refused` |
