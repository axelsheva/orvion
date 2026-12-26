# orvion-kls.26: сокращение трассы до минимальной

**Результат.** В commit `b2926e544b003fc8d86b921a2a856962d24b137c` команда `shrink <файл>` сокращает трассу сбоя, пока сбой остаётся тем же, и сохраняет обе трассы. Пример Z09 сокращён до ответа Z09 · г. Настоящий прогон с двумя операциями, запросом, двумя решениями и тремя отказами сокращён до одной операции, потери кворума и одного потерянного сообщения. Без любого из двух последних сбой другой.

- **Сокращение.** [shrink.rs](../../crates/integration-tests/src/shrink.rs) пробует входы без одного элемента и после удачи начинает сначала.
- **Сбой.** [verdict.rs](../../crates/integration-tests/src/verdict.rs) называет сбой прогона: код, роль, запись и клетку или причину без кода.
- **Команда.** [runs.rs](../../crates/integration-tests/src/runs.rs) повторяет файл, сокращает его и сохраняет трассы.

## Решения

| Вопрос | Ответ | Почему |
|---|---|---|
| Что такое тот же сбой, если кода нет | Одна из четырёх причин: предел, нет ожидаемой остановки или кода, открытая X, нет факта | Документ называл только сбой с кодом |
| Когда «нет факта» — тот же сбой | Та же строка `expect` и то же, что было вместо него | Остатки в `expect X=` посчитаны по всему прогону: без этого разные сбои слились бы |
| Какие операции не пробуют | Единственную. При «нет факта» — ещё ту, что посчитана в `result` другой X | По той же причине |
| Куда уходят обычные решения | Их строки убирают до первой попытки | Повтор даёт ту же судьбу, а неиспользованная строка мешала бы попыткам |
| Код `shrink` | Код минимальной трассы, 1 или 2. Если сокращать нечего — 3 | Как у других команд |

Правила записаны в A19: [сокращение](../../docs/d4/a19-verification.md#shrink), [команды](../../docs/d4/a19-verification.md#commands).

## Что могут брать следующие задачи

- `Run::failure` есть у каждого прогона: по нему узнают тот же сбой.
- `shrink::minimal` получает вход и функцию «вход → сбой». Так подставляют намеренный дефект.

## Отчёт о проверке

| № | Графа | Ответ |
|---:|---|---|
| 1 | Проверка | Z09 и тесты команды `shrink` |
| 2 | Итог | Пройдено, У3, этап P0. Гипотезы нет |
| 3 | Не доказано | Что короче трассы нет: метод этого не обещает. На сбоях настоящего дефекта команду ещё не запускали: их вносит orvion-kls.36 |
| 4 | Версия | Commit выше, Rust 1.100.1 из `rust-toolchain.toml`, внешних пакетов 0 |
| 5 | Среда | Машина разработки, macOS на ARM64, и образ [СБ1](../../docs/d2/a18-development.md#toolchain) |
| 6 | Вход | Тесты [сокращения](../../crates/integration-tests/src/shrink.rs), [вердикта](../../crates/integration-tests/src/verdict/tests.rs) и [программы](../../crates/integration-tests/tests/p0.rs) |
| 7 | Команда | `cargo metadata --locked --format-version 1 \| python3 ci/graph.py`, `cargo fmt --all -- --check`, `cargo build --workspace --locked`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `set -o pipefail; cargo test --workspace --locked 2>&1 \| python3 ci/tests.py`, `python3 -B records/evidence/orvion-w59/check_links.py`, `bash ci/vm.sh` |
| 8 | Ожидалось и получено | Код 0 у всех. Выполнен 451 тест: в `integration-tests` 108, было 99, в цели `p0` 18, было 15. Упавших, пропущенных и отфильтрованных 0. `ci/vm.sh` на последнем commit ветки, вместе с этим отчётом: код 0, «ВСЁ СОВПАЛО» |
| 9 | Намеренные ошибки и контроль | 62 порчи по одной. Поймана 61, [таблица](#mutants). Последняя, «номер сдвигают и своей ушедшей строкой», равносильна верному коду: ответ этой строки уходит вместе с ней. В первом круге выжили ещё две: для `fault process` добавлен тест, вторая показала лишнее условие в коде, его убрали |
| 10 | Измерения | Порога у задачи нет. Входы seed 1, 7 и 417 с пределом 60 шагов сокращены за 0,2–0,4 с, попыток от 96 до 164 |
| 11 | Пропуски и сбои | Критики нашли до кода, что «нет факта» склеивает разные сбои. Исправлено |
| 12 | Артефакты | Только файлы в Git. Трассы тестов строит та же команда |
| 13 | Остаточный риск | В покое неиспользованное решение делает попытку «недействительной», и её отменяют. Трасса тогда может остаться длиннее, чем нужно, но сбой в ней тот же |
| 14 | Кто | Исполнитель — агент. Проверяющий — другой агент: он прочитал код, тесты, A19 и изменение `ci/`. Команд он не запускал. Правки по его замечаниям он отдельно не читал. 25 декабря 2026 года |

## Критерии приёмки

| AC | Свидетельство |
|---|---|
| AC-1 | `z09_answers`, `a_failure_with_one_difference_is_another_failure`, `a_failure_names_the_step_but_not_its_number_or_operation`, `a_failure_without_a_code_has_its_own_name`, `a_missing_fact_is_told_by_what_was_there_instead` |
| AC-2 | `z09_answers`, `the_order_starts_again_after_a_success` |
| AC-3 | `answers_leave_with_their_requests`, `an_operation_counted_in_a_result_stays`, `an_unreadable_attempt_does_not_run` |
| AC-4 | `nothing_is_shrunk_without_a_failure_that_repeats`, `a_wrong_command_line_runs_nothing` |
| AC-5 | `a_real_failure_is_shrunk_and_both_traces_repeat_it` |
| AC-6 | `a_minimal_trace_stays_the_same` |
| AC-7 | `a_minimal_trace_stays_the_same`, `a_real_failure_is_shrunk_and_both_traces_repeat_it`, `a_failed_trace_is_saved_before_the_output` |
| AC-8 | A19, `ci/tests.py` |

<a id="mutants"></a>

## Намеренные ошибки

У многих порч красных тестов больше, чем названо.

| Порча | Красный тест |
|---|---|
| Обычные решения не убирают | `a_minimal_trace_stays_the_same` |
| Не читают попытку | `an_operation_counted_in_a_result_stays` |
| Любой сбой подходит | `a_real_failure_is_shrunk_and_both_traces_repeat_it` |
| Удач не считают | `a_real_failure_is_shrunk_and_both_traces_repeat_it` |
| Попыток не считают | `a_real_failure_is_shrunk_and_both_traces_repeat_it` |
| Операции с первой | `a_real_failure_is_shrunk_and_both_traces_repeat_it` |
| Единственную операцию трогают | `a_minimal_trace_stays_the_same` |
| Чужой result не держит | `an_operation_counted_in_a_result_stays` |
| Держит и свой result | `an_operation_counted_in_a_result_stays` |
| Держит при любом сбое | `an_operation_counted_in_a_result_stays` |
| Остановки не пробуют | `a_minimal_trace_stays_the_same` |
| Кворум не пробуют | `a_minimal_trace_stays_the_same` |
| Каналы не пробуют | `a_real_failure_is_shrunk_and_both_traces_repeat_it` |
| Решения раньше отказов | `a_real_failure_is_shrunk_and_both_traces_repeat_it` |
| Отказы раньше запросов | `a_real_failure_is_shrunk_and_both_traces_repeat_it` |
| Решения не пробуют | `a_real_failure_is_shrunk_and_both_traces_repeat_it` |
| Запросы операции остаются | `answers_leave_with_their_requests` |
| Решения операции остаются | `answers_leave_with_their_requests` |
| Expect операции остаются | `answers_leave_with_their_requests` |
| Номера не сдвигают | `answers_leave_with_their_requests` |
| Ответ остаётся | `answers_leave_with_their_requests` |
| Другую трассу не видят | `nothing_is_shrunk_without_a_failure_that_repeats,` |
| Пустой ход — другая трасса | `a_failed_trace_is_saved_before_the_output` |
| Сокращают в розыгрыше | `a_real_failure_is_shrunk_and_both_traces_repeat_it` |
| О пройденном молчат | `nothing_is_shrunk_without_a_failure_that_repeats` |
| Причину не пишут | `nothing_is_shrunk_without_a_failure_that_repeats` |
| Исходную пишут всегда | `a_minimal_trace_stays_the_same` |
| Исходную не пишут | `a_failed_trace_is_saved_before_the_output` |
| Минимальную пишут дважды | `a_minimal_trace_stays_the_same` |
| Код 0 у сокращения | `a_minimal_trace_stays_the_same` |
| Сумма исходной | `a_minimal_trace_stays_the_same` |
| Строка исходной | `a_real_failure_is_shrunk_and_both_traces_repeat_it` |
| Сохраняют исходную дважды | `a_failed_trace_is_saved_before_the_output` |
| Подсказка без shrink | `a_wrong_command_line_runs_nothing` |
| Shrink как replay | `a_minimal_trace_stays_the_same` |
| Роль не та | `a_failure_names_the_step_but_not_its_number_or_operation` |
| Запись теряют | `a_failure_names_the_step_but_not_its_number_or_operation` |
| Клетку теряют | `a_failure_names_the_step_but_not_its_number_or_operation` |
| Предел как открытая X | `a_failure_without_a_code_has_its_own_name` |
| Нет ожидаемого как предел | `a_failure_without_a_code_has_its_own_name` |
| У пройденного есть сбой | `a_failure_without_a_code_has_its_own_name` |
| Пройден со сбоем в покое | `nothing_is_shrunk_without_a_failure_that_repeats` |
| Неиспользованное со сбоем | `nothing_is_shrunk_without_a_failure_that_repeats` |
| Недействительный со сбоем | `a_failure_without_a_code_has_its_own_name` |
| Сверка оставляет сбой | `a_failure_without_a_code_has_its_own_name` |
| Факт — последний | `a_missing_fact_is_told_by_what_was_there_instead` |
| Номер запроса остаётся | `a_missing_fact_is_told_by_what_was_there_instead` |
| Строку запроса теряют | `a_missing_fact_is_told_by_what_was_there_instead` |
| Ответ на любую строку | `a_missing_fact_is_told_by_what_was_there_instead` |
| Первый ответ, а не другой | `a_missing_fact_is_told_by_what_was_there_instead` |
| Верный итог без чисел | `a_missing_fact_is_told_by_what_was_there_instead` |
| Без остатков | `a_missing_fact_is_told_by_what_was_there_instead` |
| Без числа записей | `a_missing_fact_is_told_by_what_was_there_instead` |
| Другой итог теряют | `a_missing_fact_is_told_by_what_was_there_instead` |
| Ответ на op теряют | `a_missing_fact_is_told_by_what_was_there_instead` |
| Клетка без X теряется | `a_failure_names_the_step_but_not_its_number_or_operation` |
| Открытая X не важна | `a_failure_without_a_code_has_its_own_name` |
| Запросы не пробуют | `the_order_starts_again_after_a_success` |
| Fault process пробуют | `the_order_starts_again_after_a_success` |
| Отказы вида с последнего | `the_order_starts_again_after_a_success` |
| Минимальную не пишут | `a_minimal_trace_stays_the_same` |
