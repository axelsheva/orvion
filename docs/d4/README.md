# Orvion · D4. Проверка и эксплуатация

Ответственный за верификацию открывает этап D4 [дорожной карты](../d0/roadmap.md#L29-L45) для авторов P0 и ответственного за выпуск.

[Документы Orvion](../README.md) · [ТЗ v0.1](../../Orvion_SRS_RU_v0.1.md) · [План D0](../d0/plan.md) · [D1](../d1/README.md) · [D2](../d2/README.md) · [D3](../d3/README.md)

## Что готово

| Направление | Документ | Статус |
|---|---|---|
| A19. Стратегия проверок | [Стратегия и симулятор, A19.1 и A19.2](a19-verification.md), [каталог приёмки, A19.3](a19-catalog.md), [178 записей](a19-records.md), [правила доказательств, A19.4](a19-evidence.md). Примеры: [P0](a19-verification-examples.md), [приёмка и отчёт](a19-acceptance-examples.md) | Проект. Прочитан на [D5](../d5/decision.md) |
| A20. Эксплуатация, управление и выпуск | [Правила A20.1–A20.5](a20-operations.md). [Примеры](a20-operations-examples.md). [Пакет для юриста и экспертов](expert-requests.md) | Проект. Прочитан на [D5](../d5/decision.md), кроме пакета: он написан позже |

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
| Принять сценарий T01–T16 | [Каталог](a19-catalog.md) |
| Найти, чем подтвердят требование | [178 записей](a19-records.md) |
| Спланировать нагрузку P1–P3 | [Матрица](a19-catalog.md#load) и [устойчивость](a19-catalog.md#stable) |
| Написать отчёт и поставить статус | [Пять статусов](a19-evidence.md#statuses) и [14 граф](a19-evidence.md#report) |
| Узнать, закрыт ли этап | [Готовность P0–P4](a19-evidence.md#stages) |
| Узнать, как сеть меняет правила | [Три группы](a20-operations.md#groups), [этапы](a20-operations.md#stages-time), [таблица состояний](a20-operations.md#proposal-table) |
| Действовать при сбое | [Сигналы](a20-operations.md#signals), [сценарии](a20-operations.md#scenarios), [потеря кворума](a20-operations.md#quorum-lost) |
| Пройти T13 | [12 шагов, три прогона и контрольный](a20-operations.md#t13-steps) |
| Открыть репозиторий | [Порядок](a20-operations.md#before-open) |
| Разрешить или запретить этап | [Решение по этапу](a20-operations.md#stage-refusal), [разрешение на реальные средства](a20-operations.md#permission) |
| Обратиться к юристу или эксперту | [Восемь заданий](expert-requests.md#tasks), [вопросы П1–П12](expert-requests.md#legal), [форма фактов](expert-requests.md#facts), [письмо](expert-requests.md#letter) |
| Решить примеры без подсказки | P0: [входы](a19-verification-examples.md#inputs), затем [ответы](a19-verification-examples.md#answers). Приёмка: [входы](a19-acceptance-examples.md#inputs), затем [ответы](a19-acceptance-examples.md#answers). Эксплуатация: [входы](a20-operations-examples.md#inputs), затем [ответы](a20-operations-examples.md#answers) |
| Увидеть выбор автора и требования | A19: [выбор](a19-verification.md#choices), [соседи](a19-verification.md#next). A20: [выбор](a20-operations.md#choices), [соседи и открытые вопросы](a20-operations.md#next) |

## Границы

Все правила A19 — проект. Они дают ответы на [F06](../d1/gaps.md#f06), [F07](../d1/gaps.md#f07), [F08](../d1/gaps.md#f08), [F09](../d1/gaps.md#f09) и [F41](../d1/gaps.md#f41), проверку для [F03](../d1/gaps.md#f03) и [F27](../d1/gaps.md#f27) и связь каждой записи с проверкой для [F42](../d1/gaps.md#f42), их прочитали на [D5](../d5/decision.md). Закроют их только проверки этапов.
Правила A20 — тоже проект. Они отвечают на [F37](../d1/gaps.md#f37), [F38](../d1/gaps.md#f38), [F39](../d1/gaps.md#f39) и [F44](../d1/gaps.md#f44). Кворумы, имя, тикер, порядок публичного старта и правовые выводы остаются открытыми.
Модель P0 есть в коде, на ней идут все случаи [T02](a19-verification.md#t02). Измерений нет, выход P0 не принят. Этап D4 не разрешает начать код.
