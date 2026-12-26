# orvion-kls.28: эталоны E09–E12 и остановки D на трёх видах записи

**Результат.** В commit `8f4e45490462be420be4ae40603c8cd3d59a144a` 22 теста проводят входы E09–E12 и получают ответы документа. D останавливали в пяти точках на чтении, связи запроса и отказе приёма: во всех 15 случаях запись одна и ответ верный. Код модели менять не пришлось.

- **Тесты.** [examples.rs](../../crates/integration-tests/src/examples.rs): один прогон E09 на восемь номеров, по тесту на каждую букву E10, E11 и E12 и три теста остановок.
- **Таблицы.** Ответы тест читает прямо из [A10.4](../../docs/d3/a10-examples.md#answers).
- **Остановки.** Каждый случай печатает строку с записью и точкой.

<a id="edits"></a>

## Правки кода и документа

- Код модели: правок нет.
- [A19](../../docs/d4/a19-verification.md#p0-exit): под условием 3 названо исключение для E10 · а, б и е. Причина: намерения с такой суммой в `types` нет, поэтому D запроса не получает.

## Решения

| Вопрос | Ответ | Почему |
|---|---|---|
| Кто отвечает на сумму 0, −1 и 10¹² | Чтение K1 в `types` | D получает уже прочитанный запрос. Новый путь в D существовал бы только для теста. Ответ «отказ формы» самого D проверяет E10 · ж |
| Когда подают второй запрос статуса | После COMMIT | Новое чтение даёт COMMIT, повтор — прежний PENDING. Так видно, была ли запись |
| Откуда берут отказ приёма | Из двух строк `request` с ключом операции. Сама операция идёт позже | Иначе запрос повторил бы ещё и K |
| Как в E12 · г высота 51 встаёт раньше итога | D стоит сразу после учёта. Высоту подают снова, и она раньше проверки итога | Без остановки проверка идёт сразу за учётом |

## Отчёт о проверке

| № | Графа | Ответ |
|---:|---|---|
| 1 | Проверка | E09–E12, требования TX-01.b и TX-03.c, остановки из [условия 3](../../docs/d4/a19-verification.md#p0-exit) |
| 2 | Итог | Пройдено, У3, этап P0. Гипотезы нет |
| 3 | Не доказано | Ответ D на сумму вне 1–MAX: такой запрос до него не доходит. Повреждение принятой записи P0 не моделирует |
| 4 | Версия | Commit выше, Rust 1.100.1 из `rust-toolchain.toml`, внешних пакетов 0 |
| 5 | Среда | Машина разработки, macOS на ARM64, и образ [СБ1](../../docs/d2/a18-development.md#toolchain) |
| 6 | Вход | [Входы A10.4](../../docs/d3/a10-examples.md#inputs), записанные строками трассы в [examples.rs](../../crates/integration-tests/src/examples.rs) |
| 7 | Команда | `cargo metadata --locked --format-version 1 \| python3 ci/graph.py`, `cargo fmt --all -- --check`, `cargo build --workspace --locked`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `set -o pipefail; cargo test --workspace --locked 2>&1 \| python3 ci/tests.py`, `cargo test --locked -p integration-tests --lib examples:: -- --show-output`, `python3 -B records/evidence/orvion-w59/check_links.py`, `bash ci/vm.sh` |
| 8 | Ожидалось и получено | Код 0 у всех. Выполнен 491 тест: в `integration-tests` 148, было 126. Упавших, пропущенных и отфильтрованных 0. Напечатано 15 случаев остановки. `ci/vm.sh` на последнем commit ветки, вместе с этим отчётом: код 0, «ВСЁ СОВПАЛО» |
| 9 | Намеренные ошибки и контроль | [Таблицы](#cells): 124 порчи, пойманы все. [Код](#mutants): 72 порчи по одной, эталоны поймали 68. Остальные четыре ловят другие тесты проекта |
| 10 | Измерения | Порога у задачи нет |
| 11 | Пропуски и сбои | Черновой прогон E10 · д ждал неверное число записей, ошибка была во входе. Проверяющий не нашёл блокеров и предложил три мелочи, все внесены: комментарий, ссылка в A19, сверка точки остановки |
| 12 | Артефакты | Только файлы в Git |
| 13 | Остаточный риск | Таблицы читают по тексту. Если в документе изменят слова ответа, тест упадёт, даже когда смысл прежний |
| 14 | Кто | Исполнитель — агент. Проверяющий — другой агент: он прочитал тесты, эталоны, строку A19 и изменение `ci/`. Команд он не запускал. Правки по его замечаниям он отдельно не читал. 26 декабря 2026 года |

## Критерии приёмки

| AC | Свидетельство |
|---|---|
| AC-1 | `e09_every_request_gets_its_answer` и по тесту на букву: семь `e10_…`, три `e11_…`, восемь `e12_…` |
| AC-2 | `e09_every_request_gets_its_answer`: вид записи сверен у каждого номера |
| AC-3 | `e10_a_zero_is_not_an_amount`, `e10_b_a_negative_number_is_not_an_amount`, `e10_e_an_amount_above_the_limit_is_not_read`, `e10_zh_the_same_right_is_refused_and_the_key_stays_free` |
| AC-4 | `e11_v_an_expected_credit_counts_in_the_limit`, `in_time` в семи тестах E12, `e12_zh_a_request_after_the_deadline_is_denied` |
| AC-5 | Вывод `five_points`: 15 строк «остановка D» |
| AC-6, AC-7 | `five_points` в `e09_4_a_stop_on_a_read_keeps_one_answer`, `e09_8_a_stop_on_a_link_keeps_one_answer`, `e12_zh_a_stop_on_a_denial_keeps_one_answer` |
| AC-8 | [Порчи таблиц](#cells), `ci/tests.py`: ошибок сверки 0, `ci/graph.py` прежний, [список правок](#edits) |

<a id="cells"></a>

## Порчи таблиц

В копии дерева по одной меняли каждую ячейку и каждую ячейку заголовка и удаляли каждую строку. Каждая порча уронила хотя бы один тест.

| Строки | Ячейки | Заголовок | Строки целиком |
|---|---:|---:|---:|
| E09 | 24 | 3 | 8 |
| E10 и E11 | 40 | 4 | 10 |
| E12 | 24 | 3 | 8 |

<a id="mutants"></a>

## Порчи кода

Запускали все 40 тестов эталонов, назван первый красный. Для четырёх выживших запускали все тесты проекта.

| Порча | Красный тест |
|---|---|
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
