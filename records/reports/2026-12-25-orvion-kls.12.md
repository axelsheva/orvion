# orvion-kls.12: симулятор читает вход прогона и отвергает плохой

**Результат.** В commit `62e92f77e9de7c0d7efe746f84bb6609e623f695` пакет `simulator` читает все [поля входа](../../docs/d4/a19-verification.md#input) в форме трассы и записывает их обратно без разницы. Плохой вход он отвергает с причиной и номером строки. Формы всех строк записаны в [разделе о трассе](../../docs/d4/a19-verification.md#input-lines).

## Проверка

Требования: DEV-03. Проверка: T02, только чтение его входа. Прогон не исполняется.

| Что | Ответ |
|---|---|
| Среда | Машина разработки: macOS 27.3, `aarch64-apple-darwin`, `rustc` 1.100.1, `cargo` 1.100.1, `rustfmt` 1.11.0, `clippy` 0.1.100. Это не образ [СБ1](../../docs/d2/a18-development.md#toolchain) |
| Команды 4–6 [A18](../../docs/d2/a18-development.md#commands) | `cargo fmt --all -- --check`, `cargo build --workspace --locked`, `cargo clippy --workspace --all-targets --locked -- -D warnings`. Код 0 |
| Команда 9 | `cargo test --workspace --locked 2>&1 \| python3 ci/tests.py`. Пройдено 50, упало 0, пропущено 0, ошибок сверки 0. Из них в `simulator` 12: 11 тестов входа и прежний пустой |
| Ссылки | `python3 -B records/evidence/orvion-w59/check_links.py`: ошибок 0 |
| Намеренные ошибки | Три порчи, пойманы все: снят порядок строк, снят повтор ключа решения, принят ведущий ноль. Вывод не сохранён |

## Критерии приёмки

| AC | Свидетельство |
|---|---|
| AC-1 | `every_field_of_the_t02_example_is_read` сравнивает весь прочитанный пример T02 |
| AC-2 | `an_incomplete_input_is_refused_with_its_reason` (R-2), `a_repeat_is_refused` (R-7), `a_wrong_value_is_refused_by_its_field` и `another_spelling_of_the_input_is_refused` (R-8), `a_refusal_names_the_line` (R-10) |
| AC-3 | `an_input_without_optional_lines_is_accepted`. Там же верны комиссия выше лимита, T ниже высоты и равные стороны |
| AC-4 | `y1_none_and_pairs_are_three_values` |
| AC-5 | `writing_gives_the_source_bytes`, значения строк — `the_forms_of_other_lines_give_their_values` |
| AC-6 | `seed_takes_the_whole_u64` |
| AC-7 | Таблицы форм в разделе о трассе, проверка ссылок зелёная |

## Решения

Это решения агента там, где задача и документ молчат. Они записаны и в документе.

- Вторая строка `op` с той же X — повтор. X в `request` и `expect` обязана стоять в `op`, номер строки `request` — в пределах строк `request`.
- `delay`, `copy`, `event`, `record`, `for`, номер шага, `m` и `T` не меньше 1. У закрытого канала и потери кворума `to` больше `from`.
- `from`, `to` операции и `nocredit` — только A и B.
- Имена в `reply=` и `code=` со списками не сверяют: читают только форму метки. Списки принадлежат задачам событий и проверок.
- `Input::read` берёт только строки входа. Строки хода трассы вызывающий отделяет сам.

## Открытые пункты для следующих задач

- В таблице имён [трассы](../../docs/d4/a19-verification.md#trace) нет имени для отказа разрешения. `reply=` не может назвать этот ответ отдельно от `FORM`.
- Ключ запроса операции — буква R и имя X. У X из 32 знаков такой ключ длиннее [метки](../../docs/d2/records.md#profile). Вход такую X принимает.

## Не доказано

- `ci/vm.sh` на машине x86-64 не запускали: это проверка сведённой ветки.
- Другой агент этот код ещё не читал. Поиск по D15 не делали.
- Вход проверен на примерах тестов. Случайного перебора искажений не было.
