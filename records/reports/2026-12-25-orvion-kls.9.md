# orvion-kls.9: переходы и проводки участников A и B

**Результат.** В commit `5f4fd3d9d7cd39997f3d5a7a2f2f6f92f79eb377` пакет `ledger` получил модуль `participant`: переход по одному событию участника даёт не больше одной записи и сообщения D. Ведущего, правил D и окна W в этом коде нет.

Контракт — [проверки до подготовки](../../docs/d3/a10-ledger.md#limits), [участники](../../docs/d3/a10-ledger.md#participant), [комиссия](../../docs/d3/a10-ledger.md#fee) и [шаг роли](../../docs/d4/a19-verification.md#roles).

## Что могут брать следующие задачи

- `participant::step(&Ledger, participant::Event) -> Result<Step<ToDecider>, Stop>`. Состояние переход не меняет.
- `participant::Event`: `Message(ToParticipant)`, `Timeout(OpId)` и `Restart(OpId)`.
- Ведущий предлагает и принимает `Step::record` и только потом отправляет `Step::send`.
- `Restart(OpId)` — строка «Перезапуск» для одной X, без записей по X ответ пустой. Роль выполняет её [по X в порядке первой записи](../../docs/d4/a19-verification.md#faults). Этого порядка в состоянии нет, поэтому ведущий берёт его из журнала.
- `Err(Stop)` — остановка из таблицы. `Stop::Role` — переход вызван для D.
- Остановка по таблице [прекращает и новые подготовки роли](../../docs/d3/a10-ledger.md#a10-2). Переход этого не помнит: это должен делать ведущий.

## Проверка

Среда: macOS 27.3, arm64, `rustc 1.100.1` (20ddd0171), `cargo 1.100.1`. Это не образ [СБ1](../../docs/d2/a18-development.md#toolchain). Команды выполнены из корня дерева.

| Команда | Ответ |
|---|---|
| `cargo fmt --all -- --check` | Код 0 |
| `cargo build --workspace --locked` | Код 0 |
| `cargo clippy --workspace --all-targets --locked -- -D warnings` | Код 0 |
| `cargo test --workspace --locked 2>&1 \| python3 ci/tests.py` | Пройдено 167, упало 0, пропущено 0, ошибок сверки 0. Из них в `ledger` 40, новых 17 |
| `python3 -B records/evidence/orvion-w59/check_links.py` | Файлов 122, ссылок 11389, ошибок 0 |

## Критерии приёмки

| AC | Ответ | Тесты |
|---|---|---|
| AC-1 | Выполнен | `ac1_each_reason_is_given`, `ac1_the_first_broken_line_gives_the_reason`, `ac1_refusal_records_the_unchanged_balances` |
| AC-2 | Выполнен | `ac2_expected_credits_count_towards_the_limit` |
| AC-3 | Выполнен | `ac3_ac12_every_cell_for_the_sender`, `ac3_ac12_every_cell_for_the_recipient`: по 7 строк на 5 колонок. Отказ в колонке «Нет записей» — тесты `ac1_*` |
| AC-4 | Выполнен | `ac4_postings_move_money_once` |
| AC-5 | Выполнен | `ac5_replay_key_is_free_after_abort_and_spent_after_commit` |
| AC-6 | Выполнен | `ac6_commit_burns_half_of_the_base_rounded_down` |
| AC-7 | Выполнен | Помощники `run` и `cell`: каждую предложенную запись принимает `Ledger::accept`, остатки берут из свёртки |
| AC-8 | Выполнен | `ac8_free_money_must_cover_the_sum_and_the_fee`, `ac8_conflict_ends_where_free_plus_reserved_ends` |
| AC-9 | Выполнен | `ac9_bound_money_alone_reaches_the_limit`, `ac9_accrued_fee_alone_reaches_the_limit` |
| AC-10 | Выполнен | `ac10_after_abort_without_prepare_any_binding_gets_the_abort` |
| AC-11 | Выполнен | `ac11_a_request_for_another_side_stops` |
| AC-12 | Выполнен | Строка PENDING в двух тестах `ac3_ac12_*` |

## Намеренные ошибки и контроль

Тесты написаны до правил. На заглушке `step` все 17 новых тестов упали, 23 прежних прошли. Затем правила портили по одной, тест запускали с фильтром по критерию, и код возвращали. Порчи сделаны на commit `dbb006c`, до того как `Restart` получил `op_id`.

| Порча | Кто поймал |
|---|---|
| Сжигание округлено вверх | `ac6_*` |
| В пределе нет связанной суммы | `ac9_bound_money_*` |
| В пределе нет начисленной комиссии | `ac9_accrued_fee_*` |
| В пределе нет ожидаемых зачислений | `ac2_expected_credits_*` |
| Свободно = m + f отклонено | `ac8_*` |
| Нет проверки RECIPIENT | Два теста `ac1_*` |
| Владелец вне X принят как получатель | `ac11_*` |
| Нет проверки REPLAY | `ac5_replay_*` |
| Без сохранённой привязки любая другая даёт остановку | `ac10_*` |
| Истекшее время повторяет применённую X | Два теста `ac3_ac12_*` |

## Решения

- Проверка «владелец — не source и не recipient» действует, пока по X нет записей. С сохранённой привязкой чужая привязка даёт остановку при сравнении. После ABORT без подготовки любая привязка, и чужая, получает «применён ABORT»: так сказано в требовании R-8.
- Остановка из таблицы — это `Stop::Contradiction`.
- По местному времени и после перезапуска участник без записей молчит. По местному времени молчит и применивший: обмен очистки в P0 [не пишут](../../docs/d4/a19-verification.md#p0-out).
- В клетке «другая привязка» и «применил ABORT» слово «Остановка» осталось, поэтому [счёт запрещённых клеток](../../docs/d4/a19-verification.md#cells) прежний. Проверять эту клетку намеренной подачей нужно после подготовки или отказа.

## Не доказано

- `ci/vm.sh` на образе СБ1 не запускали. По заданию его выполняют один раз на сведённой ветке.
- Независимое чтение кода и поиск по D15 не делали.
- Переходы не проверены вместе с правилами D и ведущим.
- Полномочие D участник не проверяет: такое сообщение отбрасывают до таблицы.
