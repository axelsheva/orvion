# orvion-kls.21: остановка всего процесса и возврат ведущего

**Результат.** В commit `70eaa5e06a9bb76d842293583ca38a47a032dd01` [ведущий](../../crates/simulator/src/leader.rs) исполняет строку `fault process=<n>`. Процесс падает в шаге n после работы роли и до отметки ведущего. Роли собирают состояние из журналов, прерванный шаг подают снова, затем A, B и D выполняют «Перезапуск» раньше очереди. Второй записи нет.

Остановка на каждом шаге трёх ветвей T02 в обеих очередностях даёт те же итоги, остатки, корень и число записей применения, что целый прогон.

Вердикта, кодов выхода и намеренной подачи здесь нет: это orvion-kls.24. Матрица остановок с числом случаев — orvion-kls.31.

## Решения

| Вопрос | Ответ | Почему |
|---|---|---|
| В какой точке шага падает процесс | После работы роли, до отметки ведущего | Так задан ответ Z05 · д. Остановка раньше записи равна шагу без остановки |
| Где помнят, что остановка сработала | Нигде: её наносит среда прогона | Прерванный шаг границу не меняет, и до повторного шага она прежняя |
| Как «Перезапуск» идёт раньше событий того же такта | Граница хранит список «Перезапусков». Номер постановки каждый берёт, когда выходит | Очередь и её номера остаются такими, какими были до шага |
| Видят ли прерванный шаг наблюдатель и трасса | Нет | Шаг не закончен. Его записи видны в журналах со следующего шага |
| Что помнит о клетке «Остановка» | Граница ведущего, раньше помнила память роли | Иначе возврат процесса оживил бы остановленную роль |

Правила записаны в [A19](../../docs/d4/a19-verification.md#leader), исключение для порядка событий — в [часах](../../docs/d4/a19-verification.md#clock).

## Что могут брать следующие задачи

- `Leader::new` принимает `fault process`. Отказ до первого шага остался только у `inject` и у `limit steps` больше 9 999.
- Неясная граница ведущего — ошибка `Broken::Leader` из `Leader::run`. Вердикт «недействителен» и код 3 по ней даёт orvion-kls.24.
- Прогон после остановки длиннее целого не ровно на три шага: «Перезапуск» шлёт лишние сообщения. Для orvion-kls.31 номера остановок берут из целого прогона.
- Неизвестный журнал одной роли прогон не ломает: роль называет ошибку носителя на первом событии, которое принимает.

## Отчёт о проверке

| № | Графа | Ответ |
|---:|---|---|
| 1 | Проверка | Тесты двух пакетов. Ответы Z05 · д и Z07 · л, основа ответа Z07 · з |
| 2 | Итог | Пройдено, У3, этап P0. Гипотезы нет |
| 3 | Не доказано | Код выхода 3 для Z07 · з. Конец настоящего процесса системы и настоящий диск: это P1. Строки `request` вместе с правом, которое не принимает зачисления, при остановке процесса не разыгрывали |
| 4 | Версия | Commit выше, Rust 1.100.1 из `rust-toolchain.toml`, внешних пакетов 0 |
| 5 | Среда | Машина разработки, macOS на ARM64, и образ [СБ1](../../docs/d2/a18-development.md#toolchain) |
| 6 | Вход | Тесты [ведущего](../../crates/simulator/src/leader/tests.rs), [трассы](../../crates/simulator/src/trace.rs) и [наблюдателя](../../crates/integration-tests/src/observer/tests.rs). Случайные входы: seed 0–299 у ведущего, 1–300 у наблюдателя |
| 7 | Команда | `cargo metadata --locked --format-version 1 \| python3 ci/graph.py`, `cargo fmt --all -- --check`, `cargo build --workspace --locked`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `set -o pipefail; cargo test --workspace --locked 2>&1 \| python3 ci/tests.py`, `python3 -B records/evidence/orvion-w59/check_links.py`, `bash ci/vm.sh` |
| 8 | Ожидалось и получено | Код 0 у всех. Выполнено 386 тестов: в `simulator` 221, было 206, в `integration-tests` 64, было 62. Упавших, пропущенных и отфильтрованных 0, ошибок сверки 0. `ci/vm.sh`: код 0, «ВСЁ СОВПАЛО» на этом commit |
| 9 | Намеренные ошибки и контроль | 35 порч ведущего по одной, пойманы все, [таблица](#mutants). Полный прогон шёл на commit `3670527`, выжила одна. После исправления теста она поймана на последнем commit, код ведущего с тех пор не менялся |
| 10 | Измерения | Нет: задача сверяет ответы |
| 11 | Пропуски и сбои | Первый прогон порч нашёл три пробела в тестах, второй — ещё один: тест сверял пары «такт, высота», а такт растёт всегда. Читатель нашёл дефект: при неизвестном журнале D высоты Y1 шли назад. Ещё он нашёл пробелы в тестах и четыре неточные фразы A19. Всё исправлено до этого commit |
| 12 | Артефакты | Только файлы в Git. Журналы команд и трассы не сохраняют |
| 13 | Остаточный риск | Если номер остановки больше длины прогона, остановки нет, и прогон об этом не сообщает. Проверка, которая перебирает шаги, обязана сама считать случаи |
| 14 | Кто | Исполнитель — агент. Проверяющий — другой агент: он прочитал код, тесты, текст A19 и новые числа `ci/tests.txt`, затем правки по своим замечаниям. Своими входами он сделал больше 100 тысяч прогонов с остановками процесса, нарушений не нашёл. Его последнее замечание, тот же тест высот, исправлено в последнем commit, эту строку отдельно не читали. 25 декабря 2026 года |

## Критерии приёмки

| AC | Свидетельство |
|---|---|
| AC-1 | `the_return_keeps_the_boundary_and_nothing_else` |
| AC-2 | `the_repeated_step_is_the_same_step`, `the_decider_forgets_who_answered_and_keys_go_on` |
| AC-3 | `the_restarts_go_before_the_queue`, `a_run_with_a_process_stop_is_replayed_byte_for_byte` |
| AC-4 | `an_accepted_height_is_not_written_again`, `an_accepted_record_of_each_kind_is_not_written_again` |
| AC-5 | `an_unknown_leader_boundary_ends_the_run` |
| AC-6 | `a_process_stop_on_any_step_of_t02_keeps_the_result` |
| AC-7 | `a_waiting_role_gets_no_restart_from_the_return`, `a_role_in_a_cell_stays_silent_after_the_return` |
| AC-8 | `a_process_stop_fires_once_and_may_hit_a_restart` |
| AC-9 | `random_runs_with_process_stops_close_every_operation_once`, `three_hundred_runs_with_process_stops_are_clean_after_every_step` |
| AC-10 | `a_role_stop_on_the_interrupted_step_fires_again` |
| AC-11 | `parts_of_later_tasks_are_refused` и все тесты с остановкой процесса |
| AC-12 | `the_restarts_come_before_the_end_of_the_run` |
| AC-13 | `an_unknown_journal_at_the_return_stops_only_its_role` |

<a id="mutants"></a>

## Намеренные ошибки

У многих порч красных тестов больше, чем названо.

| Порча | Красный тест |
|---|---|
| Строку `fault process` не исполняют | `a_process_stop_on_any_step_of_t02_keeps_the_result`, `a_process_stop_fires_once_and_may_hit_a_restart` |
| Память ролей не собирают заново | `an_unknown_journal_at_the_return_stops_only_its_role`, `the_decider_forgets_who_answered_and_keys_go_on` |
| D помнит, кто ответил о применении | `the_decider_forgets_who_answered_and_keys_go_on`, `the_return_keeps_the_boundary_and_nothing_else` |
| Процесс падает до работы роли | `an_accepted_record_of_each_kind_is_not_written_again`, `an_accepted_height_is_not_written_again` |
| D выполняет «Перезапуск» первым | `a_process_stop_fires_once_and_may_hit_a_restart`, `a_role_in_a_cell_stays_silent_after_the_return` |
| D не выполняет «Перезапуск» | `a_process_stop_on_any_step_of_t02_keeps_the_result`, `a_process_stop_fires_once_and_may_hit_a_restart` |
| A не выполняет «Перезапуск» | `a_process_stop_on_any_step_of_t02_keeps_the_result`, `a_process_stop_fires_once_and_may_hit_a_restart` |
| «Перезапуск» получает и стоящая роль | `a_role_in_a_cell_stays_silent_after_the_return`, `a_waiting_role_gets_no_restart_from_the_return` |
| У «Перезапуска» нет причины | `a_role_in_a_cell_stays_silent_after_the_return`, `a_process_stop_fires_once_and_may_hit_a_restart` |
| Остаток прежнего списка не отбрасывают | `a_process_stop_fires_once_and_may_hit_a_restart` |
| Покой наступает раньше «Перезапусков» | `a_process_stop_on_any_step_of_t02_keeps_the_result`, `the_restarts_come_before_the_end_of_the_run` |
| Предел шагов на «Перезапуски» не действует | `the_restarts_come_before_the_end_of_the_run` |
| Номер постановки у «Перезапуска» — 0 | `the_restarts_go_before_the_queue` |
| «Перезапуск» не расходует номер постановки | `the_restarts_go_before_the_queue` |
| «Перезапуск» ждёт событий того же такта | `a_process_stop_fires_once_and_may_hit_a_restart`, `a_role_in_a_cell_stays_silent_after_the_return` |
| Список идёт с конца | `a_process_stop_fires_once_and_may_hit_a_restart`, `a_role_in_a_cell_stays_silent_after_the_return` |
| Клетку «Остановка» не помнят | `a_cell_leaves_the_queue_as_it_is`, `a_cell_wins_over_a_planned_stop` |
| Роль из клетки работает | `a_cell_leaves_the_queue_as_it_is`, `a_cell_wins_over_a_planned_stop` |
| Журнал A не сворачивают | `an_unknown_journal_at_the_return_stops_only_its_role`, `the_return_keeps_the_boundary_and_nothing_else` |
| Журнал B не сворачивают | `an_unknown_journal_at_the_return_stops_only_its_role`, `the_return_keeps_the_boundary_and_nothing_else` |
| Журнал D не сворачивают | `an_unknown_journal_at_the_return_stops_only_its_role`, `the_return_keeps_the_boundary_and_nothing_else` |
| Состояние берут не из журнала, а начальное | `a_process_stop_on_any_step_of_t02_keeps_the_result`, `three_hundred_runs_with_process_stops_are_clean_after_every_step` |
| Неизвестный журнал A роняет возврат | `an_unknown_journal_at_the_return_stops_only_its_role` |
| При неизвестном журнале память роли прежняя | `an_unknown_journal_at_the_return_stops_only_its_role` |
| Граница прерванного шага сохранена | `a_process_stop_on_any_step_of_t02_keeps_the_result`, `a_process_stop_fires_once_and_may_hit_a_restart` |
| Прерванный шаг засчитан | `a_process_stop_fires_once_and_may_hit_a_restart`, `the_restarts_go_before_the_queue` |
| Прерванный шаг помнит сработавшую остановку роли | `a_role_stop_on_the_interrupted_step_fires_again`, `a_waiting_role_gets_no_restart_from_the_return` |
| Прерванный шаг расходует ответы генератора и ключи | `the_decider_forgets_who_answered_and_keys_go_on`, `the_repeated_step_is_the_same_step` |
| Ведущий отвергает `fault process` | `a_process_stop_on_any_step_of_t02_keeps_the_result`, `three_hundred_runs_with_process_stops_are_clean_after_every_step` |
| Прерванный шаг увеличил счётчик событий роли | `a_role_stop_on_the_interrupted_step_fires_again`, `a_waiting_role_gets_no_restart_from_the_return` |
| Отметка о клетке из прерванного шага сохранена | `a_role_in_a_cell_stays_silent_after_the_return`, `an_unknown_journal_at_the_return_stops_only_its_role` |
| На шаге с клеткой процесс не останавливают | `a_role_in_a_cell_stays_silent_after_the_return`, `an_unknown_journal_at_the_return_stops_only_its_role` |
| Неизвестный журнал B роняет возврат | `an_unknown_journal_at_the_return_stops_only_its_role` |
| Неизвестный журнал D роняет возврат | `an_unknown_journal_at_the_return_stops_only_its_role` |
| Высоту Y1 берут только из памяти D | `an_unknown_journal_at_the_return_stops_only_its_role` |
