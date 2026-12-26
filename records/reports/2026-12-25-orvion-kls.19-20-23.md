# orvion-kls.19, .20 и .23: отказы ролей, трасса и наблюдатель

**Результат.** В commit `de62ce77f7753633504108d4a2229aeb5ab7e52f` готовы три части P0:

- **Отказы, orvion-kls.19.** [Ведущий](../../crates/simulator/src/leader.rs) играет остановки A, B и D в пяти точках, закрытый канал и потерю кворума.
- **Трасса, orvion-kls.20.** [trace.rs](../../crates/simulator/src/trace.rs) пишет прогон текстом, [sha256.rs](../../crates/simulator/src/sha256.rs) считает его SHA-256. Повтор по «Входу» трассы даёт те же байты.
- **Наблюдатель, orvion-kls.23.** [observer.rs](../../crates/integration-tests/src/observer.rs) после каждого события делает десять проверок из [A19](../../docs/d4/a19-verification.md#after-event).

Наблюдатель назвал «верно» на каждом шаге 600 случайных прогонов: 300 без отказов и 300 с остановками и потерей кворума.

Остановки всего процесса, вердикта и намеренной подачи здесь нет: это orvion-kls.21 и orvion-kls.24.

## Что могут брать следующие задачи

- `Leader::new` принимает `fault` и `point5`. Строки `process` и `inject` по-прежнему дают отказ до первого шага.
- `Step::stop` — точка плановой остановки, `Step::halt` — нарушение или ошибка носителя. Если в шаге есть и то и другое, трасса пишет нарушение.
- В границе ведущего появились счётчики событий ролей, сработавшие строки `fault stop`, стоящие роли и число идущих потерь кворума. Тест переноса границы уже есть: `the_boundary_carries_the_faults`.
- `Trace::step` получает код проверки текстом, `Trace::finish` — последнюю строку без LF. Факты для неё даёт orvion-kls.24.
- `trace::input` читает из трассы только «Вход». Этого хватает для повтора в режиме `Mode::Replay`.
- `Observer::check` отдаёт код первой нарушенной проверки. Неизвестная граница журнала — отдельная ошибка, а не код и не пустой журнал.
- `Given` передаёт наблюдателю то, чего нет в журналах: ожидание остановки, чужую сумму и отданный срез.

## Отчёт о проверке

| № | Графа | Ответ |
|---:|---|---|
| 1 | Проверка | Тесты двух пакетов. Ответы Z05 · а–в, Z06 · а–и, Z15 · а–г и и, формула суммы для C1 и M3 |
| 2 | Итог | Пройдено, У3, этап P0. Гипотезы нет |
| 3 | Не доказано | Остановка всего процесса, вердикт и намеренная подача. Закрытый канал и строки `request` с другой суммой вместе с наблюдателем случайно не разыгрывали. Прогонов с остатками около MAX нет, предел проверен на журналах, собранных вручную |
| 4 | Версия | Commit выше, Rust 1.100.1 из `rust-toolchain.toml`, внешних пакетов 0 |
| 5 | Среда | Машина разработки, macOS на ARM64, и образ [СБ1](../../docs/d2/a18-development.md#toolchain) |
| 6 | Вход | Тесты [ведущего](../../crates/simulator/src/leader/tests.rs), [трассы](../../crates/simulator/src/trace.rs) и [наблюдателя](../../crates/integration-tests/src/observer/tests.rs). Случайные входы: seed 0–299 у ведущего, 1–300 у наблюдателя |
| 7 | Команда | `cargo metadata --locked --format-version 1 \| python3 ci/graph.py`, `cargo fmt --all -- --check`, `cargo build --workspace --locked`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `set -o pipefail; cargo test --workspace --locked 2>&1 \| python3 ci/tests.py`, `python3 -B records/evidence/orvion-w59/check_links.py`, `bash ci/vm.sh` |
| 8 | Ожидалось и получено | Код 0 у всех. Выполнено 369 тестов: в `simulator` 206, было 158, в `integration-tests` 62, было 30. Упавших, пропущенных и отфильтрованных 0, ошибок сверки 0. `ci/vm.sh`: код 0, «ВСЁ СОВПАЛО» на этом commit |
| 9 | Намеренные ошибки и контроль | 223 порчи по одной: 217 пойманы, 6 не меняют поведения. Часть порч повторяет друг друга другим текстом, [таблица](#mutants) |
| 10 | Измерения | Нет: задачи сверяют ответы |
| 11 | Пропуски и сбои | Первые редакции тестов пропускали неверных ведущих и слабого наблюдателя, их нашли читатели. Последний прогон порч нашёл ещё восемь пробелов в тестах: точка 5 без имени в `control` при переводе от A к B, имя с чужой X, ответ в точке 5 при пустом журнале, отказ A рядом с ABORT по сроку, неверное разрешение и три ложных ответа без записи. Нарушений в коде за ними нет, случаи добавлены в тесты. Первый `ci/vm.sh` на этом commit дал код 126: диск гостевой машины ответил ошибкой ввода-вывода, тесты не выполнились. Повтор с временной папкой на большом диске прошёл. Вероятная причина — мало места в `/tmp` хоста, отдельно её не доказывали |
| 12 | Артефакты | Только файлы в Git. Журналы команд и трассы не сохраняют |
| 13 | Остаточный риск | Вопрос для orvion-kls.24: что делать с неиспользованным решением, если прогон раньше остановил наблюдатель. Сейчас решение остаётся во «Входе» трассы |
| 14 | Кто | Исполнитель — агент. Проверяющие — три других агента: один читал ведущего, второй — трассу и наблюдателя, третий — правки после первых двух и папку `ci/`. Он же прочитал исправления и замечаний больше не имеет. Последние три случая в тестах добавлены после чтения, их проверили порчами. 25 декабря 2026 года |

**Что нашли читатели.**

- **Ведущий.** Отступлений от спецификации нет: 4 000 случайных входов сверены с прогоном без остановок и с журналами. В тестах было шесть пробелов, в документе — два неточных места. Модель очереди в тестах брала сообщения «Перезапуска» из самого шага, теперь выводит их из журналов.
- **Трасса.** На 6 000 случайных прогонов каждая повторилась байт в байт. Тесты не проверяли порядок решений, длину текста больше 64 байт и запись в шаге остановки.
- **Наблюдатель.** На тех же прогонах ложных тревог нет. На испорченных журналах он пропускал нарушения: верил высоте внутри записей D и не сверял запись приёма или чтения с журналом перед ней. Код и тесты исправлены.
- **Правки после чтения.** Третий читатель принял новые числа в `ci/tests.txt` и нашёл ещё пять пропусков REPLY и SET. Наблюдатель не сверял намерение «связи запроса» с привязкой, X записи с X запроса, форму, карту и разрешение запроса с новой записью и пропускал отказ, учтённый после T. Код, тесты и две фразы A19 исправлены.

## Критерии приёмки

### orvion-kls.19

| AC | Свидетельство |
|---|---|
| AC-1 | `each_point_keeps_what_had_happened`, `points_without_a_record_or_a_message_are_equal`, `points_one_to_three_leave_their_own_tail`, `a_height_recorded_at_the_stop_is_not_repeated` |
| AC-2 | `a_standing_role_loses_its_messages_and_its_queue`, `a_stop_removes_the_checks_of_the_decider_only` |
| AC-3 | `a_height_stopped_before_the_boundary_comes_every_tick`, `a_returned_decider_checks_the_outcome_on_the_same_tick`, `points_without_a_record_or_a_message_are_equal`, `on_the_return_tick_the_smaller_number_is_lost` |
| AC-4 | `a_closed_channel_loses_what_is_sent_before_its_end`, `a_closed_channel_loses_both_copies` |
| AC-5 | `without_a_quorum_the_decider_writes_nothing`, `the_restart_waits_for_both_the_role_and_the_quorum` |
| AC-6 | `roles_do_not_stop_from_tick_400` |
| AC-7 | `a_role_with_an_unknown_boundary_is_silent`, `there_is_no_restart_without_a_boundary` |
| AC-8 | `lost_events_and_restarts_are_not_counted`, `a_stop_row_fires_once`, `the_first_of_two_rows_on_one_event_wins` |
| AC-9 | `point_five_sends_the_named_message_or_the_first`, `the_first_message_of_point_five_goes_by_step_order`, `an_unsent_message_takes_nothing_from_the_generator` |
| AC-10 | `a_returned_decider_goes_by_binding_order` |
| AC-11 | `a_returned_decider_skips_operations_without_a_binding`, `the_restart_sends_the_outcome_to_both_sides` |
| AC-12 | `random_runs_with_faults_close_every_operation_once`: 300 входов, каждая точка сработала больше 10 раз |
| AC-13 | `the_boundary_carries_the_faults` |
| AC-14 | `parts_of_later_tasks_are_refused` |

### orvion-kls.20

| AC | Свидетельство |
|---|---|
| AC-1 | `the_t02_commit_trace_matches_the_example_of_the_document` |
| AC-2 | `replay_from_the_input_part_gives_the_same_bytes`, `a_run_with_faults_is_replayed_byte_for_byte`, `decisions_go_by_the_documented_order` |
| AC-3 | `published_examples_of_fips_180_4`, `lengths_around_the_padding_border`, `a_million_letters_match_the_published_example`. Источник каждого значения назван над тестом |
| AC-4 | `two_processes_give_one_sha256` |
| AC-5 | `the_trace_has_only_the_allowed_fields` |
| AC-6 | `a_run_stopped_by_the_observer_is_replayed_byte_for_byte` |
| AC-7 | `events_without_x_have_a_dash_and_their_target`, `stop_is_a_point_or_cell_or_boundary`, `positions_follow_a_b_d_and_an_unknown_boundary_is_a_dash`, `a_second_copy_follows_its_send_after_a_plus`, `the_code_of_the_caller_and_point_three_are_written`, `the_text_of_the_caller_is_the_last_line`, `a_silent_k_a_stopped_record_and_a_closed_channel` |

### orvion-kls.23

| AC | Свидетельство |
|---|---|
| AC-1 | `the_observer_reads_role_state_only_for_the_reply_type` |
| AC-2 | `each_z06_input_gets_its_code`, `a_negative_balance_is_range`, `a_second_commit_at_the_sender_is_once`, `a_short_return_at_the_sender_is_sum_without_a_substituted_sum`, `an_unexpected_halt_is_stop_and_a_planned_stop_is_not` |
| AC-3 | `the_sum_is_107_after_every_event_of_t02`, `the_paid_sum_drops_by_the_burned_half_when_the_sender_applies` |
| AC-4 | `an_abort_at_the_sender_only_keeps_the_sum_but_the_slice_is_pending` |
| AC-5 | `every_answer_without_a_record_is_checked_against_the_request_and_the_journal`, `a_pending_to_a_participant_needs_a_binding_without_a_result`, `not_applied_is_true_only_without_an_apply_record`, `an_answer_from_a_record_needs_that_record`, `answers_of_a_timer_and_a_restart_come_from_records` |
| AC-6 | `a_participant_with_another_fee_pair_of_the_input_is_set` |
| AC-7 | `an_unknown_boundary_is_not_an_empty_journal` |
| AC-8 | `each_of_the_nine_impossible_sets_is_set` |
| AC-9 | `of_two_violations_the_upper_code_is_named` |
| AC-10 | `a_binding_with_the_fee_pair_of_a_request_row_passes_ref` |
| AC-11 | `three_hundred_runs_without_faults_are_clean_after_every_step` |

Сверх критериев: `an_answer_needs_a_record_that_follows_from_the_prefix` и `an_answer_needs_a_record_of_its_own_operation` ловят ложный ответ, у которого запись есть, но сама неверна или принадлежит другой X.

<a id="mutants"></a>

## Намеренные ошибки

Порчи ведущего и трассы подали до последних случаев в тестах, но их код с тех пор не менялся. Порчи наблюдателя подали заново на его последнем коде.
«Случайные» — `random_runs_with_faults_close_every_operation_once`. У многих порч красных тестов больше, чем названо. Порчи с тем же смыслом сведены в одну строку, поэтому сумма по строкам меньше 223.

### Отказы, orvion-kls.19

| Порча | Красный тест |
|---|---|
| Остановка на такте 400 есть, на такте 399 нет, две порчи | `roles_do_not_stop_from_tick_400` |
| Строка `fault stop` срабатывает снова | `a_stop_row_fires_once` |
| Действует последняя из двух строк | `the_first_of_two_rows_on_one_event_wins` |
| Пропавшее событие или «Перезапуск» сдвигает счёт, две порчи | `lost_events_and_restarts_are_not_counted` |
| Номер записи меньше на 1 | `a_height_recorded_at_the_stop_is_not_repeated` |
| Точка остановки не учтена, запись названа раньше точки 4 или скрыта в ней, три порчи | `each_point_keeps_what_had_happened` |
| Память меняют раньше точки 4 или не меняют в ней, две порчи | `a_height_stopped_before_the_boundary_comes_every_tick` |
| Точки 2 и 3 равны точке 1 или переставлены, две порчи | `points_one_to_three_leave_their_own_tail` |
| Точка 4 отправляет сообщение | `each_point_keeps_what_had_happened` |
| Имя из `control` не читают, нет запасного выбора, X или номер в имени не сверяют, четыре порчи | `point_five_sends_the_named_message_or_the_first` |
| Первое сообщение берут в порядке плана роли | `the_first_message_of_point_five_goes_by_step_order` |
| Точка 5 молчит при пустом журнале | `points_without_a_record_or_a_message_are_equal` |
| Повторы или проверки стоящей роли остаются, пропадают чужие, четыре порчи | `a_stop_removes_the_checks_of_the_decider_only`, случайные |
| Остановка удаляет высоту или сообщения из очереди, две порчи | `a_standing_role_loses_its_messages_and_its_queue` |
| Возврат на такт позже | `a_returned_decider_checks_the_outcome_on_the_same_tick` |
| Возврат получает номер после высоты | Случайные |
| Роль возвращается со старой памятью | `a_returned_role_takes_its_state_from_the_journal` |
| Ошибку журнала при возврате не замечают | `a_defect_of_the_accepted_records_is_named_on_return` |
| Возврат D кончает потерю кворума, конец потери возвращает стоящую D, две порчи | `the_restart_waits_for_both_the_role_and_the_quorum` |
| Потеря кворума удаляет повторы D | `the_restart_sends_the_outcome_to_both_sides` |
| Такты «от» и «до» потери получают номера в обратном порядке | Случайные |
| Стоящая роль работает | `a_standing_role_loses_its_messages_and_its_queue` |
| Первый конец потери кворума кончает все | `the_restart_waits_for_both_the_role_and_the_quorum` |
| Потеря кворума не действует или останавливает всех, две порчи | Случайные |
| Границу журнала не проверяют до перехода | `a_role_with_an_unknown_boundary_is_silent` |
| «Перезапуск» не ставит проверку итога | `a_returned_decider_checks_the_outcome_on_the_same_tick` |
| «Перезапуск» ставит проверку и для X с итогом | Случайные |
| Обратный порядок X, один номер у всех X, две порчи | `a_returned_decider_goes_by_binding_order` |
| A и B возвращают одну X или идут в порядке операций, две порчи | Случайные |
| Роль с отказом или с применённым COMMIT не повторяет ответ, две порчи | Случайные |
| Роль с одним ABORT не повторяет ответ | `a_side_with_only_an_abort_repeats_its_answer` |
| D возвращает X с одним отказом приёма | `a_returned_decider_skips_operations_without_a_binding` |
| Нет повторов после возврата или после потери кворума, две порчи | Случайные |
| Набор ответивших переживает остановку D или пропадает от остановки A, две порчи | Случайные |
| Края закрытого канала, его направление, первая и вторая копия, пять порч | `a_closed_channel_loses_what_is_sent_before_its_end`, `a_closed_channel_loses_both_copies` |
| Канал закрывают по такту прихода, а не отправки | `a_closed_channel_loses_what_is_sent_before_its_end` |
| Клетка «Остановка» чистит очередь | `a_cell_leaves_the_queue_as_it_is` |
| Плановая остановка скрывает нарушение | `a_cell_wins_over_a_planned_stop` |
| Вход с `process` принят | `parts_of_later_tasks_are_refused` |

### Трасса, orvion-kls.20

| Порча | Красный тест |
|---|---|
| Судьбы шагов не пишут во «Вход», потерянные пропускают, две порчи | `replay_from_the_input_part_gives_the_same_bytes` |
| Неиспользованные решения пропадают | `a_run_stopped_by_the_observer_is_replayed_byte_for_byte` |
| Повтор читает всю трассу | `replay_from_the_input_part_gives_the_same_bytes` |
| Порядок решений случайный, по тексту ключа или с другим порядком участников, три порчи | `decisions_go_by_the_documented_order` |
| Точка меньше на 1, `BOUNDARY` назван `CELL`, точка важнее слова, три порчи | `stop_is_a_point_or_cell_or_boundary` |
| A и B переставлены, неизвестная граница записана нулём, две порчи | `positions_follow_a_b_d_and_an_unknown_boundary_is_a_dash` |
| Вторая копия пропала, потеря записана как `-`, две порчи | `a_second_copy_follows_its_send_after_a_plus` |
| K вместо `ENV`, запись скрыта в шаге остановки, закрытый канал записан тактом, четыре порчи | `a_silent_k_a_stopped_record_and_a_closed_channel` |
| Пустая X или пустые отправки без `-`, две порчи | `events_without_x_have_a_dash_and_their_target` |
| Код вызывающего не записан | `the_code_of_the_caller_and_point_three_are_written` |
| Лишнее поле в шаге, нет последнего LF, две порчи | `the_trace_has_only_the_allowed_fields` |
| SHA-256: дополнение | `lengths_around_the_padding_border` |
| SHA-256: длина в байтах, функция выбора, один блок, три порчи | `published_examples_of_fips_180_4` |
| SHA-256: длина в 16 битах | `a_million_letters_match_the_published_example` |

### Наблюдатель, orvion-kls.23

| Порча | Красный тест |
|---|---|
| STOP выключен, не учитывает ожидание или видит плановую остановку, три порчи | `an_unexpected_halt_is_stop_and_a_planned_stop_is_not` |
| RANGE без знака | `a_negative_balance_is_range` |
| RANGE без предела или без ожидаемого зачисления, две порчи | `a_recipient_over_the_limit_is_range` |
| RANGE без связанного или начисленного, три порчи | `range_counts_the_reserve_and_the_accrued_fee` |
| Каждый из наборов 1 и 3–9 не проверяют или проверяют не полностью, 16 порч | `each_of_the_nine_impossible_sets_is_set` |
| Свидетельство на высоте T считают поздним | `three_hundred_runs_without_faults_are_clean_after_every_step` |
| Сверяют только X или только пару комиссии привязки, две порчи | `a_participant_with_another_fee_pair_of_the_input_is_set` |
| ONCE не видит второе применение или второй итог, второе применение входит в остатки, три порчи | `a_second_commit_at_the_sender_is_once`, `a_second_equal_result_is_once` |
| SET и ONCE переставлены | `each_of_the_nine_impossible_sets_is_set` |
| SUM выключена | `a_short_return_at_the_sender_is_sum_without_a_substituted_sum` |
| Сумма без сожжённого, неверная сумма в пути, три порчи | `the_paid_sum_drops_by_the_burned_half_when_the_sender_applies`, `the_sum_is_107_after_every_event_of_t02` |
| KEY выключена | `two_commits_of_one_replay_key_are_key` |
| `replay_key` без отправителя, статус как связь запроса, две порчи | `a_clean_run_with_request_rows_has_no_violation` |
| REFUSAL выключена или смотрит только A, две порчи | `a_false_refusal_of_the_recipient_is_refusal` |
| SLICE выключена, срез закрыт по одной стороне, две порчи | `an_abort_at_the_sender_only_keeps_the_sum_but_the_slice_is_pending` |
| REF выключена | `a_short_debit_on_a_closed_slice_is_ref` |
| REF не знает пар строк `request` или берёт пару строки с другой суммой, две порчи | `a_binding_with_the_fee_pair_of_a_request_row_passes_ref`, `a_fee_pair_of_a_row_with_another_amount_is_ref` |
| REPLY: ответы без записи, по порче на условие строки таблицы | `every_answer_without_a_record_is_checked_against_the_request_and_the_journal` |
| REPLY: сеть, право обращения, номер карты, три порчи | `a_foreign_request_is_refused_and_a_stale_map_is_proved` |
| REPLY: запись не сверяют с журналом перед ней, девять порч | `an_answer_needs_a_record_that_follows_from_the_prefix` |
| REPLY: намерение связи, X записи, старая карта, нет разрешения или оно неверно, лишний отказ связи и повтору, семь порч | `an_answer_needs_a_record_that_follows_from_the_prefix` |
| REPLY: подходит запись другой X или другой стороны, семь порч | `an_answer_needs_a_record_of_its_own_operation` |
| REPLY: ответ без опоры на запись итога, учёта или применения, четыре порчи | `answers_of_a_timer_and_a_restart_come_from_records` |
| REPLY: PENDING без вопроса, без привязки или при готовом итоге, три порчи | `a_pending_to_a_participant_needs_a_binding_without_a_result` |
| REPLY: ложное «не применён» | `not_applied_is_true_only_without_an_apply_record` |
| REPLY: к записи подходит любой ответ, REPLY выключена, две порчи | `an_answer_from_a_record_needs_that_record` |
| Неизвестная граница прочитана как пустой журнал | `an_unknown_boundary_is_not_an_empty_journal` |
| Наблюдатель берёт состояние роли | `the_observer_reads_role_state_only_for_the_reply_type` |

### Не меняют поведения

| Порча | Почему её нельзя поймать |
|---|---|
| Очередь не знает о закрытом канале | Ведущий уже передал ей две пустые копии |
| Проверки итога после возврата получают одно место | Сортировка устойчива: порядок остаётся порядком привязки |
| Сработавшую строку с `event` не помнят | Номер события роли не повторяется |
| В точке 5 A и B отправляют, только если план не пуст | Если есть что отправить, план не пуст |
| D без кворума не останавливают | Без кворума D событий не принимает, счёт не идёт |
| Набор 2 не проверяют | Второй другой итог всегда попадает в набор 4, 5, 6, 7 или 9: высота D в принятом журнале только растёт |
