# orvion-kls.12: симулятор читает вход прогона и отвергает плохой

**Результат.** В commit `5126588b59611b43b8abd4a31f6ac98cbea2b1b3` пакет `simulator` читает все [поля входа](../../docs/d4/a19-verification.md#input) в форме трассы и записывает их обратно без разницы. Плохой вход он отвергает с причиной и номером строки. Формы всех строк записаны в [разделе о трассе](../../docs/d4/a19-verification.md#input-lines).

После чтения кода вторым агентом исправлены две ошибки: вход принимал `nocredit=B,A` и комиссию в профиле M1. Тесты прочитанных значений получили разные числа, и добавлены пропущенные отказы.

## Проверка

Требования: DEV-03. Проверка: T02, только чтение его входа. Прогон не исполняется.

| Что | Ответ |
|---|---|
| Среда | Машина разработки: macOS 27.3, `aarch64-apple-darwin`, `rustc` 1.100.1, `cargo` 1.100.1, `rustfmt` 1.11.0, `clippy` 0.1.100. Это не образ [СБ1](../../docs/d2/a18-development.md#toolchain) |
| Команды 4–6 [A18](../../docs/d2/a18-development.md#commands) | `cargo fmt --all -- --check`, `cargo build --workspace --locked`, `cargo clippy --workspace --all-targets --locked -- -D warnings`. Код 0 |
| Команда 9 | `cargo test --workspace --locked 2>&1 \| python3 ci/tests.py`. Пройдено 61, упало 0, пропущено 0, ошибок сверки 0. Из них в `simulator` 23: 12 тестов входа, 10 тестов розыгрыша и прежний пустой |
| Ссылки | `python3 -B records/evidence/orvion-w59/check_links.py`: ошибок 0 |
| Намеренные ошибки первой редакции | Три порчи, пойманы все: снят порядок строк, снят повтор ключа решения, принят ведущий ноль. Вывод не сохранён |
| Красные тесты до исправления | `a_wrong_value_is_refused_by_its_field` на `nocredit=B,A` и `a_fee_in_m1_is_refused` |
| Намеренные ошибки после исправления | Все пойманы, таблица ниже. Вывод не сохранён |

| Порча | Красный тест |
|---|---|
| Комиссия в строке `request` не проверена | `a_fee_in_m1_is_refused` |
| Комиссия отвергается и в M3 | `an_input_without_optional_lines_is_accepted` и ещё три теста |
| NBSP не считают пробельным знаком | `another_spelling_of_the_input_is_refused` |
| Пустой `control` принят | `an_incomplete_input_is_refused_with_its_reason` |
| `cell=:` принят | `a_wrong_value_is_refused_by_its_field` |
| Положительное поле принимает число больше MAX | `a_wrong_value_is_refused_by_its_field` |
| `steps` и `ticks` переставлены при чтении и записи | `the_forms_of_other_lines_give_their_values` |
| Числа A и B в `records` переставлены при чтении | `the_forms_of_other_lines_give_their_values` |
| `fee` и `fee_limit` переставлены при чтении и записи | `the_forms_of_other_lines_give_their_values` |
| `fee` и `fee_base` переставлены при чтении и записи | `the_forms_of_other_lines_give_their_values` |
| Числа A и B в `records` переставлены при записи | `writing_gives_the_source_bytes` |

## Критерии приёмки

| AC | Свидетельство |
|---|---|
| AC-1 | `every_field_of_the_t02_example_is_read` сравнивает весь прочитанный пример T02 |
| AC-2 | `an_incomplete_input_is_refused_with_its_reason` (R-2), `a_repeat_is_refused` (R-7), `a_wrong_value_is_refused_by_its_field` и `another_spelling_of_the_input_is_refused` (R-8), `a_refusal_names_the_line` (R-10), `a_fee_in_m1_is_refused` (R-8) |
| AC-3 | `an_input_without_optional_lines_is_accepted`. Там же верны комиссия выше лимита (профиль M3), T ниже высоты и равные стороны |
| AC-4 | `y1_none_and_pairs_are_three_values` |
| AC-5 | `writing_gives_the_source_bytes`, значения строк — `the_forms_of_other_lines_give_their_values` |
| AC-6 | `seed_takes_the_whole_u64` |
| AC-7 | Таблицы форм в разделе о трассе, проверка ссылок зелёная |

## Решения

Это решения агента там, где задача и документ молчат. Они записаны и в документе.

- Вторая строка `op` с той же X — повтор. X в `request` и `expect` обязана стоять в `op`, номер строки `request` — в пределах строк `request`.
- `delay`, `copy`, `event`, `record`, `for`, номер шага, `m` и `T` не меньше 1. У закрытого канала и потери кворума `to` больше `from`.
- `from`, `to` операции и `nocredit` — только A и B. `nocredit` пишут как `-`, `A`, `B` или `A,B`.
- В M1 вход отвергает ненулевые `fee` и `fee_base` в `op` и `request`: комиссии [в этом профиле нет](../../docs/d3/a10-ledger.md#numbers). Поэтому пример «комиссия выше лимита — верный вход» из задачи возможен только в M3. `fee_limit` в M1 не проверяют: это предел, а не комиссия.
- Имена в `reply=` и `code=` и ключи в `decision` и `point5` вход со списками и с операциями не сверяет: читает только форму.
- `Input::read` берёт только строки входа. Строки хода трассы вызывающий отделяет сам.

## Открытые пункты для следующих задач

- В таблице имён [трассы](../../docs/d4/a19-verification.md#trace) нет имени для отказа разрешения. `reply=` не может назвать этот ответ отдельно от `FORM`.
- Вход не ограничивает длину X сверх метки. Роль отправителя K (orvion-kls.17, отдельная ветка) не принимает X длиннее 25 знаков и ключ R длиннее 27.
- Опечатка в `code=`, `reply=` или ключе решения до сведения вердикта молча даёт обычную судьбу. Отвергать неизвестное имя и неиспользованное решение должна задача orvion-kls.24: в её требованиях этого ещё нет.
- При [сокращении трассы](../../docs/d4/a19-verification.md#shrink) снятый отказ может оставить решение без сообщения. Правило о неиспользованном решении должно это учесть.

## Не доказано

- `ci/vm.sh` на машине x86-64 не запускали: это проверка сведённой ветки.
- Исправления прочитал второй независимый агент: замечания закрыты, порчи первого чтения дают красный тест. Не закреплено тестом, что M1 принимает `fee_limit` больше нуля. Поиск по D15 не делали.
- Вход проверен на примерах тестов. Случайного перебора искажений не было.
