# orvion-kls.27: эталоны E01–E08, E13 и E14 в коде

**Результат.** В commit `dd74d24379ca4622b1f53a564105dbab9709f0a9` 18 тестов проводят входы A10 через модель и получают ответы документа. Код модели и документы менять не пришлось.

- **Тесты.** [examples.rs](../../crates/integration-tests/src/examples.rs), по тесту на каждый эталон и на каждую букву E07, E13 и E14.
- **Таблицы.** Строки E01–E06 и E14 тест читает прямо из [A10.4](../../docs/d3/a10-examples.md#answers). Своей копии ответов нет.
- **Порядок.** В E07 · б, E08 и E13 тест сверяет полный список событий с записью, а не только итог.

<a id="edits"></a>

## Правки кода и документа

Правок нет: ответы модели совпали с ручным расчётом. Изменены только тесты и число тестов в `ci/tests.txt`.

## Решения

| Вопрос | Ответ | Почему |
|---|---|---|
| Где лежат тесты | В модуле библиотеки `integration-tests` | Новой цели нет, `ci/graph.py` не меняется |
| Что сверяют у таблицы | Заголовок целиком, номер шага и каждую ячейку | Переставленный столбец или лишняя строка тоже роняет тест |
| Когда D стоит в E08 | В точке 5 на записи итога, до применения у A. В тексте входа остановка названа после применения | Итог для A уже ушёл, итог для B — нет. Порядок записей в журналах тот же |
| Что такое «сутки» в E13 · а | Такты до предела прогона, 5 000 | Времени машины модель не знает |

## Что могут брать следующие задачи

- `table` читает первую таблицу раздела A10.4 и сверяет заголовок. Она подойдёт для E09–E12 и E16–E20.
- `passed` и `Played` дают прогон с вердиктом и журналы после каждого шага.

## Отчёт о проверке

| № | Графа | Ответ |
|---:|---|---|
| 1 | Проверка | E01–E08, E13 и E14, требования TX-01.b и TX-03.c |
| 2 | Итог | Пройдено, У3, этап P0. Гипотезы нет |
| 3 | Не доказано | Эталоны — отдельные примеры. Всех клеток таблиц они не покрывают: список «клетка → тест» даёт orvion-kls.34 |
| 4 | Версия | Commit выше, Rust 1.100.1 из `rust-toolchain.toml`, внешних пакетов 0 |
| 5 | Среда | Машина разработки, macOS на ARM64, и образ [СБ1](../../docs/d2/a18-development.md#toolchain) |
| 6 | Вход | [Входы A10.4](../../docs/d3/a10-examples.md#inputs), записанные строками трассы в [examples.rs](../../crates/integration-tests/src/examples.rs) |
| 7 | Команда | `cargo metadata --locked --format-version 1 \| python3 ci/graph.py`, `cargo fmt --all -- --check`, `cargo build --workspace --locked`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `set -o pipefail; cargo test --workspace --locked 2>&1 \| python3 ci/tests.py`, `python3 -B records/evidence/orvion-w59/check_links.py`, `bash ci/vm.sh` |
| 8 | Ожидалось и получено | Код 0 у всех. Выполнено 469 тестов: в `integration-tests` 126, было 108. Упавших, пропущенных и отфильтрованных 0. `ci/vm.sh` на последнем commit ветки, вместе с этим отчётом: код 0, «ВСЁ СОВПАЛО» |
| 9 | Намеренные ошибки и контроль | [Таблицы](#cells): 544 порчи, пойманы все. [Код](#mutants): 55 порч по одной, эталоны поймали 51. Остальные четыре ловят другие тесты проекта |
| 10 | Измерения | Порога у задачи нет |
| 11 | Пропуски и сбои | Критик нашёл до кода, что черновой вход E08 шёл не в порядке документа. Исправлено. Проверяющий не нашёл блокеров и предложил семь мелочей. Пять внесены: ответ ABORT в E06, момент остановки D в E07 · б и E08, повторы A в E13 · а, комментарий. Две не внесены: их уже проверяют столбцы таблиц |
| 12 | Артефакты | Только файлы в Git |
| 13 | Остаточный риск | Таблицы читают по тексту. Если в документе изменят слова события, тест упадёт, даже когда смысл прежний |
| 14 | Кто | Исполнитель — агент. Проверяющий — другой агент: он прочитал тесты, эталоны и изменение `ci/`. Команд он не запускал. Правки по его замечаниям он отдельно не читал. 26 декабря 2026 года |

## Критерии приёмки

| AC | Свидетельство |
|---|---|
| AC-1 | 18 тестов `e01_…`–`e14_e_…`: 17 проходят через `passed`, `e13_a_…` ждёт `Verdict::Incomplete` и `Failure::Limit` |
| AC-2 | `compare` в тестах E01–E06, [порчи таблиц](#cells) |
| AC-3 | Строки `expect request=` в E01–E04, `e05_the_recipient_refuses`, `e06_a_late_request_after_abort_writes_nothing` |
| AC-4 | `e07_a_the_recipient_repeats_prepared_after_a_stop`, `e07_b_the_decider_stops_before_both_answers`, `e08_the_outcome_survives_the_deadline_and_a_stop` |
| AC-5 | `e13_a_without_a_quorum_nothing_is_decided`, `e13_b_the_answer_is_counted_first_after_the_quorum_returns`, `e13_v_the_height_is_written_first_after_the_quorum_returns` |
| AC-6 | `compete` в шести тестах E14, [порчи таблиц](#cells) |
| AC-7 | [Правки кода и документа](#edits): список пуст |
| AC-8 | `ci/tests.py`: ошибок сверки 0. В `ci/` изменена одна строка `tests.txt` |

<a id="cells"></a>

## Порчи таблиц

В копии дерева по одной меняли каждую ячейку, каждую ячейку заголовка и удаляли каждую строку. Каждая порча уронила хотя бы один тест.

| Раздел | Ячейки | Заголовок | Строки |
|---|---:|---:|---:|
| E01 и E02 | 126 | 9 | 14 |
| E03 и E04 | 126 | 9 | 14 |
| E05 | 81 | 9 | 9 |
| E06 | 81 | 9 | 9 |
| E14 | 36 | 6 | 6 |

<a id="mutants"></a>

## Порчи кода

Назван первый красный тест. Запускали только эталоны, для четырёх выживших — все тесты проекта.

| Порча | Красный тест |
|---|---|
| A считает связанное свободным | `e14_b_the_first_payment_leaves_too_little` |
| CONFLICT как INSUFFICIENT | `e14_b_the_first_payment_leaves_too_little` |
| INSUFFICIENT как CONFLICT | `e14_e_money_on_the_way_cannot_be_spent` |
| Запрет зачисления не видят | `e05_the_recipient_refuses` |
| RECIPIENT как LIMIT | `e05_the_recipient_refuses` |
| На повтор подготовки молчат | `e06_a_late_request_after_abort_writes_nothing` |
| Поздний запрос после ABORT готовят заново | `e06_a_late_request_after_abort_writes_nothing` |
| Зачисление отменяют при COMMIT | `e01_commit_is_applied_by_a_first` |
| Резерв при ABORT списывают | `e03_abort_by_the_deadline_is_applied_by_a_first` |
| Участник отвечает другим итогом | `e01_commit_is_applied_by_a_first` |
| Подготовленный не спрашивает об итоге | `e13_a_without_a_quorum_nothing_is_decided` |
| Срок T не включают | `e13_b_the_answer_is_counted_first_after_the_quorum_returns` |
| Свидетельство учитывают и после срока | Не эталон: `observer::tests::three_hundred_runs_with_faults_are_clean_after_every_step` |
| ABORT на высоте T | `e13_b_the_answer_is_counted_first_after_the_quorum_returns` |
| ABORT по сроку не пишут | `e03_abort_by_the_deadline_is_applied_by_a_first` |
| Отказ считают согласием | `e05_the_recipient_refuses` |
| Отказ назван сроком | `e05_the_recipient_refuses` |
| Срок назван отказом | `e03_abort_by_the_deadline_is_applied_by_a_first` |
| Хватает одного PREPARED | `e01_commit_is_applied_by_a_first` |
| Итог уходит только первому | `e01_commit_is_applied_by_a_first` |
| Итог пишут второй раз | `e07_b_the_decider_stops_before_both_answers` |
| Подготовку просят и у ответивших | Не эталон: `decision::tests::ac5_local_time_repeats_to_those_who_did_not_answer` |
| Итог повторяют и ответившим | Не эталон: `classes::tests::a_point_counts_without_a_record` |
| Запрос подготовки не повторяют | `e07_a_the_recipient_repeats_prepared_after_a_stop` |
| Подготовка не снимает свободное | `e01_commit_is_applied_by_a_first` |
| Подготовка не связывает | `e01_commit_is_applied_by_a_first` |
| Списание не снимает связанное | `e01_commit_is_applied_by_a_first` |
| Возврат не снимает связанное | `e03_abort_by_the_deadline_is_applied_by_a_first` |
| Возврат не даёт свободное | `e03_abort_by_the_deadline_is_applied_by_a_first` |
| Зачисление не даёт свободное | `e01_commit_is_applied_by_a_first` |
| Ожидаемое зачисление уже свободно | `e01_commit_is_applied_by_a_first` |
| Статус до итога — NOT_BOUND | `e01_commit_is_applied_by_a_first` |
| Статус не видит итога | `e01_commit_is_applied_by_a_first` |
| Кворум не теряют | `e13_a_without_a_quorum_nothing_is_decided` |
| Кворум не возвращают | `e13_b_the_answer_is_counted_first_after_the_quorum_returns` |
| Остановка отправляет в любой точке | `e07_a_the_recipient_repeats_prepared_after_a_stop` |
| Остановка не отправляет ничего | `e08_the_outcome_survives_the_deadline_and_a_stop` |
| Уходит не то сообщение | `e08_the_outcome_survives_the_deadline_and_a_stop` |
| Номер записи остановки сдвинут | `e07_a_the_recipient_repeats_prepared_after_a_stop` |
| Запись точки 4 не принята | `e07_a_the_recipient_repeats_prepared_after_a_stop` |
| Память после возврата пуста | `e07_a_the_recipient_repeats_prepared_after_a_stop` |
| Возврат позже на 5 тактов | `e07_b_the_decider_stops_before_both_answers` |
| Возврат раньше срока | `e07_b_the_decider_stops_before_both_answers` |
| После возврата таймеров нет | Не эталон: `leader::tests::a_returned_decider_goes_by_binding_order` |
| Возврат кворума не повторяет работу | `e13_b_the_answer_is_counted_first_after_the_quorum_returns` |
| Порядок отправки B, A | `e01_commit_is_applied_by_a_first` |
| Наблюдатель: подготовка не снимает | `e01_commit_is_applied_by_a_first` |
| Наблюдатель: подготовка не связывает | `e01_commit_is_applied_by_a_first` |
| Наблюдатель: списание не снимает | `e01_commit_is_applied_by_a_first` |
| Наблюдатель: зачисления нет | `e01_commit_is_applied_by_a_first` |
| Наблюдатель: возврата нет | `e03_abort_by_the_deadline_is_applied_by_a_first` |
| Наблюдатель: ожидаемое свободно | `e01_commit_is_applied_by_a_first` |
| Наблюдатель: срез после первого применения | `e01_commit_is_applied_by_a_first` |
| Наблюдатель: срез всегда полный | `e01_commit_is_applied_by_a_first` |
| Наблюдатель: срез меняет стороны | `e01_commit_is_applied_by_a_first` |
