# orvion-kls.14: генератор SplitMix64 и порядок розыгрышей

**Результат.** В commit `86aa866af307cb7efa30fb7ccf9b95d1ddcd7ce7` пакет `simulator` получил [генератор и очередь розыгрышей](../../docs/d4/a19-verification.md#random). Операции, остановки, потеря кворума и судьба сообщения строятся по правилам [набора ORV-02](../../docs/d4/a19-verification.md#orv02) и профиля [Y1](../../docs/d4/a19-verification.md#y1). Генератор написан в проекте, внешних пакетов нет.

## Проверка

Требования: DEV-03, DEV-08. Проверки: Z01, Z15.

| Что | Ответ |
|---|---|
| Среда | Машина разработки: macOS 27.3, `aarch64-apple-darwin`, `rustc` 1.100.1, `cargo` 1.100.1, `rustfmt` 1.11.0, `clippy` 0.1.100. Это не образ [СБ1](../../docs/d2/a18-development.md#toolchain) |
| Команды 4–6 [A18](../../docs/d2/a18-development.md#commands) | `cargo fmt --all -- --check`, `cargo build --workspace --locked`, `cargo clippy --workspace --all-targets --locked -- -D warnings`. Код 0 |
| Команда 9 | `cargo test --workspace --locked 2>&1 \| python3 ci/tests.py`. Пройдено 59, упало 0, пропущено 0, ошибок сверки 0. Из них в `simulator` 21, новых 9 |
| Намеренные ошибки | Три порчи, пойманы все: лишние остановки не разыграны, `replay_key` взят без проверки стороны, потеря есть и на такте 400. Вывод не сохранён |
| Прежние неудачи | Первый прогон команды 6 упал: `chunks_exact_to_as_chunks` в тесте. Исправлено до commit |

## Критерии приёмки

| AC | Свидетельство |
|---|---|
| AC-1 | `seed_one_gives_the_answers_of_the_document`: пять ответов из входа [Z01](../../docs/d4/a19-verification-examples.md#inputs) |
| AC-2 | `thirty_one_answers_go_before_the_first_send` |
| AC-3 | `unused_answers_are_still_taken` на seed от 1 до 100: остановок от 0 до 3, потеря кворума есть и нет. `every_send_takes_four_answers`: все четыре сочетания потери и копии |
| AC-4 | `the_first_operation_of_seed_one` (Z01 · а), `replay_key_follows_the_fifth_number` (Z15 · з и повторный ключ) |
| AC-5 | `fate_follows_the_y1_rules`: Z01 · в, г и д |
| AC-6 | `stops_and_quorum_of_seed_one` |

Крайние остатки таблиц проверяет `answers_become_values_at_the_borders_of_the_rules`.

## Не доказано

- Правила исполнения остановок здесь не применяются: из двух на одном событии действует первая, с такта 400 остановки нет. Это дело ведущего.
- Вход прогона ORV-02 из розыгрыша целиком не собирается, ожидаемые факты набора не ставятся.
- Одинаковый ответ на разных машинах не проверен: прогон был только на `aarch64`. `ci/vm.sh` на x86-64 не запускали.
- Ответы генератора сверены с документом только для seed 1.
- Другой агент этот код ещё не читал. Поиск по D15 не делали.
