# orvion-kls.33: 28 запрещённых клеток и девять недостижимых наборов

**Результат.** В commit `3b211c66063f4d30929ad81698d61d346ca5c34c` каждая из 28 клеток «Остановка» [таблиц A10](../../docs/d3/a10-ledger.md#a10-2) исполнена, и роль в ней остановилась. Каждый из девяти [недостижимых наборов](../../docs/d3/a10-ledger.md#impossible) получил код SET. Дефектов в коде модели проверка не нашла, его не меняли.

- **26 клеток — подачей.** 41 прогон: D — 13, участники — 16, K — 12. Клетки D и участников пройдены для A и для B.
- **Две клетки D — тестом одной роли.** Это PREPARED и отказ от i при COMMIT, когда свидетельств i нет. Прогон туда не приходит: COMMIT записан только при обоих свидетельствах.
- **Проверка сама проверена.** Роль, которая промолчала или продолжила, даёт «нарушение» и код выхода 1 во всех 41 прогонах.

Список «клетка → вход» лежит в [cells.rs](../../crates/integration-tests/src/verdict/cells.rs), вывод — в [папке доказательств](../evidence/orvion-kls.33/cells.txt).

## Решения

| Вопрос | Ответ | Почему |
|---|---|---|
| Чем закрыть две клетки D | Тестом одной роли, У3. Записано в [#cells](../../docs/d4/a19-verification.md#cells) и условии 4 [выхода P0](../../docs/d4/a19-verification.md#p0-exit) | Так же уже закрывают недостижимые клетки K. Запись в настоящий журнал в обход правил дала бы ведущему состояние, которого не бывает |
| Что считать клеткой | Пару «строка, столбец» | Имён `cell=` меньше: `REFUSED:COMMIT` стоит в двух строках. Тест сверяет строку с именем события, а столбец — с состоянием |
| Как подменить роль | В шаге, который видит вердикт, остановки нет. Остальные шаги даёт прогон без подачи | Память роли от такой подачи не меняется. Порчи настоящего кода ролей дали тот же код STOP |

Два набора отдельно не подать. «Два разных итога» нарушает и набор об ABORT по сроку, «COMMIT без своей подготовки» — и набор о свидетельстве без записи. Это названо рядом со входом. Проверку «проводка без подготовки» отдельно держит [тест наблюдателя](../../crates/integration-tests/src/observer/tests.rs).

## Отчёт о проверке

| № | Графа | Ответ |
|---:|---|---|
| 1 | Проверка | Критерии этой задачи: отдельного номера T или ДП нет. Требования TX-03.a, TX-03.b |
| 2 | Итог | Пройдено, У3, этап P0. Гипотезы нет |
| 3 | Не доказано | Остальные клетки таблиц и всё условие 4: их список собирает orvion-kls.39. Клетки окна W: в P0 окна нет |
| 4 | Версия | Commit выше, Rust 1.100.1 из `rust-toolchain.toml`, внешних пакетов 0 |
| 5 | Среда | Машина разработки, macOS на ARM64, и образ [СБ1](../../docs/d2/a18-development.md#toolchain) |
| 6 | Вход | Таблицы `WORLDS`, `CELLS`, `RIGHT` и `SETS` в cells.rs |
| 7 | Команда | `cargo test --locked -p integration-tests verdict::cells -- --show-output`, `cargo metadata --locked --format-version 1 \| python3 ci/graph.py`, `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `set -o pipefail; cargo test --workspace --locked 2>&1 \| python3 ci/tests.py`, `python3 -B records/evidence/orvion-w59/check_links.py`, `bash ci/vm.sh` |
| 8 | Ожидалось и получено | Код 0 у всех. Напечатано «Клетки «Остановка»: 28» и «Недостижимые наборы: 9». Верное содержание в четырёх клетках роль не останавливает: шесть прогонов. Всего 523 теста, было 520. Упавших, пропущенных и отфильтрованных 0. `ci/vm.sh` на последнем commit ветки, вместе с этим отчётом: код 0, «ВСЁ СОВПАЛО» |
| 9 | Намеренные ошибки и контроль | [35 порч по одной](#mutants), пойманы все. Девять входов наборов без правки дают код 0 |
| 10 | Измерения | Нет: задача сверяет ответы |
| 11 | Пропуски и сбои | Читатель нашёл дыру: вход другой клетки под чужой подписью оставлял счёт 28. Теперь подпись сверена с именем клетки, две такие порчи таблицы красные |
| 12 | Артефакты | [Вывод теста](../evidence/orvion-kls.33/cells.txt). Срок — пока живёт репозиторий |
| 13 | Остаточный риск | Равенство высоты и T у ответа «X не привязана» и сравнение каждого поля привязки держат другие тесты, не эти |
| 14 | Кто | Исполнитель — агент. Проверяющий — другой агент: он прочитал тесты и A19, запустил тесты и 13 своих порч. Семь поймал этот модуль, пять — другие тесты. Одна равносильна верному коду: два разных итога всегда нарушают и другой набор. 26 декабря 2026 года |

## Критерии приёмки

| AC | Свидетельство |
|---|---|
| AC-1 | `every_stop_cell_stops_the_role`, `the_right_content_does_not_stop_the_role`: 28 клеток, 41 и 6 прогонов, четыре случая одной роли |
| AC-2 | Тот же тест: клетка в `expect`, пустые запись и отправки, журналы и остатки до и после шага равны |
| AC-3 | `every_impossible_set_is_named`: девять кодов SET, без правки `code=-` |
| AC-4 | Строки «молчит» и «продолжает» в выводе: 82 раза код выхода 1 |
| AC-5 | [Порчи](#mutants), первые 28 |
| AC-6 | [#cells](../../docs/d4/a19-verification.md#cells) и условие 4 в [выходе P0](../../docs/d4/a19-verification.md#p0-exit) |

<a id="mutants"></a>

## Порчи

Каждую вносили по одной в копию дерева. В порче клетки остановка заменена пустым шагом только для этой строки и столбца. В порче набора наблюдатель эту проверку не делает.

| Порча | Красный тест |
|---|---|
| D · Другое свидетельство i · Ждёт | `every_stop_cell_stops_the_role` |
| D · Другое свидетельство i · COMMIT | `every_stop_cell_stops_the_role` |
| D · Другое свидетельство i · ABORT | `every_stop_cell_stops_the_role` |
| D · PREPARED от i, свидетельств i нет · COMMIT | `every_stop_cell_stops_the_role` |
| D · Отказ i, свидетельств i нет · COMMIT | `every_stop_cell_stops_the_role` |
| D · Ответ о применении от i · Ждёт | `every_stop_cell_stops_the_role` |
| D · Ответ о применении от i · COMMIT | `every_stop_cell_stops_the_role` |
| D · Ответ о применении от i · ABORT | `every_stop_cell_stops_the_role` |
| A и B · Другая привязка · Готов | `every_stop_cell_stops_the_role` |
| A и B · Другая привязка · Отказал | `every_stop_cell_stops_the_role` |
| A и B · Другая привязка · Применил COMMIT | `every_stop_cell_stops_the_role` |
| A и B · Другая привязка · Применил ABORT | `every_stop_cell_stops_the_role` |
| A и B · COMMIT от D · Нет записей | `every_stop_cell_stops_the_role` |
| A и B · COMMIT от D · Отказал | `every_stop_cell_stops_the_role` |
| A и B · COMMIT от D · Применил ABORT | `every_stop_cell_stops_the_role` |
| A и B · ABORT от D · Применил COMMIT | `every_stop_cell_stops_the_role` |
| K · IDEMPOTENCY_CONFLICT · X сохранена | `every_stop_cell_stops_the_role` |
| K · IDEMPOTENCY_CONFLICT · X принята | `every_stop_cell_stops_the_role` |
| K · IDEMPOTENCY_CONFLICT · Итог известен | `every_stop_cell_stops_the_role` |
| K · IDEMPOTENCY_CONFLICT · Завершено | `every_stop_cell_stops_the_role` |
| K · X не привязана, высота больше T · X принята | `every_stop_cell_stops_the_role` |
| K · X не привязана, высота больше T · Итог известен | `every_stop_cell_stops_the_role` |
| K · X не привязана, высота больше T · Завершено | `every_stop_cell_stops_the_role` |
| K · EXPIRED · X принята | `every_stop_cell_stops_the_role` |
| K · EXPIRED · Итог известен | `every_stop_cell_stops_the_role` |
| K · EXPIRED · Завершено | `every_stop_cell_stops_the_role` |
| K · Другой итог · Итог известен | `every_stop_cell_stops_the_role` |
| K · Другой итог · Завершено | `every_stop_cell_stops_the_role` |
| Набор: применён без итога | `every_impossible_set_is_named` |
| Набор: запись без привязки | `every_impossible_set_is_named` |
| Набор: COMMIT без двух PREPARED | `every_impossible_set_is_named` |
| Набор: ABORT до срока | `every_impossible_set_is_named` |
| Набор: ABORT по отказу без отказа | `every_impossible_set_is_named` |
| Набор: свидетельство без записи | `every_impossible_set_is_named` |
| Набор: подготовка и отказ | `every_impossible_set_is_named` |
