# orvion-kls.24: вердикт прогона, ожидаемые факты и намеренная подача

**Результат.** В commit `2d722ab6cce50f49fb76cdfffb020462c00226e3` каждый прогон кончается одним из четырёх вердиктов с кодами 0–3. Затихший прогон успехом не считают: открытая X или пропавший факт дают «не завершён».

- **Вердикт.** [verdict.rs](../../crates/integration-tests/src/verdict.rs) проводит прогон, сверяет `expect` и пишет последнюю строку трассы.
- **Намеренная подача.** [Ведущий](../../crates/simulator/src/leader.rs) исполняет `inject`: сообщение роли или правку копии журнала, которую видит только наблюдатель. Тело разбирает [inject.rs](../../crates/simulator/src/inject.rs).

Самого набора из 28 клеток и девяти недостижимых наборов здесь нет: это orvion-kls.33. Программы `p0` нет: это orvion-kls.25.

## Решения

| Вопрос | Ответ | Почему |
|---|---|---|
| Где сравнивают трассы | После вердикта, отдельным шагом. Трасса остаётся от первого прогона | Последняя строка с вердиктом входит в саму трассу |
| Когда X открыта в покое | Если её не закрыла роль ведущего или срез наблюдателя по настоящим журналам неполный | D закрывает X по словам сторон, и поданная ложь скрывала пропавшее применение |
| Что с решением и остановкой процесса, которые не понадобились | В покое «недействителен», после наблюдателя и предела не проверяют | До отправки или шага могло не дойти |
| Какой журнал видят факты | Настоящий | Правка портит только то, что видит наблюдатель |
| Как считают места при нескольких правках | По настоящему журналу | Так правки не сдвигают друг друга |
| Сколько фактов есть, если состояние не прочитать | 0 | Такому прогону всё равно не верят |

Правила записаны в A19: [вердикт](../../docs/d4/a19-verification.md#run), [подача и клетки](../../docs/d4/a19-verification.md#cells), [последняя строка](../../docs/d4/a19-verification.md#last-line).

## Что могут брать следующие задачи

- `verdict::run` берёт текст входа, `verdict::conduct` — разобранный вход. Повтор: `conduct` по `trace::input` в режиме `Replay`, сверка — `Run::confirm`.
- Намеренная подача доходит до K в состояниях SAVED, ACCEPTED, KNOWN и DONE. В CLOSED K не останавливается никогда.
- До двух клеток D подача не доходит: PREPARED и отказ без свидетельства при COMMIT. Чем их закрыть, решает orvion-kls.33.
- Открытой X в покое у верного ведущего не бывает: повтор всегда стоит в очереди. Этот случай проверен на подставленных данных.

## Отчёт о проверке

| № | Графа | Ответ |
|---:|---|---|
| 1 | Проверка | Тесты двух пакетов. Ответы Z07 · а–к и Z15 · д, е, ж |
| 2 | Итог | Пройдено, У3, этап P0. Гипотезы нет |
| 3 | Не доказано | Все 28 клеток и девять наборов. Одинаковая трасса в двух процессах вместе с вердиктом: это orvion-kls.25 |
| 4 | Версия | Commit выше, Rust 1.100.1 из `rust-toolchain.toml`, внешних пакетов 0 |
| 5 | Среда | Машина разработки, macOS на ARM64, и образ [СБ1](../../docs/d2/a18-development.md#toolchain) |
| 6 | Вход | Тесты [вердикта](../../crates/integration-tests/src/verdict/tests.rs), подачи и [ведущего](../../crates/simulator/src/leader/tests.rs). Случайные входы: seed 1–300 с отказами ORV-02, seed 1–50 для подачи без реакции |
| 7 | Команда | `cargo metadata --locked --format-version 1 \| python3 ci/graph.py`, `cargo fmt --all -- --check`, `cargo build --workspace --locked`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `set -o pipefail; cargo test --workspace --locked 2>&1 \| python3 ci/tests.py`, `python3 -B records/evidence/orvion-w59/check_links.py`, `bash ci/vm.sh` |
| 8 | Ожидалось и получено | Код 0 у всех. Выполнено 410 тестов: в `integration-tests` 85, было 64, в `simulator` 224, было 221. Упавших, пропущенных и отфильтрованных 0, ошибок сверки 0. `ci/vm.sh` на последнем commit ветки, вместе с этим отчётом: код 0, «ВСЁ СОВПАЛО» |
| 9 | Намеренные ошибки и контроль | 61 порча по одной, поймано 60, [таблица](#mutants). Полный прогон шёл на commit `313f230`, выжили три. Для двух добавлены тесты, и commit `6a7b9ba` их ловит. С тех пор код вердикта не менялся. Третья равносильна верному коду |
| 10 | Измерения | Нет: задача сверяет ответы |
| 11 | Пропуски и сбои | Читатель нашёл дефект: прогон, где D поверил поданному «применён», получал «пройден», хотя A ничего не применила. Ещё он нашёл пробелы в тестах и семь неточных фраз A19. Исправлено до этого commit |
| 12 | Артефакты | Только файлы в Git. Журналы команд и трассы не сохраняют |
| 13 | Остаточный риск | Если прогон остановил наблюдатель, открытые X берут из границы ведущего до этого шага. Вердикт от этого не зависит, число фактов в последней строке — может |
| 14 | Кто | Исполнитель — агент. Проверяющий — другой агент: он прочитал код, тесты и текст A19, затем правки по своим замечаниям. Входов он сам не запускал. Два его последних замечания, тест покоя и фраза A19, исправлены в последнем commit, эти строки отдельно не читали. 25 декабря 2026 года |

## Критерии приёмки

| AC | Свидетельство |
|---|---|
| AC-1 | `z07_answers` |
| AC-2 | `the_limit_yields_to_rest_and_to_a_violation` |
| AC-3 | `a_bad_input_is_invalid_before_the_first_step` |
| AC-4 | `an_unknown_journal_is_invalid_whatever_was_expected` |
| AC-5 | `an_unused_part_of_the_input_is_invalid_only_at_rest` |
| AC-6 | `each_part_of_a_fact_matters`, `an_expected_refusal_of_the_request_is_passed` |
| AC-7 | `an_open_operation_at_rest_is_incomplete_even_with_the_fact`, `an_operation_closed_by_words_only_is_still_open` |
| AC-8 | `a_stop_counts_only_in_the_expected_cell` |
| AC-9 | `every_state_of_a_role_is_told_apart` |
| AC-10 | `a_spoiled_copy_is_seen_by_the_observer_only`, `edits_keep_their_places_in_the_copy`, `facts_come_from_the_real_journals` |
| AC-11 | `every_message_body_is_read`, `every_edit_body_is_read`, `a_body_of_another_form_is_refused`, `an_injected_message_takes_no_key_no_fate_and_no_answer`, `a_spoil_does_not_move_the_stop_of_the_role`, `an_injected_prepare_carries_the_binding_of_the_decider`, `an_injection_is_numbered_after_the_other_first_events` |
| AC-12 | `a_run_with_injections_is_replayed_byte_for_byte` |
| AC-13 | `three_hundred_random_runs_pass_and_repeat` |
| AC-14 | `the_last_line_is_exact` |

<a id="mutants"></a>

## Намеренные ошибки

У многих порч красных тестов больше, чем названо.

| Порча | Красный тест |
|---|---|
| «Не завершён» даёт код 1 | `an_open_operation_at_rest_is_incomplete_even_with_the_fact` |
| Другую трассу не замечают | `z07_answers` |
| Открытые роли ведущего не учитывают | `a_stop_counts_only_in_the_expected_cell` |
| Срез наблюдателя не учитывают | `an_operation_closed_by_words_only_is_still_open` |
| Открытую X в покое пропускают | `an_open_operation_at_rest_is_incomplete_even_with_the_fact` |
| Хватает одного факта из двух | `each_part_of_a_fact_matters` |
| Ожидаемой остановкой считают любую | `a_spoiled_copy_is_seen_by_the_observer_only` |
| Неожиданный код проходит, если факт один | `a_run_with_injections_is_replayed_byte_for_byte` |
| Молчание роли не даёт STOP | `a_stop_counts_only_in_the_expected_cell` |
| Неиспользованную часть входа проверяют и при пределе | `an_unused_part_of_the_input_is_invalid_only_at_rest` |
| Номер остановки, равный длине прогона, отвергают | Выжила, равносильна верному коду |
| Номер остановки сверяют с запасом | `an_unused_part_of_the_input_is_invalid_only_at_rest` |
| Называют последнее решение, а не первое | `an_unused_part_of_the_input_is_invalid_only_at_rest` |
| Итог X не сверяют | `each_part_of_a_fact_matters` |
| Число записей D не сверяют | `each_part_of_a_fact_matters` |
| Остаток B не сверяют | `each_part_of_a_fact_matters` |
| Берут итог первой X | `each_part_of_a_fact_matters` |
| Номер строки `request` не сверяют | `each_part_of_a_fact_matters` |
| `reply=-` у `request` не засчитан | `each_part_of_a_fact_matters` |
| Хватает одного верного ответа из нескольких | `each_part_of_a_fact_matters` |
| Ответ на строку `request` засчитан за `op` | `each_part_of_a_fact_matters` |
| X в `op=` не сверяют | `each_part_of_a_fact_matters` |
| Поданный ответ засчитан | `each_part_of_a_fact_matters` |
| Остановку ждут всегда | `a_stop_counts_only_in_the_expected_cell` |
| Клетку не сверяют | `a_stop_counts_only_in_the_expected_cell` |
| STOP сильнее первой неверной проверки | `a_stop_counts_only_in_the_expected_cell` |
| После ожидаемой остановки прогон идёт дальше | `every_state_of_a_role_is_told_apart` |
| Роль не сверяют | `a_stop_counts_only_in_the_expected_cell` |
| Запись в шаге остановки допустима | `z07_answers` |
| Отправка в шаге остановки допустима | `z07_answers` |
| Имя события в клетке не сверяют | `a_stop_counts_only_in_the_expected_cell` |
| Состояние берут от другой X | `every_state_of_a_role_is_told_apart` |
| Берут первое состояние X, а не последнее | `every_state_of_a_role_is_told_apart` |
| Берут привязку другой X | `a_spoiled_copy_is_seen_by_the_observer_only` |
| Правка B попадает в копию A | `edits_keep_their_places_in_the_copy` |
| Номер удалённой записи сдвинут | `a_spoiled_copy_is_seen_by_the_observer_only` |
| Запись удаляют дважды | `a_spoiled_copy_is_seen_by_the_observer_only` |
| Место добавленной записи сдвинуто | `edits_keep_their_places_in_the_copy` |
| Добавленная запись стоит после следующей настоящей | `edits_keep_their_places_in_the_copy` |
| Высоту берут из входа | `edits_keep_their_places_in_the_copy` |
| У добавленного ABORT полный набор | `a_spoiled_copy_is_seen_by_the_observer_only` |
| Остатки B считают от начала A | `edits_keep_their_places_in_the_copy` |
| Добавленная запись стоит в начале журнала | `edits_keep_their_places_in_the_copy` |
| Состояние чужой роли принимают | `a_bad_input_is_invalid_before_the_first_step` |
| Внутренние события в клетке не принимают | `every_state_of_a_role_is_told_apart` |
| Вид сообщения в `point5` не сверяют | `a_bad_input_is_invalid_before_the_first_step` |
| `expect stop=` и `code=` стоят с другими строками | `a_bad_input_is_invalid_before_the_first_step` |
| `Error::Stop` из шага теряют | `an_unknown_journal_is_invalid_whatever_was_expected` |
| При нечитаемом журнале факт есть | `an_unknown_journal_is_invalid_whatever_was_expected` |
| При нечитаемом журнале `code=OK` | `a_spoiled_copy_is_seen_by_the_observer_only` |
| Поданное сообщение получает номер 1 | `a_run_with_injections_is_replayed_byte_for_byte` |
| Лишнюю часть тела пропускают | `a_body_of_another_form_is_refused` |
| Отправителя для A, B и K не сверяют | `a_body_of_another_form_is_refused` |
| SPOIL входит в счёт событий роли | `a_spoil_does_not_move_the_stop_of_the_role` |
| Ответ K на такте подачи X отвергают | `a_bad_input_is_invalid_before_the_first_step` |
| Ответ K раньше подачи X принимают | `a_bad_input_is_invalid_before_the_first_step` |
| Подача получает номер вместе с операциями | `an_injection_is_numbered_after_the_other_first_events` |
| База комиссии в PREPARE неверна | `every_message_body_is_read` |
| В ответе K неверная карта | `every_message_body_is_read` |
| У сообщения и правки нет `cause_ref=inject` | `a_spoiled_copy_is_seen_by_the_observer_only` |
| SPOIL не отмечен как подача | `a_spoiled_copy_is_seen_by_the_observer_only` |

Номер остановки, равный длине прогона, в покое не встречается: после сработавшей остановки в очереди всегда есть «Перезапуск» или конец потери кворума.
