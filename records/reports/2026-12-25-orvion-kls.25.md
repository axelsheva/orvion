# orvion-kls.25: программа `p0` с командами seed, set и replay

**Результат.** В commit `ae876856177e34e9e6c3a850124cf61fb2a0d04b` один seed, набор seed и повтор трассы запускают одной командой. Проба `set Y1 1 1000` дала код 0: пройдены 1 000 из 1 000 прогонов, равны 1 000 пар трасс. Это проба программы, а не приёмка набора ORV-02: её делает orvion-kls.35.

- **Программа.** [p0.rs](../../crates/integration-tests/src/bin/p0.rs) разбирает команду и запускает второй процесс.
- **Команды.** [runs.rs](../../crates/integration-tests/src/runs.rs) строит вход по seed, сверяет два запуска, считает вердикт набора и сохраняет трассы провалов.
- **Классы.** [classes.rs](../../crates/integration-tests/src/classes.rs) определяет, какие из 30 классов дал прогон.

Команды `shrink` ещё нет: это orvion-kls.26. Намеренных дефектов нет: это orvion-kls.36.

## Решения

| Вопрос | Ответ | Почему |
|---|---|---|
| Как запускают второй раз | Отдельный процесс на каждый seed, командой `seed` | Скрытая четвёртая команда не нужна |
| Что печатает `seed` | Полную трассу и её сумму | Если два процесса разошлись, нужны обе трассы, а повтор может дать третью |
| Коды `set` | 1 — провал или разные трассы, 2 — мало прогонов у класса, 3 — нет ни одного seed | Код 0 значит только условия 1–3. О намеренных дефектах программа не судит |
| Что считают классом | [Таблица A19](../../docs/d4/a19-verification.md#set-verdict), по шагам и журналам | В тексте трассы нет основания ABORT и причины отказа |
| `replay` после правки кода | «Ход» другой — код 3, но новая последняя строка напечатана | На той же ревизии это источник случайности, на исправленной — ожидаемо |
| Имя файла провала | `cases/<scenario>_<8 знаков суммы>.trace` | Разные трассы одного seed не стирают друг друга |

Правила записаны в A19: [команды](../../docs/d4/a19-verification.md#commands), [набор](../../docs/d4/a19-verification.md#set-verdict), [причины](../../docs/d4/a19-verification.md#run).

## Что могут брать следующие задачи

- `runs::set` берёт вход, второй запуск и папку параметрами. Так подставляют другой вход или провал.
- `Run::classes` и `Run::steps` есть у каждого прогона, не только у набора.
- `trace::parts` делит трассу на «Вход» и «Ход».

## Отчёт о проверке

| № | Графа | Ответ |
|---:|---|---|
| 1 | Проверка | Тесты двух пакетов и проба трёх команд. Номера T или ДП у задачи нет |
| 2 | Итог | Пройдено, У3, этап P0. Гипотезы нет |
| 3 | Не доказано | Приёмка ORV-02 и условие 4 о намеренных дефектах. Сколько прогонов остановились с настоящей оборванной записью: класс считает точку и тогда, когда записи у события не было |
| 4 | Версия | Commit выше, Rust 1.100.1 из `rust-toolchain.toml`, внешних пакетов 0 |
| 5 | Среда | Машина разработки, macOS на ARM64, и образ [СБ1](../../docs/d2/a18-development.md#toolchain) |
| 6 | Вход | Тесты [программы](../../crates/integration-tests/tests/p0.rs) и [классов](../../crates/integration-tests/src/classes/tests.rs). Проба: seed 1–1 000 |
| 7 | Команда | `cargo metadata --locked --format-version 1 \| python3 ci/graph.py`, `cargo fmt --all -- --check`, `cargo build --workspace --locked`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `set -o pipefail; cargo test --workspace --locked 2>&1 \| python3 ci/tests.py`, `python3 -B records/evidence/orvion-w59/check_links.py`, `bash ci/vm.sh`. Проба — три команды из [A19](../../docs/d4/a19-verification.md#commands) |
| 8 | Ожидалось и получено | Код 0 у всех. Выполнено 439 тестов: в `integration-tests` 99, было 85, в новой цели `p0` 15. Упавших, пропущенных и отфильтрованных 0. `ci/vm.sh` на последнем commit ветки, вместе с этим отчётом: код 0, «ВСЁ СОВПАЛО». [Числа пробы](#trial) ниже |
| 9 | Намеренные ошибки и контроль | 73 порчи по одной, пойманы все, [таблица](#mutants). В первом круге выжили восемь: для семи добавлены тесты, восьмая показала лишнюю проверку в коде, её убрали. Сверка целей отклонила лишнюю цель, пропавшую цель и цель с выключенными тестами |
| 10 | Измерения | Нет: порога скорости у задачи нет |
| 11 | Пропуски и сбои | Критики нашли до кода, что вторая трасса терялась бы. Читатель нашёл, что `same=no` стояло и при равных трассах, а трасса провала терялась при закрытом выводе. Исправлено |
| 12 | Артефакты | Только файлы в Git. Вывод пробы не сохраняют: его строит та же команда |
| 13 | Остаточный риск | Если закрыт stderr, причину и путь файла увидеть нельзя, и трасса «недействительного» прогона может не сохраниться |
| 14 | Кто | Исполнитель — агент. Проверяющий — другой агент: он прочитал код, тесты, A19 и изменение `ci/`, затем правки. Команд он не запускал. Последние три фразы A19 исправлены по его замечаниям, их он отдельно не читал. 25 декабря 2026 года |

<a id="trial"></a>

## Проба на 1 000 seed

Шагов 173 818. Самые редкие классы: EXPIRED — 25 прогонов, CONFLICT — 38, остальные — не меньше 85. Одноразовая модель автора дала для самого редкого класса [то же число 25](2026-12-23-orvion-wf6.11.md).

## Критерии приёмки

| AC | Свидетельство |
|---|---|
| AC-1 | Проба трёх команд, `a_wrong_command_line_runs_nothing` |
| AC-2 | `a_seed_gives_one_output_in_two_processes`, `the_input_of_seed_one_is_the_input_of_the_document` |
| AC-3 | `a_set_prints_every_seed_and_every_counter`, `a_second_run_that_differs_makes_the_run_invalid`, `a_set_names_the_reason_of_an_invalid_run` |
| AC-4 | Все тесты `classes`, `a_run_gives_a_class_one_at_most` |
| AC-5 | `the_set_needs_every_run_and_ten_runs_of_every_class`, `the_words_of_the_set_name_its_code`, `only_another_range_is_called_another_set`, `a_failed_run_fails_the_set_and_its_trace_is_replayed` |
| AC-6 | `a_replay_without_the_course_saves_a_failed_trace`, `a_failed_run_fails_the_set_and_its_trace_is_replayed`, `a_trace_that_cannot_be_saved_keeps_the_code` |
| AC-7 | `a_changed_course_is_invalid_but_the_new_verdict_is_shown`, `an_unreadable_file_gives_a_reason` |
| AC-8 | `ci/graph.py` на верной и трёх неверных копиях, `ci/tests.py`, чистое дерево после команды 9 |
| AC-9 | `a_failed_seed_saves_its_trace`, поиск имён и времени в выводе пробы, A19 |

<a id="mutants"></a>

## Намеренные ошибки

У многих порч красных тестов больше, чем названо.

| Порча | Красный тест |
|---|---|
| STANDING у любого события | `a_height_at_a_standing_role_is_not_a_message` |
| STANDING у любой роли | `a_point_counts_without_a_record` |
| RESTART не кончает стояние | `a_height_at_a_standing_role_is_not_a_message` |
| QUORUM не считают | `a_message_counts_as_standing_only_before_the_restart` |
| QUORUM дают за событие высоты | `a_height_at_a_standing_role_is_not_a_message` |
| Остановка не начинает стояние | `a_message_counts_as_standing_only_before_the_restart` |
| Точка сдвинута | `a_height_at_a_standing_role_is_not_a_message` |
| Роль не различают | `a_height_at_a_standing_role_is_not_a_message` |
| LOST по второй копии | `a_height_at_a_standing_role_is_not_a_message` |
| LOST только без второй копии | `a_loss_and_a_second_copy_are_apart` |
| COPY всегда | `a_height_at_a_standing_role_is_not_a_message` |
| Журнал B вместо A | `a_height_at_a_standing_role_is_not_a_message` |
| Срок и отказ местами | `an_abort_is_split_by_its_basis` |
| Отказ как срок | `a_refusal_is_split_by_its_reason` |
| CONFLICT как REPLAY | `a_refusal_is_split_by_its_reason` |
| RECIPIENT считают | `a_refusal_is_split_by_its_reason` |
| FEE_LIMIT как EXPIRED | `a_refusal_is_split_by_its_reason` |
| Каждая APPLY первая | `a_height_at_a_standing_role_is_not_a_message` |
| Сторону не сверяют | `an_abort_is_split_by_its_basis` |
| Отправитель — всегда A | `the_side_that_applies_first_is_named_by_its_part_in_the_operation` |
| X не сверяют | `two_operations_in_opposite_directions_keep_their_senders` |
| COMMIT и ABORT местами | `a_height_at_a_standing_role_is_not_a_message` |
| 9 прогонов хватает | `the_set_needs_every_run_and_ten_runs_of_every_class` |
| Нужно 11 | `the_set_needs_every_run_and_ten_runs_of_every_class` |
| Набор до 999 | `only_another_range_is_called_another_set` |
| Набор до 1001 | `only_another_range_is_called_another_set` |
| Другой код — другие трассы | `a_second_run_that_differs_makes_the_run_invalid` |
| Другая трасса — равные | `a_second_run_that_differs_makes_the_run_invalid` |
| STANDING только у D | `every_role_can_stand` |
| Seed: сначала вывод | `a_changed_course_is_invalid_but_the_new_verdict_is_shown` |
| Replay: сначала вывод | `a_changed_course_is_invalid_but_the_new_verdict_is_shown` |
| Set: сначала вывод | `a_failed_trace_is_saved_before_the_output` |
| Предел шагов | `the_input_of_seed_one_is_the_input_of_the_document` |
| Предел тактов | `the_input_of_seed_one_is_the_input_of_the_document` |
| Кворум теряют | `the_input_of_seed_one_is_the_input_of_the_document` |
| Seed: провал не сохраняют | `a_failed_seed_saves_its_trace` |
| Replay: different — код вердикта | `a_changed_course_is_invalid_but_the_new_verdict_is_shown` |
| Replay: absent считают равной | `a_replay_without_the_course_saves_a_failed_trace` |
| Replay: разницу не видят | `a_changed_course_is_invalid_but_the_new_verdict_is_shown` |
| Replay: сохраняет и равную | `a_failed_run_fails_the_set_and_its_trace_is_replayed` |
| Replay: сохраняет пройденный | `a_replay_without_the_course_saves_a_failed_trace` |
| Replay: розыгрыш | `a_replay_without_the_course_saves_a_failed_trace` |
| Replay: причину прогона не пишут | `an_unreadable_file_gives_a_reason` |
| Пустой диапазон — код 1 | `a_wrong_command_line_runs_nothing` |
| Пустой диапазон не замечают | `a_wrong_command_line_runs_nothing` |
| Сумму не сверяют | `a_second_run_that_differs_makes_the_run_invalid` |
| Трассу не сверяют | `a_second_run_that_differs_makes_the_run_invalid` |
| Код не сверяют | `a_second_run_that_differs_makes_the_run_invalid` |
| Вторую трассу теряют | `a_second_run_that_differs_makes_the_run_invalid` |
| Первую при расхождении не сохраняют | `a_second_run_that_differs_makes_the_run_invalid` |
| Провал в наборе не сохраняют | `a_failed_run_fails_the_set_and_its_trace_is_replayed` |
| Причину расхождения не пишут | `a_second_run_that_differs_makes_the_run_invalid` |
| Причину вердикта в наборе не пишут | `a_set_names_the_reason_of_an_invalid_run` |
| Расхождение не портит вердикт | `a_second_run_that_differs_makes_the_run_invalid` |
| Same считают всегда | `a_second_run_that_differs_makes_the_run_invalid` |
| Шаги не складывают | `a_set_prints_every_seed_and_every_counter` |
| Нехватка сильнее провала | `a_failed_run_fails_the_set_and_its_trace_is_replayed` |
| Слов о другом диапазоне нет | `a_set_prints_every_seed_and_every_counter` |
| Слова о другом диапазоне всегда | `only_another_range_is_called_another_set` |
| Готовый файл переписывают | `a_trace_that_cannot_be_saved_keeps_the_code` |
| Те же байты — ошибка | `a_trace_that_cannot_be_saved_keeps_the_code` |
| Пишут без папки | `a_changed_course_is_invalid_but_the_new_verdict_is_shown` |
| Черновик остаётся | `a_changed_course_is_invalid_but_the_new_verdict_is_shown` |
| +5 и 007 принимают | `a_wrong_command_line_runs_nothing` |
| Второй процесс берёт другой seed | `a_set_prints_every_seed_and_every_counter` |
| Профиль не сверяют | `a_wrong_command_line_runs_nothing` |
| Профиль набора не сверяют | `a_wrong_command_line_runs_nothing` |
| Не UTF-8 пропускают | `a_wrong_command_line_runs_nothing` |
| Ошибка чтения — код 0 | `a_wrong_command_line_runs_nothing` |
| Папка другая | `a_changed_course_is_invalid_but_the_new_verdict_is_shown` |
| Шаги прогона — 0 | `a_set_prints_every_seed_and_every_counter` |
| Классы первых двух шагов теряют | `a_height_at_a_standing_role_is_not_a_message` |
| «Ход» без последней строки входа | `a_changed_course_is_invalid_but_the_new_verdict_is_shown` |
