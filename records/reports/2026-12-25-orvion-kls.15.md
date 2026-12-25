# orvion-kls.15: ключ сообщения и судьба по решениям

**Результат.** В commit `1d2ec293e3eb64634afbe4a3a38003c0c749e608` пакет `simulator` получил модуль [fates.rs](../../crates/simulator/src/fates.rs). Он даёт каждой отправке [ключ](../../docs/d4/a19-verification.md#message-key), назначает ей судьбу и записывает судьбу под ключом. Повтор берёт решения и не вызывает генератор.

Отдельного счётчика ключей нет: следующий номер берут из записанных судеб. Поэтому копия состояния копирует и номера.

## Отчёт о проверке

| № | Графа | Ответ |
|---:|---|---|
| 1 | Проверка | Тесты одного модуля. Требование DEV-03, проверка [Z01](../../docs/d4/a19-verification-examples.md#answers) · е |
| 2 | Итог | Пройдено, У3, этап P0. Гипотезы нет |
| 3 | Не доказано | Что ведущий вызывает модуль верно: ведущего, закрытых каналов и трассы ещё нет. Сборка на [СБ1](../../docs/d2/a18-development.md#toolchain): `ci/vm.sh` не запускали. Одинаковый ответ на x86-64 не проверен |
| 4 | Версия | Commit выше, `rustc 1.100.1 (20ddd0171 2026-11-25)`, `cargo 1.100.1`, `clippy 0.1.100`, `rustfmt 1.11.0`, внешних пакетов 0. Подписей нет |
| 5 | Среда | Машина разработки, macOS 27.3 на ARM64. Это не СБ1. Сети, узлов и часов в проверке нет |
| 6 | Вход | Тесты в `fates.rs`: seed 1, такт 30, явные решения заданы в тестах |
| 7 | Команда | Из корня, по одной: `cargo fmt --all -- --check`, `cargo build --workspace --locked`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `set -o pipefail; cargo test --workspace --locked 2>&1 \| python3 ci/tests.py`. Для документа: `python3 -B records/evidence/orvion-w59/check_links.py` |
| 8 | Ожидалось и получено | Четыре команды — код 0. Выполнено 162 теста, из них в `simulator` 102: 90 прежних и 12 новых. Упавших, пропущенных и отфильтрованных 0, ошибок сверки 0. Ссылки: ошибок 0 |
| 9 | Намеренные ошибки и контроль | Восемь порч по одной, пойманы все, [таблица](#mutants). До кода, на `todo!()`, упали все 10 тестов первой редакции, прежние 90 прошли |
| 10 | Измерения | Нет: задача сверяет ответы |
| 11 | Пропуски и сбои | Команды 2 и 3 из [A18](../../docs/d2/a18-development.md#commands) отдельно не запускали. Вместо команды 1 взяты только версии инструментов, без `rustc -Vv`. Первая редакция тестов (`443babd`) не ловила две порчи: две нижние строки [таблицы](#mutants) |
| 12 | Артефакты | Только файлы в Git. Журналы команд не сохраняют |
| 13 | Остаточный риск | Вызывающий может вызвать `send` для второй копии или намеренной подачи и сдвинуть номера. Записанные судьбы идут в порядке ключей, а не отправок |
| 14 | Кто | Исполнитель — агент. Проверяющий — другой агент, он прочитал первую редакцию: код верен, два пробела в тестах закрыты в commit выше. Новые тесты он не читал. 25 декабря 2026 года |

## Критерии приёмки

Тесты лежат в `fates.rs`.

| AC | Свидетельство |
|---|---|
| AC-1 | `the_second_send_of_the_same_message_is_number_two`: `PREPARED:B:D:X1:2` |
| AC-2 | `draw_takes_four_answers_and_the_decision_wins`: четыре ответа на отправку, с явным решением тоже, действует решение. `replay_of_the_record_gives_the_same_fates_without_the_generator`: 20 отправок, счётчик ответов 0. `draw_without_decisions_starts_at_answer_32`: без решений во входе счётчик 31, первая судьба из ответов 32–35. `draw_loses_nothing_from_tick_400`: такт отправки идёт в розыгрыш |
| AC-3 | `a_message_without_a_decision_takes_one_tick` |
| AC-4 | `removing_an_operation_keeps_the_fates_of_the_other` |
| AC-5 | `a_lost_first_copy_and_an_arriving_second_one`: в очереди часов только вторая копия, на такте 42. Следующий номер 2 |
| AC-6 | `each_of_the_four_parts_has_its_own_numbers`: с потерей и со второй копией |
| AC-7 | `unused_decisions_are_listed`: в розыгрыше и в повторе |
| AC-8 | `a_copy_goes_on_from_the_same_place`: те же ключи, судьбы и состояние генератора |
| AC-9 | `a_message_without_a_decision_takes_one_tick`: записаны все три отправки |

Отказ розыгрыша без числового seed (R-3) проверяет `draw_without_a_seed_is_refused`.

**Счётчик ответов в розыгрыше.** `Fates::new` берёт 31 ответ, которые по [порядку розыгрышей](../../docs/d4/a19-verification.md#random) уходят до первой отправки. Поэтому счётчик равен 31 и ещё по четыре на отправку. AC-2 прочитан как «по четыре на отправку».

<a id="mutants"></a>

## Намеренные ошибки

| Порча | Красный тест |
|---|---|
| Номер считают без X | `a_message_without_a_decision_takes_one_tick`, `removing_an_operation_keeps_the_fates_of_the_other`, `each_of_the_four_parts_has_its_own_numbers` |
| При явном решении ответы не берут | `draw_takes_four_answers_and_the_decision_wins` |
| Разыгранная судьба сильнее решения | `draw_takes_four_answers_and_the_decision_wins` |
| 31 ответ до первой отправки не берут | `draw_takes_four_answers_and_the_decision_wins` |
| Использованные решения тоже в списке неиспользованных | `unused_decisions_are_listed` |
| Задержка по умолчанию 2 такта | `a_message_without_a_decision_takes_one_tick` |
| 31 ответ берут только при непустых решениях входа | `draw_without_decisions_starts_at_answer_32`, `draw_loses_nothing_from_tick_400` |
| В розыгрыш отдают такт 0 вместо такта отправки | `draw_loses_nothing_from_tick_400` |
