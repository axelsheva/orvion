# orvion-kls.17: роль отправителя K

**Результат.** В commit `6ecfb1b65b58fa19ed25938cbfc25467baf28ee6` K подаёт и повторяет запросы по [таблице отправителя](../../docs/d3/a10-ledger.md#sender) с отличиями P0 из [шага роли](../../docs/d4/a19-verification.md#roles). Каждая из 48 клеток имеет свой тест. Денег K не меняет и итог не решает.

## Отчёт о проверке

| № | Графа | Ответ |
|---:|---|---|
| 1 | Проверка | Клетки отправителя [условия 4 P0](../../docs/d4/a19-verification.md#p0-exit) тестами одной роли, как требуют [запрещённые клетки](../../docs/d4/a19-verification.md#cells). Требования TX-03.d и DEV-03 в части роли K. Ответ [Z15 · к](../../docs/d4/a19-verification-examples.md#answers) |
| 2 | Итог | Пройдено, У3, этап P0. Гипотезы нет |
| 3 | Не доказано | Что роли верны вместе: ведущего, очереди повторов и трассы ещё нет. Сборка на [СБ1](../../docs/d2/a18-development.md#toolchain): `ci/vm.sh` не запускали. Доказательство карты в STALE_MAP: роль берёт номер из входа |
| 4 | Версия | Commit выше, `rustc 1.100.1 (20ddd0171 2026-11-25)`, внешних пакетов 0. Подписей нет |
| 5 | Среда | Машина разработки, macOS (Darwin) на ARM64. Это не СБ1. Сети, узлов и часов в проверке нет |
| 6 | Вход | Тесты в [sender.rs](../../crates/simulator/src/sender.rs): A → B и B → A, 25 единиц M1, T = 50, карта 5. Seed, остатков и сбоев нет |
| 7 | Команда | Из корня, по одной: `cargo fmt --all -- --check`, `cargo build --workspace --locked`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `set -o pipefail; cargo test --workspace --locked 2>&1 \| python3 ci/tests.py`. Для документа: `python3 -B records/evidence/orvion-w59/check_links.py` |
| 8 | Ожидалось и получено | Четыре команды — код 0. Тестов 97, из них в `simulator` 59: 48 клеток, 10 правил и прежняя заглушка. Упавших, пропущенных и отфильтрованных 0. Ссылки: ошибок 0 |
| 9 | Намеренные ошибки и контроль | 7 порч по одной, пойманы все, [таблица](#mutants). До кода переходов на пустом `step` упали 57 тестов из 59 |
| 10 | Измерения | Нет: задача сверяет ответы |
| 11 | Пропуски и сбои | Команды 1–3 из [A18](../../docs/d2/a18-development.md#commands) отдельно не запускали. Первый прогон тестов с заглушкой по ошибке начался в основной копии репозитория, не в рабочей: новых тестов он не видел и свидетельством не служит |
| 12 | Артефакты | Только файлы в Git. Журналы команд не сохраняют |
| 13 | Остаточный риск | Ведущий может подать роли вход, которого таблица не называет: другую сторону, старый номер карты. См. [решения](#decisions) |
| 14 | Кто | Исполнитель — агент. Код другим агентом не читан, это делает ведущая сессия. 25 декабря 2026 года |

## Критерии приёмки

| AC | Свидетельство |
|---|---|
| AC-1 | `retry_keeps_r_and_every_status_takes_a_new_key`: тот же R, S_X1_1 и S_X1_2, после STALE_MAP S_X1_2 с картой 6 |
| AC-2 | 48 тестов из [списка клеток](#cells). Двенадцать клеток с `stop`. В `final_outcome` у «Итог известен» и «Завершено» — тот же итог и другой |
| AC-3 | `closed_x_ignores_late_answers`: пять видов отказа приёма, после каждого поздние ответы, в том числе IDEMPOTENCY_CONFLICT |
| AC-4 | `commit_is_done_after_both_sides`, `questions_go_by_role_name`, `abort_asks_and_waits_only_for_the_source` (это и Z15 · к) |
| AC-5 | `control_silences_k_after_accepted` |
| AC-6 | `not_bound_after_t::saved`, `closed_x_ignores_late_answers`. Правило дописано в [шаг роли](../../docs/d4/a19-verification.md#roles) |

<a id="cells"></a>

## Список «клетка → тест»

Имя теста — `sender::tests::<событие>::<состояние>`. Строки идут в порядке [таблицы A10](../../docs/d3/a10-ledger.md#sender) без «вне окна». Строка без одной из четырёх клеток не соберётся, число тестов держит [tests.txt](../../ci/tests.txt).

| Событие таблицы | `<событие>` | X сохранена | X принята | Итог известен | Завершено |
|---|---|---|---|---|---|
| Ответ «X принята» | `accepted_answer` | `saved` | `accepted` | `known` | `done` |
| Нет ответа или время вышло | `timeout` | `saved` | `accepted` | `known` | `done` |
| STALE_MAP | `stale_map` | `saved` | `accepted` | `known` | `done` |
| IDEMPOTENCY_CONFLICT | `idempotency_conflict` | `saved` | `accepted` | `known` | `done` |
| Отказ формы или разрешения | `form_or_authorization_refusal` | `saved` | `accepted` | `known` | `done` |
| «X не привязана», не больше T | `not_bound_up_to_t` | `saved` | `accepted` | `known` | `done` |
| «X не привязана», больше T | `not_bound_after_t` | `saved` | `accepted` | `known` | `done` |
| FEE_LIMIT | `fee_limit` | `saved` | `accepted` | `known` | `done` |
| EXPIRED | `expired` | `saved` | `accepted` | `known` | `done` |
| PENDING | `pending` | `saved` | `accepted` | `known` | `done` |
| COMMIT или ABORT | `final_outcome` | `saved` | `accepted` | `known` | `done` |
| X применена | `applied_by_a_side` | `saved` | `accepted` | `known` | `done` |

<a id="mutants"></a>

## Намеренные ошибки

| Порча в `sender.rs` | Упало тестов |
|---|---:|
| Срок сравнивают как `>=` T | 4 |
| После STALE_MAP всегда R | 1 |
| После ABORT спрашивают обе стороны | 3 |
| `control` не действует | 1 |
| Номер ключа статуса не растёт | 1 |
| Вопросы идут по направлению денег, не по имени роли | 1 |
| Закрытая X отвечает на события | 2 |

<a id="decisions"></a>

## Решения и расхождения

- **Новый R.** Клетка «X не привязана», не больше T, велит повторить X новым запросом, [A17](../../docs/d3/a17-clients.md#send-table) — новым R. Имя ключа не задано. Взято `<R>_2`, `<R>_3` и далее. Свои запросы K сюда не приводят.
- **STALE_MAP после статуса в «X сохранена».** Таблица велит повторить X и R, R-7 задачи — последний S. Расходятся они, только если в этом состоянии уже пришёл ответ стороны «применён». Код следует R-7: одно правило для всех состояний.
- **Молчание по `control`** включает любой ответ «X принята», PENDING его не включает.
- **Ответы сторон для D** (PREPARED, отказ, «применён») во входе ответа D K пропускает.
- **Длина имён.** Ключи S_X_n и R_n обязаны влезать в 32 знака при n до 9 999. Иначе `new` возвращает ошибку формы: X до 25 знаков, R до 27.

## Что берёт следующая задача

`Sender::new`, `submit_request` (первая передача R), `step(Input) -> Output` и `state`. K открыта, пока состояние не `Done` и не `Closed`. Повтор в очередь ставит orvion-kls.18.
