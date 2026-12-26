# orvion-kls.29: эталоны E16–E20 в коде

**Результат.** В commit `4a7a58b23bc3a86f791e295659afb4367447e6ad` 13 тестов проводят входы E16–E20 и получают ответы документа. Наблюдатель узнал все четыре недостижимых набора. Учебная комиссия M3 списана один раз. Код модели и документы менять не пришлось.

- **Тесты.** [examples.rs](../../crates/integration-tests/src/examples.rs): по тесту на каждую букву E16 и на E17, E18, E19, один прогон E20 на пять номеров.
- **Таблицы.** Ответы тест читает прямо из [A10.4](../../docs/d3/a10-examples.md#answers).
- **Наборы.** Недостижимый набор получают [правкой копии журнала](../../docs/d4/a19-verification.md#cells) верного прогона.

<a id="t02-fee"></a>

## T02-FEE

Это [отдельная проверка](../../docs/d4/a19-verification.md#paid) платного перевода в профиле M3. В вердикт T02 она не входит, её провал T02 не отменяет.

| Прогон | Имя в трассе | Вердикт |
|---|---|---|
| E17, итог первым применил A | `T02_FEE_E17` | Пройден. Повтор COMMIT у обеих сторон ничего не изменил |
| E18, итог первым применил B | `T02_FEE_E18` | Пройден |
| E19, ABORT по сроку | `T02_FEE_E19` | Пройден. 2 514 возвращены полностью |
| E20, лимит комиссии и замена | `T02_FEE_E20` | Пройден. COMMIT один |

Вердикт T02-FEE: пройдена.

<a id="edits"></a>

## Правки кода и документа

Правок нет: ответы модели совпали с ручным расчётом. Изменены только тесты и число тестов в `ci/tests.txt`.

## Решения

| Вопрос | Ответ | Почему |
|---|---|---|
| Как делят сумму в пути в E16 · и | По Y — связанное у A, по X — остальное | COMMIT по X у A уже применён, поэтому связано только 25 по Y |
| Сколько свидетельств по Y в E16 · и | Одно, от B | Документ числа не называет. Со вторым D записал бы итог |
| Как проверяют доли 6 и 3 | Никак: сверяют сумму 9 | В записях P0 долей нет, их задаёт расчётная модель [A14](../../docs/d3/a14-economy.md#charge) |

## Отчёт о проверке

| № | Графа | Ответ |
|---:|---|---|
| 1 | Проверка | E16–E20, требования TX-01.b, TX-03.c, ECO-03.c и TX-03.g |
| 2 | Итог | Пройдено, У3, этап P0. Гипотезы нет |
| 3 | Не доказано | В E16 · ж нарушены сразу два правила о недостижимых наборах, поэтому этот тест не показывает, какое из них сработало. Плату сети и доли начисленного P0 не проверяет |
| 4 | Версия | Commit выше, Rust 1.100.1 из `rust-toolchain.toml`, внешних пакетов 0 |
| 5 | Среда | Машина разработки, macOS на ARM64, и образ [СБ1](../../docs/d2/a18-development.md#toolchain) |
| 6 | Вход | [Входы A10.4](../../docs/d3/a10-examples.md#inputs), записанные строками трассы в [examples.rs](../../crates/integration-tests/src/examples.rs) |
| 7 | Команда | `cargo metadata --locked --format-version 1 \| python3 ci/graph.py`, `cargo fmt --all -- --check`, `cargo build --workspace --locked`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `set -o pipefail; cargo test --workspace --locked 2>&1 \| python3 ci/tests.py`, `python3 -B records/evidence/orvion-w59/check_links.py`, `bash ci/vm.sh` |
| 8 | Ожидалось и получено | Код 0 у всех. Выполнено 504 теста: в `integration-tests` 161, было 148. Упавших, пропущенных и отфильтрованных 0. `ci/vm.sh` на последнем commit ветки, вместе с этим отчётом: код 0, «ВСЁ СОВПАЛО» |
| 9 | Намеренные ошибки и контроль | [Таблицы](#cells): 344 порчи, пойманы все. [Код](#mutants): 87 порч по одной, эталоны поймали 84. Остальные три ловят другие тесты проекта |
| 10 | Измерения | Порога у задачи нет |
| 11 | Пропуски и сбои | Порчи показали, что тест читал таблицу E20 вместе с таблицей следующего раздела. Граница раздела исправлена. Чтение дало две мелочи: лишнюю сверку и комментарий, который обещал больше теста. Обе исправлены, после правок все команды, кроме `ci/vm.sh`, повторены |
| 12 | Артефакты | Только файлы в Git |
| 13 | Остаточный риск | Таблицы читают по тексту. Если в документе изменят слова ответа, тест упадёт, даже когда смысл прежний |
| 14 | Кто | Исполнитель — агент. Проверяющий — другой агент: он прочитал тесты, эталоны и изменение `ci/`. Команд он не запускал. Правки по его замечаниям он отдельно не читал. 26 декабря 2026 года |

## Критерии приёмки

| AC | Свидетельство |
|---|---|
| AC-1 | Девять тестов `e16_…`, `e17_…`, `e18_…`, `e19_…` и `e20_the_fee_limit_and_the_replacement` |
| AC-2 | `reachable` в пяти тестах E16: а, б, в, е и и |
| AC-3 | `unreachable_set` в четырёх тестах E16: г, д, ж и з |
| AC-4 | `compare` в тестах E17–E19, повтор — `e17_a_paid_commit_is_applied_by_a_first` |
| AC-5 | `e20_the_fee_limit_and_the_replacement` |
| AC-6 | `t02_fee` сверяет имя в трассе, [раздел T02-FEE](#t02-fee) |
| AC-7 | [Порчи таблиц](#cells), `ci/tests.py`: ошибок сверки 0, `ci/graph.py` прежний, [список правок](#edits) пуст |

<a id="cells"></a>

## Порчи таблиц

В копии дерева по одной меняли каждую ячейку и каждую ячейку заголовка и удаляли каждую строку. Каждая порча уронила хотя бы один тест.

| Раздел | Ячейки | Заголовок | Строки |
|---|---:|---:|---:|
| E16 | 45 | 5 | 9 |
| E17 и E18 | 121 | 11 | 11 |
| E19 | 99 | 11 | 9 |
| E20 | 15 | 3 | 5 |

<a id="mutants"></a>

## Порчи кода

Запускали все 53 теста эталонов, назван первый красный. Для трёх выживших запускали все тесты проекта.

| Порча | Красный тест |
|---|---|
| Сжигают всю базу | `e17_a_paid_commit_is_applied_by_a_first` |
| Половину базы округляют вверх | `e17_a_paid_commit_is_applied_by_a_first` |
| Комиссию не связывают | `e17_a_paid_commit_is_applied_by_a_first` |
| Занятый ключ не видят | `e20_the_fee_limit_and_the_replacement` |
| Лимит комиссии не проверяют | `e20_the_fee_limit_and_the_replacement` |
| FEE_LIMIT без записи | `e20_the_fee_limit_and_the_replacement` |
| База и комиссия перепутаны | `e17_a_paid_commit_is_applied_by_a_first` |
| Сожжённое не пишут | `e17_a_paid_commit_is_applied_by_a_first` |
| Начисленное не пишут | `e17_a_paid_commit_is_applied_by_a_first` |
| Повтор итога применяют снова | `e07_b_the_decider_stops_before_both_answers` |
| Наблюдатель: начисленного нет | `e17_a_paid_commit_is_applied_by_a_first` |
| Наблюдатель: COMMIT без полного набора верен | `e16_d_a_commit_with_one_prepared` |
| Наблюдатель: ABORT на высоте T верен | `e16_z_an_abort_by_the_deadline_at_the_deadline` |
| Наблюдатель: применение без итога верно | `e16_g_an_applied_commit_without_an_outcome` |
| Наблюдатель: SET не называют | `e16_d_a_commit_with_one_prepared` |
| Старую карту принимают | `e09_every_request_gets_its_answer` |
| Другое содержание под R — повтор | `e09_every_request_gets_its_answer` |
| Записанный ключ не узнают | `e09_4_a_stop_on_a_read_keeps_one_answer` |
| Повтор карту проверяет раньше ключа | Не эталон: `intake::tests::ac2_repeat_with_a_new_signature_returns_the_saved_answer` |
| Связь запроса не пишут | `e09_8_a_stop_on_a_link_keeps_one_answer` |
| То же право принимают | `e10_zh_the_same_right_is_refused_and_the_key_stays_free` |
| Приём на высоте T запрещён | `e12_z_everything_at_the_deadline_is_in_time` |
| Приём после T разрешён | `e12_zh_a_request_after_the_deadline_is_denied` |
| EXPIRED без записи | `e12_zh_a_request_after_the_deadline_is_denied` |
| Весь остаток не отдают | `e10_g_the_whole_balance_is_paid` |
| Предел B без ожидаемых | `e11_v_an_expected_credit_counts_in_the_limit` |
| LIMIT как RECIPIENT | `e11_b_the_recipient_refuses_above_the_limit` |
| Сумма 0 — намерение | `e10_a_zero_is_not_an_amount` |
| Точка 1 пишет запись | `e09_4_a_stop_on_a_read_keeps_one_answer` |
| Точка 2 пишет запись | `e09_4_a_stop_on_a_read_keeps_one_answer` |
| Точка 3 пишет запись | `e09_4_a_stop_on_a_read_keeps_one_answer` |
| Точка 5 молчит | `e08_the_outcome_survives_the_deadline_and_a_stop` |
| A считает связанное свободным | `e14_b_the_first_payment_leaves_too_little` |
| CONFLICT как INSUFFICIENT | `e14_b_the_first_payment_leaves_too_little` |
| INSUFFICIENT как CONFLICT | `e10_d_one_unit_more_is_refused` |
| Запрет зачисления не видят | `e05_the_recipient_refuses` |
| RECIPIENT как LIMIT | `e05_the_recipient_refuses` |
| На повтор подготовки молчат | `e06_a_late_request_after_abort_writes_nothing` |
| Поздний запрос после ABORT готовят заново | `e06_a_late_request_after_abort_writes_nothing` |
| Зачисление отменяют при COMMIT | `e01_commit_is_applied_by_a_first` |
| Резерв при ABORT списывают | `e03_abort_by_the_deadline_is_applied_by_a_first` |
| Участник отвечает другим итогом | `e01_commit_is_applied_by_a_first` |
| Подготовленный не спрашивает об итоге | `e13_a_without_a_quorum_nothing_is_decided` |
| Срок T не включают | `e12_b_evidence_at_the_deadline_counts` |
| Свидетельство учитывают и после срока | `e12_e_a_refusal_after_the_deadline_does_not_count` |
| ABORT на высоте T | `e13_b_the_answer_is_counted_first_after_the_quorum_returns` |
| ABORT по сроку не пишут | `e03_abort_by_the_deadline_is_applied_by_a_first` |
| Отказ считают согласием | `e05_the_recipient_refuses` |
| Отказ назван сроком | `e05_the_recipient_refuses` |
| Срок назван отказом | `e03_abort_by_the_deadline_is_applied_by_a_first` |
| Хватает одного PREPARED | `e01_commit_is_applied_by_a_first` |
| Итог уходит только первому | `e01_commit_is_applied_by_a_first` |
| Итог пишут второй раз | `e07_b_the_decider_stops_before_both_answers` |
| Подготовку просят и у ответивших | Не эталон: `decision::tests::ac5_local_time_repeats_to_those_who_did_not_answer` |
| Итог повторяют и ответившим | `e17_a_paid_commit_is_applied_by_a_first` |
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
