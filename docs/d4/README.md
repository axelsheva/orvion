# Orvion · D4. Проверка и эксплуатация

Ответственный за верификацию открывает этап D4 [дорожной карты](../d0/roadmap.md#L29-L45) для авторов P0 и ответственного за выпуск.

[Документы Orvion](../README.md) · [ТЗ v0.1](../../Orvion_SRS_RU_v0.1.md) · [План D0](../d0/plan.md) · [D1](../d1/README.md) · [D2](../d2/README.md) · [D3](../d3/README.md)

## Что готово

| Направление | Документ | Статус |
|---|---|---|
| A19. Стратегия проверок | [Правила A19.1 и A19.2](a19-verification.md) и [примеры](a19-verification-examples.md) | Проект. Ждёт проверки D5. A19.3 и A19.4 ещё не написаны |
| A20. Эксплуатация, управление и выпуск | — | Не начат |

## С чего начать

| Задача читателя | Откройте |
|---|---|
| Узнать, что доказывает проверка и чего не доказывает | [Уровни](a19-verification.md#levels) и [ложный успех](a19-verification.md#evidence-rule) |
| Узнать, что закрывает P0 | [Условия выхода](a19-verification.md#p0-exit) |
| Написать симулятор | [Вход](a19-verification.md#input), [часы](a19-verification.md#clock), [генератор](a19-verification.md#random), [шаг роли](a19-verification.md#roles), [отказы](a19-verification.md#faults) |
| Узнать, что проверять после события | [Десять проверок](a19-verification.md#after-event) и [запрещённые клетки](a19-verification.md#cells) |
| Принять ORV-01 | [T02](a19-verification.md#t02) |
| Принять ORV-02 | [1 000 seed](a19-verification.md#orv02) и [намеренные дефекты](a19-verification.md#mutants) |
| Повторить и сократить сбой | [Трасса](a19-verification.md#trace), [команды](a19-verification.md#commands), [сокращение](a19-verification.md#shrink) |
| Собрать первую версию | [Точные версии](../d2/a18-development.md#toolchain) и [ответы CI](../d2/a18-development.md#ci) |
| Подготовить замеры или отчёт PRIV | [Измерения P0](a19-verification.md#measure), [план ORV-06](a19-verification.md#priv) |
| Решить примеры без подсказки | [Входы](a19-verification-examples.md#inputs), затем [ответы](a19-verification-examples.md#answers) |
| Увидеть выбор автора и требования | [Выбор](a19-verification.md#choices), [соседи](a19-verification.md#next) |

## Границы

Все правила A19 — проект. Они дают ответы на [F06](../d1/gaps.md#f06), [F07](../d1/gaps.md#f07) и [F08](../d1/gaps.md#f08) и проверку для [F03](../d1/gaps.md#f03), но не закрывают их до [D5](../d0/roadmap.md#L58-L74).
Кода P0, прогонов и измерений нет. Этап D4 не разрешает начать код.
