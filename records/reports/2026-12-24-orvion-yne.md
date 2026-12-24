# orvion-yne: задачи разработки P0–P4 заведены до первого коммита кода

**Результат.** В трекере есть все задачи разработки Orvion от P0 до P4: 280 задач агента в пяти эпиках и 27 задач владельца вне эпиков. Кода нет, правил этот отчёт не меняет.

Просьба владельца, 24 декабря 2026 года: «Я хочу чтобы ты перед разработкой завел все задачи по разработке».

## Среда и команды

| Поле | Значение |
|---|---|
| Документы | Редакция `abe6239` |
| Проверка связей | `bd dep cycles`, `bd ready`, сверка плана с выгрузкой трекера |
| Ожидали | Циклов 0, у эпиков нет связей `blocks`, у каждого условия есть задача или итог |
| Получили | Циклов 0, связей на эпиках 0, пустых строк 0 из 386 условий и 178 записей |
| Поиск перед отправкой | `records/evidence/orvion-w59/search.py range`, итог записан в задаче |

## Как устроен план

- Порядок задают связи `blocks` только между задачами. Заблокированный эпик скрыл бы свои ранние работы.
- Первая задача кода — пустой workspace на настоящей машине x86-64. За ней идёт независимое чтение, остальной код ждёт обеих.
- Каждый этап кончается сводкой. P1–P3 начинают после разрешения, P4 разрешает только владелец двумя записями.
- Задачи владельца появляются тогда, когда их ответ нужен. Сразу видны три.
- P1–P4 описаны менее подробно. Каждую задачу ещё раз читает критик, когда её берут в работу.
- P5 в план не входит: дорожная карта не ставит для него задач ORV.

## Критерии приёмки

| AC | Свидетельство |
|---|---|
| AC-1 | [Работы ORV по этапам](#работы-orv-по-этапам) и [стыки](#работы-на-стыке-этапов) |
| AC-2 | [Условия этапов](#условия-этапов) и [записи A19](#записи-a19), пустых строк 0 |
| AC-3 | Циклов 0. Готовы работы из [списка](#готовы-сразу-после-создания): без задач владельца это три ADR, первая часть отчёта PRIV и правка документов. Пустой workspace ждёт машину x86-64 |
| AC-4 | Сводки: orvion-kls.48, orvion-x09.76, orvion-6yc.45, orvion-70l.92 и orvion-8e4.15. Разрешения: orvion-x09.21, orvion-6yc.7, orvion-3jz, orvion-bjq и orvion-0qx |
| AC-5 | Два критика дали 26 замечаний в первом круге и 14 во втором, у каждого есть ответ в комментариях задачи. Строки «Требования» и «Проверки» есть у всех 280 задач агента |
| AC-6 | Поиск и чтение новых строк перед отправкой, итог записан в задаче |

## Не проверено

- Критики прочитали полностью задачи P0 и владельца. Из P1–P4 прочитана часть, остальное прочитает критик при начале каждой задачи.
- Номера требований и проверок назначил агент, критик сверил все 280 строк с реестром и исправил 36. Документы A13, A16 и A17 он при этом не открывал.
- Правки второго круга третий раз не читали: их проверил только скрипт сверки.
- Сроки и бюджет план не оценивает.

## Работы ORV по этапам

| Работа | P0 | P1 | P2 | P3 | P4 |
|---|---|---|---|---|---|
| ORV-01 | orvion-kls.1, orvion-kls.2, orvion-kls.3, orvion-kls.4, orvion-kls.5, orvion-kls.6, orvion-kls.7, orvion-kls.8, orvion-kls.9, orvion-kls.10, orvion-kls.11, orvion-kls.12, orvion-kls.13, orvion-kls.14, orvion-kls.15, orvion-kls.16, orvion-kls.17, orvion-kls.18, orvion-kls.19, orvion-kls.20, orvion-kls.21, orvion-kls.22, orvion-kls.23, orvion-kls.24, orvion-kls.25, orvion-kls.27, orvion-kls.28, orvion-kls.29, orvion-kls.30, orvion-kls.31, orvion-kls.32, orvion-kls.33, orvion-kls.34, orvion-kls.37, orvion-kls.39, orvion-kls.40, orvion-kls.41, orvion-kls.48 | — | — | — | — |
| ORV-02 | orvion-kls.14, orvion-kls.25, orvion-kls.26, orvion-kls.35, orvion-kls.36, orvion-kls.38, orvion-kls.39, orvion-kls.41, orvion-kls.42, orvion-kls.48 | orvion-x09.71 | — | — | — |
| ORV-03 | — | orvion-x09.1, orvion-x09.2, orvion-x09.3, orvion-x09.4, orvion-x09.5, orvion-x09.6, orvion-x09.7, orvion-x09.8, orvion-x09.9, orvion-x09.10, orvion-x09.11, orvion-x09.12, orvion-x09.13, orvion-x09.14, orvion-x09.18, orvion-x09.19, orvion-x09.20, orvion-x09.21, orvion-x09.22, orvion-x09.23, orvion-x09.24, orvion-x09.25, orvion-x09.27, orvion-x09.26, orvion-x09.29, orvion-x09.33, orvion-x09.35, orvion-x09.36, orvion-x09.55, orvion-x09.56, orvion-x09.57, orvion-x09.59, orvion-x09.75 | orvion-6yc.23 | orvion-70l.1 | — |
| ORV-04 | — | orvion-x09.28, orvion-x09.31, orvion-x09.32, orvion-x09.34, orvion-x09.42, orvion-x09.50, orvion-x09.60, orvion-x09.64, orvion-x09.69, orvion-x09.72 | — | — | — |
| ORV-05 | — | orvion-x09.15, orvion-x09.16, orvion-x09.17, orvion-x09.30, orvion-x09.37, orvion-x09.38, orvion-x09.39, orvion-x09.40, orvion-x09.41, orvion-x09.43, orvion-x09.44, orvion-x09.45, orvion-x09.46, orvion-x09.47, orvion-x09.48, orvion-x09.49, orvion-x09.51, orvion-x09.52, orvion-x09.53, orvion-x09.54, orvion-x09.58, orvion-x09.61, orvion-x09.62, orvion-x09.63, orvion-x09.65, orvion-x09.66, orvion-x09.68, orvion-x09.70, orvion-x09.73, orvion-x09.74, orvion-x09.76 | — | orvion-70l.2, orvion-70l.81, orvion-70l.82 | — |
| ORV-06 | orvion-kls.43, orvion-kls.44, orvion-kls.45, orvion-kls.48 | — | orvion-6yc.1, orvion-6yc.2, orvion-6yc.4, orvion-6yc.3, orvion-6yc.5, orvion-6yc.6 | — | — |
| ORV-07 | — | — | orvion-6yc.12, orvion-6yc.13, orvion-6yc.14, orvion-6yc.15, orvion-6yc.16, orvion-6yc.17, orvion-6yc.18, orvion-6yc.19, orvion-6yc.20, orvion-6yc.21, orvion-6yc.22 | — | — |
| ORV-08 | — | — | orvion-6yc.8, orvion-6yc.9, orvion-6yc.10, orvion-6yc.11, orvion-6yc.46 | — | — |
| ORV-09 | — | — | orvion-6yc.23, orvion-6yc.24, orvion-6yc.25, orvion-6yc.26, orvion-6yc.27, orvion-6yc.28, orvion-6yc.29, orvion-6yc.30, orvion-6yc.31, orvion-6yc.32, orvion-6yc.33, orvion-6yc.34, orvion-6yc.38, orvion-6yc.39 | orvion-70l.12 | — |
| ORV-10 | — | orvion-x09.67 | orvion-6yc.35, orvion-6yc.36, orvion-6yc.37, orvion-6yc.40 | orvion-70l.7, orvion-70l.11, orvion-70l.12, orvion-70l.14, orvion-70l.5, orvion-70l.8, orvion-70l.9, orvion-70l.10, orvion-70l.13, orvion-70l.6, orvion-70l.25, orvion-70l.36, orvion-70l.37, orvion-70l.41, orvion-70l.26 | — |
| ORV-11 | — | — | — | orvion-70l.5, orvion-70l.28, orvion-70l.29, orvion-70l.30, orvion-70l.31, orvion-70l.33, orvion-70l.38, orvion-70l.39, orvion-70l.40, orvion-70l.41, orvion-70l.42, orvion-70l.43, orvion-70l.44, orvion-70l.45, orvion-70l.46, orvion-70l.60, orvion-70l.61, orvion-70l.62, orvion-70l.63, orvion-70l.64, orvion-70l.65 | — |
| ORV-12 | — | — | orvion-6yc.41, orvion-6yc.42 | orvion-70l.36, orvion-70l.32, orvion-70l.33, orvion-70l.27, orvion-70l.34, orvion-70l.47, orvion-70l.26, orvion-70l.35, orvion-70l.54, orvion-70l.55, orvion-70l.56, orvion-70l.57, orvion-70l.58, orvion-70l.59, orvion-70l.60, orvion-70l.66, orvion-70l.67, orvion-70l.68, orvion-70l.69 | — |
| ORV-13 | — | — | — | orvion-70l.15, orvion-70l.16, orvion-70l.17, orvion-70l.18, orvion-70l.19, orvion-70l.20, orvion-70l.21, orvion-70l.22, orvion-70l.23, orvion-70l.24, orvion-70l.48, orvion-70l.49, orvion-70l.51, orvion-70l.70, orvion-70l.50, orvion-70l.71, orvion-70l.72, orvion-70l.52, orvion-70l.53, orvion-70l.73, orvion-70l.74, orvion-70l.75, orvion-70l.76, orvion-70l.77, orvion-70l.78, orvion-70l.79, orvion-70l.80, orvion-70l.81 | — |
| ORV-14 | — | — | — | orvion-70l.1, orvion-70l.3, orvion-70l.2, orvion-70l.4, orvion-70l.83, orvion-70l.84, orvion-70l.85, orvion-70l.86, orvion-70l.87, orvion-70l.88, orvion-70l.89, orvion-70l.90, orvion-70l.91, orvion-70l.92 | — |
| ORV-15 | — | — | — | — | orvion-8e4.1, orvion-8e4.2, orvion-8e4.3, orvion-8e4.4, orvion-8e4.5, orvion-8e4.6, orvion-8e4.7, orvion-8e4.8, orvion-8e4.9, orvion-8e4.10, orvion-8e4.11, orvion-8e4.12, orvion-8e4.13, orvion-8e4.14, orvion-8e4.15 |

## Работы на стыке этапов

Каждая задача ждёт предыдущую в своей строке. Скрипт проверил это по связям в выгрузке.

| Стык | Порядок задач |
|---|---|
| ORV-03: ADR, журнал голосов и образцы — до P1, T01 — в P1 | orvion-x09.1 → orvion-x09.9 → orvion-x09.10 → orvion-x09.21 → orvion-x09.35 |
| ORV-06: отчёт — в P0, прототип — до P2 | orvion-kls.45 → orvion-6yc.2 → orvion-6yc.6 → orvion-6yc.7 → orvion-6yc.18 |
| ORV-07: минимальный кошелёк с восстановлением — в P2 до T05, полный — в P3 | orvion-6yc.19 → orvion-6yc.20 → orvion-70l.47 |
| ORV-10: пределы изоляции — до T08 | orvion-6yc.36 → orvion-6yc.37 → orvion-6yc.38 |
| ORV-10: полный T09 — до P3 | orvion-6yc.37 → orvion-70l.7 → orvion-70l.14 → orvion-3jz → orvion-70l.37 |
| ORV-10: полный T15 — до P3 | orvion-70l.11 → orvion-70l.14 → orvion-3jz |

## Готовы сразу после создания

- orvion-pud — Разрешить машину x86-64 для первой сборки, CI и замеров P0
- orvion-qq2 — Найти человека, который повторит сборку P0 без помощи команды
- orvion-5zi — Решить, где будут жить следующие части кода Orvion
- orvion-kls.43 — docs(priv): кандидаты схемы и их совместимость
- orvion-x09.1 — docs(adr): протокол BFT, ключ голоса и журнал голосов
- orvion-x09.2 — docs(adr): библиотеки криптографии, сеанс узлов и транспорт
- orvion-x09.3 — docs(adr): устойчивый журнал узла, хеш и корень состояния
- orvion-kls.49 — docs(orvion): исправить неточности, найденные при планировании разработки

## Задачи владельца

- orvion-pud — Разрешить машину x86-64 для первой сборки, CI и замеров P0
- orvion-qq2 — Найти человека, который повторит сборку P0 без помощи команды
- orvion-5zi — Решить, где будут жить следующие части кода Orvion
- orvion-oqt — Дать не меньше четырёх машин для опыта P1
- orvion-7nh — Назвать участников закрытой сети и людей для проверки понятности
- orvion-5zn — Дать устройства для замеров прототипа приватности
- orvion-xbd — Дать стенд P2: машины для долгих прогонов и инференса, список систем
- orvion-dbn — Решить, можно ли показывать всем сумму и получателя оплаты за заказ
- orvion-cmn — Утвердить бюджет двух внешних экспертиз: криптограф и команда по консенсусу
- orvion-3jz — Разрешить начать этап P3, публичный тестнет
- orvion-mj8 — Опубликовать выпуск публичного тестнета
- orvion-rdb — Решить, что делать с неполным тестнетом
- orvion-e1b — Опубликовать сборку открытой репетиции и позвать участников
- orvion-bjq — Разрешить публичный старт основной сети
- orvion-0qx — Разрешить высоту 1 основной сети с названным genesis ID
- orvion-l41 — Выделить стенд и деньги на нагрузочные прогоны P3
- orvion-fcf — Выделить бюджет на юриста до P3 и на внешние экспертизы до P4
- orvion-aou — Получить ответы юриста до первого публичного выпуска
- orvion-26d — Назвать держателей ключа, дежурных и независимых операторов до P3
- orvion-l7a — Найти чужих участников публичного тестнета и испытаний
- orvion-z9b — Выбрать числа голосования для основной сети
- orvion-77c — Выбрать хранителей и числа экономики для основной сети
- orvion-05j — Решить, что будет после года 20 и с изъятым залогом
- orvion-b0m — Утвердить имя, тикер и страны по заключению юриста
- orvion-jb9 — Решить, какие услуги P5 делать и с каким бюджетом
- orvion-g89 — Дать три одинаковые видеокарты для класса Blender
- orvion-9f6 — Выбрать и оплатить внешних экспертов для основной сети

## Условия этапов

| Условие | Срок | Источник | Задача или итог |
|---|---|---|---|
| T01+вес | P1 | `docs/d4/a19-catalog.md:85` | orvion-x09.36 |
| T01+журнал | P1 | `docs/d4/a19-catalog.md:86` | orvion-x09.36 |
| T01+клон | P1 | `docs/d4/a19-catalog.md:87` | orvion-x09.36 |
| T01+передача | P1 | `docs/d4/a19-catalog.md:88` | orvion-x09.40 |
| T02+маршрут | P1 | `docs/d4/a19-catalog.md:124` | orvion-x09.46 |
| T02+плата | Платный опыт, не позже проверки P3 | `docs/d4/a19-catalog.md:125` | orvion-70l.76, orvion-6yc.46 |
| T03+отказ | P1 | `docs/d4/a19-catalog.md:157` | orvion-x09.52 |
| T03+копия | P1 | `docs/d4/a19-catalog.md:158` | orvion-x09.52 |
| T03+порог | P1 | `docs/d4/a19-catalog.md:159` | orvion-x09.53 |
| T04+соседи | P1 | `docs/d4/a19-catalog.md:188` | orvion-x09.54 |
| T04+wasm | P2 | `docs/d4/a19-catalog.md:189` | orvion-6yc.16 |
| T05+виды | P2 | `docs/d4/a19-catalog.md:223` | orvion-6yc.21 |
| T05+отказ | P2 | `docs/d4/a19-catalog.md:224` | orvion-6yc.20 |
| T05+поиск | P2 | `docs/d4/a19-catalog.md:225` | orvion-6yc.20 |
| T05+плата | P2 | `docs/d4/a19-catalog.md:226` | orvion-6yc.21 |
| T06+пределы | P2 | `docs/d4/a19-catalog.md:257` | orvion-6yc.17 |
| T06+отзыв | P3 | `docs/d4/a19-catalog.md:258` | orvion-70l.73 |
| T07+отказ | P3 | `docs/d4/a19-catalog.md:295` | orvion-70l.78 |
| T07+старт | P3 | `docs/d4/a19-catalog.md:296` | orvion-70l.78 |
| T07+открыто | P4 | `docs/d4/a19-catalog.md:297` | orvion-8e4.11 |
| T08+вдвоём | P2 | `docs/d4/a19-catalog.md:352` | orvion-6yc.38 |
| T08+неверно | P2 | `docs/d4/a19-catalog.md:353` | orvion-6yc.38 |
| T08+плата | P2 | `docs/d4/a19-catalog.md:354` | orvion-6yc.38 |
| T08+закрытие | P2 | `docs/d4/a19-catalog.md:355` | orvion-6yc.38 |
| T09+роли | P1 со своей нагрузкой, P3 полностью | `docs/d4/a19-catalog.md:385` | orvion-x09.67, orvion-70l.7, orvion-70l.37 |
| T09+GPU | P3 | `docs/d4/a19-catalog.md:386` | orvion-70l.7, orvion-70l.37 |
| T09+лимит | P2 | `docs/d4/a19-catalog.md:387` | orvion-6yc.37 |
| T10+хранилища | P3 | `docs/d4/a19-catalog.md:434` | orvion-70l.61 |
| T10+площадка | P3 | `docs/d4/a19-catalog.md:435` | orvion-70l.61 |
| T10+нехватка | P3 | `docs/d4/a19-catalog.md:436` | orvion-70l.61 |
| T10+снимок | P3 | `docs/d4/a19-catalog.md:437` | orvion-70l.61 |
| T11+класс | P3 | `docs/d4/a19-catalog.md:472` | orvion-70l.52 |
| T11+состав | P3 | `docs/d4/a19-catalog.md:473` | orvion-70l.52 |
| T11+правила | P3 и P4 | `docs/d4/a19-catalog.md:474` | orvion-70l.79, orvion-8e4.11 |
| T12+стоп | P3 | `docs/d4/a19-catalog.md:504` | orvion-70l.69 |
| T12+расписание | P3 | `docs/d4/a19-catalog.md:505` | orvion-70l.69 |
| T12+простой | P3 | `docs/d4/a19-catalog.md:506` | orvion-70l.69 |
| T12+рост | P3 | `docs/d4/a19-catalog.md:507` | orvion-70l.69 |
| T12+кошелёк | P2 | `docs/d4/a19-catalog.md:508` | orvion-6yc.41, orvion-70l.69 |
| T14+ожидание | P2 в модели, P3 в сети | `docs/d4/a19-catalog.md:577` | orvion-6yc.10, orvion-70l.76 |
| T14+единицы | P3 | `docs/d4/a19-catalog.md:578` | orvion-70l.76 |
| T14+вызовы | P3 | `docs/d4/a19-catalog.md:579` | orvion-70l.76 |
| T14+приватность | P3 | `docs/d4/a19-catalog.md:580` | orvion-70l.76 |
| T15+серия | До начала P3 | `docs/d4/a19-catalog.md:608` | orvion-70l.11 |
| T15+часть | До начала P3 | `docs/d4/a19-catalog.md:609` | orvion-70l.11 |
| T16+граница | P3 | `docs/d4/a19-catalog.md:641` | orvion-70l.62 |
| T16+имя | P3 | `docs/d4/a19-catalog.md:642` | orvion-70l.62 |
| T16+слот | P3 | `docs/d4/a19-catalog.md:643` | orvion-70l.62 |
| ДП-01 | P1 · N1 остаётся гипотезой | `docs/d4/a19-catalog.md:658` | orvion-x09.55 |
| ДП-02 | Проверка этапа · функция таблицы выключена | `docs/d4/a19-catalog.md:659` | orvion-x09.56, orvion-x09.57, orvion-x09.58, orvion-x09.70, orvion-6yc.29, orvion-6yc.43, orvion-70l.60, orvion-70l.70, orvion-70l.50, orvion-70l.86 |
| ДП-03 | P1 · внешних узлов нет | `docs/d4/a19-catalog.md:660` | orvion-x09.59 |
| ДП-04 | P1 · вывод о независимых шардах не делают | `docs/d4/a19-catalog.md:661` | orvion-x09.60 |
| ДП-05 | P1, концентрация — P3 · состав назначает файл опыта | `docs/d4/a19-catalog.md:662` | orvion-x09.62, orvion-70l.77 |
| ДП-06 | До P3, источник для рынка — до P2 · внешних заказов нет, P3 не начинают | `docs/d4/a19-catalog.md:663` | orvion-6yc.23, orvion-70l.1, orvion-70l.3 |
| ДП-07 | P0 для строк K1, K3, K4 и K5, дальше перед каждой новой · запись не принимают | `docs/d4/a19-catalog.md:664` | orvion-kls.7, orvion-x09.7, orvion-x09.14, orvion-x09.17, orvion-6yc.13, orvion-6yc.25, orvion-70l.33, orvion-70l.38 |
| ДП-08 | P1, Wasm — P2 · параллельного исполнения нет | `docs/d4/a19-catalog.md:665` | orvion-x09.63, orvion-6yc.16 |
| ДП-09 | P1 · названный кандидат не принят | `docs/d4/a19-catalog.md:666` | orvion-x09.64 |
| ДП-38 | P1 · автоматической карты нет | `docs/d4/a19-catalog.md:667` | orvion-x09.65 |
| ДП-41 | P1, публично — P3 · долгий перерыв лечат новой установкой | `docs/d4/a19-catalog.md:668` | orvion-x09.66, orvion-70l.84 |
| ДП-10 | По строкам A12 · роль только в опыте | `docs/d4/a19-catalog.md:674` | orvion-6yc.20, orvion-70l.37, orvion-70l.63, orvion-70l.66 |
| ДП-11 | До P2 · P2 не начинают | `docs/d4/a19-catalog.md:675` | orvion-6yc.4, orvion-6yc.5 |
| ДП-12 | До P2 на прототипе, повтор в P2 · связь названа «различимой», анонимность не обещают | `docs/d4/a19-catalog.md:676` | orvion-6yc.3, orvion-6yc.21 |
| ДП-13 | P2 · закрытых ставок нет | `docs/d4/a19-catalog.md:677` | orvion-6yc.22 |
| ДП-14 | P2 · новая `meter_v`, контракты закрыты | `docs/d4/a19-catalog.md:678` | orvion-6yc.17 |
| ДП-15 | P3 · набор контрактов закрыт | `docs/d4/a19-catalog.md:679` | orvion-70l.77 |
| ДП-25 | P2 · внешних заказов нет | `docs/d4/a19-catalog.md:680` | orvion-6yc.40 |
| ДП-16 | P2 в модели, в сети — до платного опыта, не позже P3 · платных операций нет | `docs/d4/a19-catalog.md:686` | orvion-6yc.10, orvion-70l.76, orvion-6yc.46 |
| ДП-17 | P3, веса, точность и скидка — до P4 · обещаний дохода нет, клиент скидку не обещает | `docs/d4/a19-catalog.md:687` | orvion-70l.77, orvion-8e4.2, orvion-8e4.12 |
| ДП-18 | P3 · публичный запуск запрещён | `docs/d4/a19-catalog.md:688` | orvion-70l.78 |
| ДП-19 | P2 · победителя называет файл опыта | `docs/d4/a19-catalog.md:689` | orvion-6yc.28 |
| ДП-20 | P2 · открытых заказов нет | `docs/d4/a19-catalog.md:690` | orvion-6yc.31 |
| ДП-21 | До T08 · класс закрыт | `docs/d4/a19-catalog.md:691` | orvion-6yc.33, orvion-70l.12 |
| ДП-22 | P2, сговор — до начала P3 · проверяющих называет файл опыта | `docs/d4/a19-catalog.md:692` | orvion-6yc.32, orvion-70l.12 |
| ДП-23 | P2 · больше решающих, больше хранителей | `docs/d4/a19-catalog.md:693` | orvion-6yc.32, orvion-70l.12 |
| ДП-24 | P2 · внутреннюю работу не оплачивают | `docs/d4/a19-catalog.md:694` | orvion-6yc.39 |
| ДП-26 | P3 · класс закрыт | `docs/d4/a19-catalog.md:695` | orvion-70l.36 |
| ДП-42 | P2 · апелляций нет, клиент говорит об этом до заказа | `docs/d4/a19-catalog.md:696` | orvion-6yc.30 |
| ДП-43 | До начала P3 · хранения для чужих нет | `docs/d4/a19-catalog.md:697` | orvion-70l.13 |
| ДП-39 | P0 · CSV остаётся примером | `docs/d4/a19-catalog.md:698` | orvion-kls.37 |
| ДП-27 | P3 · деплоя нет | `docs/d4/a19-catalog.md:704` | orvion-70l.63 |
| ДП-28 | P3 · обновления вручную | `docs/d4/a19-catalog.md:705` | orvion-70l.63 |
| ДП-29 | P3 · запрет строки A16 | `docs/d4/a19-catalog.md:706` | orvion-70l.64 |
| ДП-30 | P3 · томов нет | `docs/d4/a19-catalog.md:707` | orvion-70l.65 |
| ДП-31 | P3 · панель только на своём компьютере | `docs/d4/a19-catalog.md:708` | orvion-70l.67 |
| ДП-32 | Первый клиент · подписки и смены узла нет | `docs/d4/a19-catalog.md:709` | orvion-70l.66 |
| ДП-33 | Метод — первый клиент, команда — P3 · команда «не поддерживается» | `docs/d4/a19-catalog.md:710` | orvion-70l.66 |
| ДП-34 | Две первых — P2, трафик — P3 · запрет строки A17 | `docs/d4/a19-catalog.md:711` | orvion-6yc.31, orvion-6yc.41, orvion-70l.36 |
| ДП-35 | P2 и P3 · понятность не заявляют | `docs/d4/a19-catalog.md:717` | orvion-6yc.42, orvion-70l.89 |
| ДП-36 | P3 репетиция, P4 правила · запуска нет | `docs/d4/a19-catalog.md:718` | orvion-70l.79, orvion-8e4.11 |
| ДП-37 | P3 · публичный запуск запрещён | `docs/d4/a19-catalog.md:719` | orvion-70l.80, orvion-8e4.4 |
| ДП-40 | P3, набор до старта — P4 · компонент назван закрытым | `docs/d4/a19-catalog.md:720` | orvion-70l.87, orvion-8e4.10 |
| ДП-44 | До P4 · публичный запуск запрещён | `docs/d4/a19-catalog.md:721` | orvion-8e4.1, orvion-8e4.12 |
| Нагрузка P1 | 4 шарда, публичный: четыре доли, горячий ключ, миграция, задержки. Всего 7 / 175 ч 35 мин | `docs/d4/a19-catalog.md:761` | orvion-x09.72, orvion-x09.73 |
| Нагрузка P2 | Те же 7 и горячий контракт, в каждом режиме. Всего 16 / 401 ч 20 мин | `docs/d4/a19-catalog.md:762` | orvion-6yc.44 |
| Нагрузка P3 | Все 30 / 752 ч 30 мин | `docs/d4/a19-catalog.md:763` | orvion-70l.90 |
| T01 |  | `docs/d4/a19-catalog.md` | orvion-x09.35 |
| T02 |  | `docs/d4/a19-catalog.md` | orvion-kls.30, orvion-kls.31, orvion-x09.42 |
| T03 |  | `docs/d4/a19-catalog.md` | orvion-x09.51 |
| T04 |  | `docs/d4/a19-catalog.md` | orvion-x09.54 |
| T05 |  | `docs/d4/a19-catalog.md` | orvion-6yc.20 |
| T06 |  | `docs/d4/a19-catalog.md` | orvion-6yc.17 |
| T07 |  | `docs/d4/a19-catalog.md` | orvion-6yc.9, orvion-70l.78, orvion-70l.86 |
| T08 |  | `docs/d4/a19-catalog.md` | orvion-6yc.38 |
| T09 |  | `docs/d4/a19-catalog.md` | orvion-70l.7, orvion-70l.37 |
| T10 |  | `docs/d4/a19-catalog.md` | orvion-70l.61 |
| T11 |  | `docs/d4/a19-catalog.md` | orvion-70l.53, orvion-70l.79, orvion-70l.86 |
| T12 |  | `docs/d4/a19-catalog.md` | orvion-70l.69 |
| T13 |  | `docs/d4/a19-catalog.md` | orvion-70l.88, orvion-8e4.11 |
| T14 |  | `docs/d4/a19-catalog.md` | orvion-6yc.10, orvion-70l.76, orvion-70l.86 |
| T15 |  | `docs/d4/a19-catalog.md` | orvion-70l.11 |
| T16 |  | `docs/d4/a19-catalog.md` | orvion-70l.62 |
| F09 | Выход P0, затем каждый этап | `docs/d5/decision.md:73` | orvion-kls.42, orvion-x09.72, orvion-x09.73, orvion-6yc.44, orvion-70l.90 |
| F10 | Отчёт — выход P0, прототип и оценка — до P2 | `docs/d5/decision.md:74` | orvion-kls.45, orvion-6yc.2, orvion-6yc.4 |
| F11 | До P1 | `docs/d5/decision.md:75` | orvion-x09.1, orvion-x09.21, orvion-x09.36 |
| F12 | До P3 | `docs/d5/decision.md:76` | orvion-70l.1, orvion-70l.3, orvion-70l.4 |
| F13 | До первого подключения P1 | `docs/d5/decision.md:77` | orvion-x09.25, orvion-x09.59, orvion-x09.66 |
| F14 | До проверки P1 | `docs/d5/decision.md:78` | orvion-x09.48, orvion-x09.53, orvion-x09.54, orvion-x09.65, orvion-x09.73 |
| F15 | До проверки P1 | `docs/d5/decision.md:79` | orvion-x09.44, orvion-x09.45, orvion-x09.51, orvion-x09.52, orvion-x09.54 |
| F16 | До проверки P1 | `docs/d5/decision.md:80` | orvion-x09.38, orvion-x09.39, orvion-x09.40 |
| F17 | Строки P0 — выход P0, остальные — до P1 | `docs/d5/decision.md:81` | orvion-kls.7, orvion-x09.7, orvion-x09.14, orvion-x09.17, orvion-x09.21 |
| F18 | До P2 | `docs/d5/decision.md:82` | orvion-6yc.3, orvion-6yc.21 |
| F19 | До первого запуска Wasm | `docs/d5/decision.md:83` | orvion-6yc.12, orvion-6yc.14, orvion-6yc.17 |
| F20 | До проверки P2 | `docs/d5/decision.md:84` | orvion-6yc.15, orvion-6yc.22 |
| F21 | До репетиции P3 | `docs/d5/decision.md:85` | orvion-70l.71, orvion-70l.72, orvion-70l.78 |
| F22 | До T07, параметры — до P4 | `docs/d5/decision.md:86` | orvion-6yc.8, orvion-6yc.9, orvion-70l.70, orvion-70l.78, orvion-8e4.2 |
| F23 | До платного перевода | `docs/d5/decision.md:87` | orvion-6yc.10, orvion-70l.51, orvion-70l.76 |
| F24 | До бюджета рынка P2 | `docs/d5/decision.md:88` | orvion-6yc.11 |
| F25 | До назначения P2 | `docs/d5/decision.md:89` | orvion-6yc.27, orvion-6yc.28 |
| F26 | До T08 | `docs/d5/decision.md:90` | orvion-6yc.29, orvion-6yc.38 |
| F27 | До T08 | `docs/d5/decision.md:91` | orvion-6yc.38 |
| F28 | До первого чужого задания, полное испытание — до P3 | `docs/d5/decision.md:92` | orvion-6yc.35, orvion-6yc.36, orvion-6yc.37, orvion-70l.7 |
| F29 | Кадр — до P2, остальные — до P3 | `docs/d5/decision.md:93` | orvion-6yc.33, orvion-70l.11, orvion-70l.8, orvion-70l.9, orvion-70l.10 |
| F30 | До первого размещения | `docs/d5/decision.md:94` | orvion-70l.62 |
| F31 | До P3 | `docs/d5/decision.md:95` | orvion-70l.61 |
| F32 | До P3 | `docs/d5/decision.md:96` | orvion-70l.61 |
| F33 | До P3 | `docs/d5/decision.md:97` | orvion-70l.62 |
| F34 | До P3 | `docs/d5/decision.md:98` | orvion-70l.69 |
| F35 | До T05 в P2 | `docs/d5/decision.md:99` | orvion-6yc.19, orvion-6yc.20 |
| F36 | До первого клиента | `docs/d5/decision.md:100` | orvion-70l.66 |
| F37 | P3 — временные, до P4 — окончательные | `docs/d5/decision.md:101` | orvion-70l.15, orvion-70l.79, orvion-8e4.11, orvion-z9b |
| F38 | Первый коммит кода, первый выпуск, P4 | `docs/d5/decision.md:102` | orvion-70l.21, orvion-70l.22, orvion-8e4.8, orvion-aou, orvion-b0m |
| F39 | T13 в P3 | `docs/d5/decision.md:103` | orvion-70l.88 |
| F40 | Испытания с людьми, P2 и P3 | `docs/d5/decision.md:104` | orvion-6yc.42, orvion-70l.89 |
| F41 | Каждый этап | `docs/d5/decision.md:105` | orvion-kls.48, orvion-x09.76, orvion-6yc.45, orvion-70l.24, orvion-70l.92, orvion-8e4.15 |
| F42 | Каждая смена требования | `docs/d5/decision.md:106` | orvion-70l.91 |
| F43 | До планирования P5 | `docs/d5/decision.md:107` | orvion-jb9 |
| F44 | До P4 | `docs/d5/decision.md:108` | orvion-rdb, orvion-8e4.15 |
| D11: Состав истории и данных Beads | До открытия | `docs/d5/decision.md:114` | выполнено: два поиска по всей истории, второй в день открытия, рабочего адреса, ключей и внутренних адресов нет, остальные находки принял D16 (records/evidence/orvion-7po/search.md) |
| D11: Независимое чтение первой редакции кода | Сразу после первого коммита кода | `docs/d5/decision.md:115` | orvion-kls.2 |
| D11: Место следующих компонентов | До первого коммита компонента вне этого репозитория | `docs/d5/decision.md:116` | orvion-5zi, orvion-x09.4 |
| GATE-01 |  | `docs/d4/a19-evidence.md#gates` | orvion-x09.10, orvion-x09.76, orvion-8e4.14 |
| GATE-02 |  | `docs/d4/a19-evidence.md#gates` | orvion-6yc.6, orvion-8e4.14 |
| GATE-03 |  | `docs/d4/a19-evidence.md#gates` | orvion-70l.2, orvion-70l.4, orvion-8e4.14 |
| GATE-04 |  | `docs/d4/a19-evidence.md#gates` | orvion-70l.14, orvion-8e4.14 |
| GATE-05 |  | `docs/d4/a19-evidence.md#gates` | orvion-8e4.12, orvion-bjq |
| GATE-06 |  | `docs/d4/a19-evidence.md#gates` | orvion-8e4.8, orvion-b0m |
| GATE-07 |  | `docs/d4/a19-evidence.md#gates` | orvion-8e4.13 |
| Готовность P0 · 1 | P0 | `docs/d4/a19-verification.md:74` | orvion-kls.39, orvion-kls.41 |
| Готовность P0 · 2 | P0 | `docs/d4/a19-verification.md:75` | orvion-kls.35, orvion-kls.36, orvion-kls.41 |
| Готовность P0 · 3 | P0 | `docs/d4/a19-verification.md:76` | orvion-kls.27, orvion-kls.28, orvion-kls.29, orvion-kls.41 |
| Готовность P0 · 4 | P0 | `docs/d4/a19-verification.md:77` | orvion-kls.33, orvion-kls.34, orvion-kls.41 |
| Готовность P0 · 5 | P0 | `docs/d4/a19-verification.md:78` | orvion-kls.40, orvion-kls.41 |
| Готовность P0 · 6 | P0 | `docs/d4/a19-verification.md:79` | orvion-kls.42 |
| Готовность P0 · 7 | P0 | `docs/d4/a19-verification.md:80` | orvion-kls.45 |
| Готовность P0 · 8 | P0 | `docs/d4/a19-verification.md:81` | orvion-kls.32, orvion-kls.41 |
| Готовность P0 · 9 | P0 | `docs/d4/a19-verification.md:82` | orvion-kls.7, orvion-kls.37, orvion-kls.41 |
| Готовность P0 · 10 | P0 | `docs/d4/a19-verification.md:83` | orvion-kls.46, orvion-kls.47, orvion-kls.48 |
| Готовность P1 · 1 | P1 | `docs/d4/a19-evidence.md:207` | orvion-x09.35, orvion-x09.42, orvion-x09.46, orvion-x09.70 |
| Готовность P1 · 2 | P1 | `docs/d4/a19-evidence.md:208` | orvion-x09.51, orvion-x09.54, orvion-x09.70 |
| Готовность P1 · 3 | P1 | `docs/d4/a19-evidence.md:209` | orvion-x09.34 |
| Готовность P1 · 4 | P1 | `docs/d4/a19-evidence.md:210` | orvion-x09.70 |
| Готовность P1 · 5 | P1 | `docs/d4/a19-evidence.md:211` | orvion-x09.72, orvion-x09.73 |
| Готовность P1 · 6 | P1 | `docs/d4/a19-evidence.md:212` | orvion-x09.71 |
| Готовность P2 · 1 | P2 | `docs/d4/a19-evidence.md:224` | orvion-6yc.45 |
| Готовность P2 · 2 | P2 | `docs/d4/a19-evidence.md:225` | orvion-6yc.45 |
| Готовность P2 · 3 | P2 | `docs/d4/a19-evidence.md:226` | orvion-6yc.45 |
| Готовность P2 · 4 | P2 | `docs/d4/a19-evidence.md:227` | orvion-6yc.45 |
| Готовность P2 · 5 | P2 | `docs/d4/a19-evidence.md:228` | orvion-6yc.45 |
| Готовность P2 · 6 | P2 | `docs/d4/a19-evidence.md:229` | orvion-6yc.45 |
| Готовность P2 · 7 | P2 | `docs/d4/a19-evidence.md:230` | orvion-6yc.44, orvion-6yc.45 |
| Готовность P2 · 8 | P2 | `docs/d4/a19-evidence.md:231` | orvion-6yc.43, orvion-6yc.45 |
| Готовность P3 · 1 | P3 | `docs/d4/a19-evidence.md:243` | orvion-70l.85, orvion-70l.86 |
| Готовность P3 · 2 | P3 | `docs/d4/a19-evidence.md:244` | orvion-70l.88 |
| Готовность P3 · 3 | P3 | `docs/d4/a19-evidence.md:245` | orvion-70l.86 |
| Готовность P3 · 4 | P3 | `docs/d4/a19-evidence.md:246` | orvion-70l.91 |
| Готовность P3 · 5 | P3 | `docs/d4/a19-evidence.md:247` | orvion-70l.90 |
| Готовность P3 · 6 | P3 | `docs/d4/a19-evidence.md:248` | orvion-70l.80, orvion-70l.92 |
| Готовность P3 · 7 | P3 | `docs/d4/a19-evidence.md:249` | orvion-70l.89 |
| Готовность P3 · 8 | P3 | `docs/d4/a19-evidence.md:250` | orvion-70l.91 |
| Готовность P4 · 1 | P4 | `docs/d4/a19-evidence.md:279` | orvion-8e4.15 |
| Готовность P4 · 2 | P4 | `docs/d4/a19-evidence.md:280` | orvion-8e4.14, orvion-8e4.15 |
| Готовность P4 · 3 | P4 | `docs/d4/a19-evidence.md:281` | orvion-8e4.5, orvion-8e4.6, orvion-8e4.7, orvion-8e4.13 |
| Готовность P4 · 4 | P4 | `docs/d4/a19-evidence.md:282` | orvion-8e4.11, orvion-8e4.12 |
| Готовность P4 · 5 | P4 | `docs/d4/a19-evidence.md:283` | orvion-8e4.14 |
| Готовность P4 · 6 | P4 | `docs/d4/a19-evidence.md:284` | orvion-bjq, orvion-0qx |
| До начала P0 | P0 | `docs/d4/a19-evidence.md:189` | выполнено: D5 принят, владелец разрешил код и открытие, репозиторий открыт 23 декабря 2026 года и доступен без учётной записи (docs/d5/decision.md#before-code) |
| До начала P1 | P1 | `docs/d4/a19-evidence.md:190` | orvion-x09.20 |
| До начала P2 | P2 | `docs/d4/a19-evidence.md:191` | orvion-7nh, orvion-6yc.7 |
| До начала P3 | P3 | `docs/d4/a19-evidence.md:192` | orvion-70l.24 |
| До начала P4, до запуска | P4, до запуска | `docs/d4/a19-evidence.md:193` | orvion-8e4.11, orvion-8e4.15, orvion-0qx |
| A07 next L568 |  | `docs/d3/a07-network.md:568` | orvion-x09.25, orvion-x09.27 |
| A07 next L569 |  | `docs/d3/a07-network.md:569` | orvion-70l.50 |
| A07 next L570 |  | `docs/d3/a07-network.md:570` | orvion-x09.11, orvion-6yc.3 |
| A07 next L571 |  | `docs/d3/a07-network.md:571` | orvion-70l.41 |
| A07 next L572 |  | `docs/d3/a07-network.md:572` | orvion-70l.54 |
| A07 next L573 |  | `docs/d3/a07-network.md:573` | orvion-x09.35, orvion-x09.55, orvion-x09.56, orvion-70l.88 |
| A07 next L574 |  | `docs/d3/a07-network.md:574` | orvion-70l.18, orvion-70l.88 |
| A08 next L606 |  | `docs/d3/a08-consensus.md:606` | orvion-x09.43 |
| A08 next L607 |  | `docs/d3/a08-consensus.md:607` | orvion-x09.5 |
| A08 next L608 |  | `docs/d3/a08-consensus.md:608` | orvion-x09.1, orvion-x09.11 |
| A08 next L609 |  | `docs/d3/a08-consensus.md:609` | orvion-70l.50 |
| A08 next L610 |  | `docs/d3/a08-consensus.md:610` | orvion-70l.47 |
| A08 next L611 |  | `docs/d3/a08-consensus.md:611` | orvion-x09.19, orvion-x09.20 |
| A08 next L612 |  | `docs/d3/a08-consensus.md:612` | orvion-x09.35, orvion-x09.36, orvion-x09.40, orvion-70l.1 |
| A08 next L613 |  | `docs/d3/a08-consensus.md:613` | orvion-70l.16, orvion-70l.80 |
| A09 next L489 |  | `docs/d3/a09-shards.md:489` | orvion-x09.15 |
| A09 next L490 |  | `docs/d3/a09-shards.md:490` | orvion-x09.15, orvion-x09.17 |
| A09 next L491 |  | `docs/d3/a09-shards.md:491` | orvion-6yc.1 |
| A09 next L492 |  | `docs/d3/a09-shards.md:492` | orvion-x09.47 |
| A09 next L493 |  | `docs/d3/a09-shards.md:493` | orvion-70l.85 |
| A09 next L494 |  | `docs/d3/a09-shards.md:494` | orvion-70l.47 |
| A09 next L495 |  | `docs/d3/a09-shards.md:495` | orvion-x09.52, orvion-x09.53, orvion-x09.54, orvion-x09.65 |
| A09 next L496 |  | `docs/d3/a09-shards.md:496` | orvion-70l.16, orvion-70l.80 |
| A10 next L525 |  | `docs/d3/a10-ledger.md:525` | orvion-kls.8 |
| A10 next L526 |  | `docs/d3/a10-ledger.md:526` | orvion-x09.56 |
| A10 next L527 |  | `docs/d3/a10-ledger.md:527` | orvion-x09.40 |
| A10 next L528 |  | `docs/d3/a10-ledger.md:528` | orvion-x09.51 |
| A10 next L529 |  | `docs/d3/a10-ledger.md:529` | orvion-6yc.13 |
| A10 next L530 |  | `docs/d3/a10-ledger.md:530` | orvion-6yc.10, orvion-70l.76 |
| A10 next L531 |  | `docs/d3/a10-ledger.md:531` | orvion-6yc.26 |
| A10 next L532 |  | `docs/d3/a10-ledger.md:532` | orvion-70l.34 |
| A10 next L533 |  | `docs/d3/a10-ledger.md:533` | orvion-kls.13, orvion-kls.33 |
| A13 next L485 |  | `docs/d3/a13-contracts.md:485` | orvion-6yc.13 |
| A13 next L486 |  | `docs/d3/a13-contracts.md:486` | orvion-6yc.1, orvion-6yc.18, orvion-6yc.22 |
| A13 next L487 |  | `docs/d3/a13-contracts.md:487` | orvion-6yc.10 |
| A13 next L488 |  | `docs/d3/a13-contracts.md:488` | orvion-6yc.11, orvion-6yc.22 |
| A13 next L489 |  | `docs/d3/a13-contracts.md:489` | orvion-6yc.41, orvion-70l.47 |
| A13 next L490 |  | `docs/d3/a13-contracts.md:490` | orvion-6yc.17 |
| A13 next L491 |  | `docs/d3/a13-contracts.md:491` | orvion-70l.73 |
| A14 next L596 |  | `docs/d3/a14-economy.md:596` | orvion-6yc.11 |
| A14 next L597 |  | `docs/d3/a14-economy.md:597` | orvion-8e4.9, orvion-77c, orvion-05j |
| A14 next L598 |  | `docs/d3/a14-economy.md:598` | orvion-70l.23 |
| A14 next L599 |  | `docs/d3/a14-economy.md:599` | orvion-70l.48 |
| A14 next L600 |  | `docs/d3/a14-economy.md:600` | orvion-70l.48, orvion-70l.78 |
| A14 next L601 |  | `docs/d3/a14-economy.md:601` | orvion-6yc.1 |
| A14 next L602 |  | `docs/d3/a14-economy.md:602` | orvion-6yc.11 |
| A14 next L603 |  | `docs/d3/a14-economy.md:603` | orvion-6yc.41, orvion-70l.47 |
| A14 next L604 |  | `docs/d3/a14-economy.md:604` | orvion-6yc.9, orvion-6yc.11, orvion-70l.76, orvion-70l.77, orvion-70l.78 |
| A14 next L605 |  | `docs/d3/a14-economy.md:605` | orvion-8e4.9 |
| A15 open-trust L773 |  | `docs/d3/a15-market.md:773` | orvion-6yc.33 |
| A15 open-trust L774 |  | `docs/d3/a15-market.md:774` | orvion-6yc.32 |
| A15 open-trust L775 |  | `docs/d3/a15-market.md:775` | orvion-6yc.32 |
| A15 open-trust L776 |  | `docs/d3/a15-market.md:776` | orvion-6yc.32, orvion-70l.12 |
| A15 open-trust L777 |  | `docs/d3/a15-market.md:777` | orvion-6yc.32 |
| A15 open-trust L778 |  | `docs/d3/a15-market.md:778` | orvion-6yc.25 |
| A15 open-trust L779 |  | `docs/d3/a15-market.md:779` | orvion-70l.11, orvion-70l.9 |
| A15 open-trust L780 |  | `docs/d3/a15-market.md:780` | orvion-70l.11, orvion-70l.10 |
| A15 open-trust L781 |  | `docs/d3/a15-market.md:781` | orvion-70l.36 |
| A15 open-trust L782 |  | `docs/d3/a15-market.md:782` | orvion-6yc.11 |
| A15 open-trust L783 |  | `docs/d3/a15-market.md:783` | orvion-05j |
| A15 next L866 |  | `docs/d3/a15-market.md:866` | orvion-6yc.33, orvion-70l.8, orvion-70l.9, orvion-70l.10 |
| A15 next L867 |  | `docs/d3/a15-market.md:867` | orvion-6yc.26, orvion-6yc.34 |
| A15 next L868 |  | `docs/d3/a15-market.md:868` | orvion-6yc.23, orvion-6yc.24 |
| A15 next L869 |  | `docs/d3/a15-market.md:869` | orvion-6yc.25 |
| A15 next L870 |  | `docs/d3/a15-market.md:870` | orvion-dbn, orvion-6yc.35, orvion-6yc.40, orvion-70l.7 |
| A15 next L871 |  | `docs/d3/a15-market.md:871` | orvion-6yc.11 |
| A15 next L872 |  | `docs/d3/a15-market.md:872` | передать P3: аренда сервиса и том Orvion Cloud, до первой аренды сервиса (docs/d3/a15-market.md#next); выполнено: A16 дал все четыре ответа — аренда живёт по интервалам, у писателя есть поколение, том лежит до замены или конца окна, льготный срок назван. Код и прогоны ведут p3-volume-journal и p3-t10 (docs/d3/a16-cloud.md#next) |
| A15 next L873 |  | `docs/d3/a15-market.md:873` | orvion-6yc.41, orvion-70l.57 |
| A15 next L874 |  | `docs/d3/a15-market.md:874` | orvion-6yc.38 |
| A15 next L880 |  | `docs/d3/a15-market.md:880` | orvion-6yc.31 |
| A15 next L881 |  | `docs/d3/a15-market.md:881` | orvion-6yc.31 |
| A15 next L882 |  | `docs/d3/a15-market.md:882` | orvion-6yc.31 |
| A15 next L883 |  | `docs/d3/a15-market.md:883` | orvion-6yc.31 |
| A15 next L884 |  | `docs/d3/a15-market.md:884` | orvion-6yc.32 |
| A16 open L671 |  | `docs/d3/a16-cloud.md:671` | orvion-70l.61 |
| A16 open L672 |  | `docs/d3/a16-cloud.md:672` | orvion-70l.61 |
| A16 open L673 |  | `docs/d3/a16-cloud.md:673` | orvion-70l.61 |
| A16 open L674 |  | `docs/d3/a16-cloud.md:674` | orvion-70l.61 |
| A16 open L675 |  | `docs/d3/a16-cloud.md:675` | orvion-70l.61 |
| A16 open L676 |  | `docs/d3/a16-cloud.md:676` | orvion-70l.64 |
| A16 open L677 |  | `docs/d3/a16-cloud.md:677` | orvion-70l.64 |
| A16 open L678 |  | `docs/d3/a16-cloud.md:678` | orvion-70l.64 |
| A16 open L679 |  | `docs/d3/a16-cloud.md:679` | orvion-70l.64 |
| A16 open L680 |  | `docs/d3/a16-cloud.md:680` | orvion-70l.29 |
| A16 open L681 |  | `docs/d3/a16-cloud.md:681` | orvion-70l.64 |
| A16 open L682 |  | `docs/d3/a16-cloud.md:682` | orvion-70l.64 |
| A16 next L696 |  | `docs/d3/a16-cloud.md:696` | orvion-70l.29 |
| A16 next L697 |  | `docs/d3/a16-cloud.md:697` | orvion-70l.28 |
| A16 next L698 |  | `docs/d3/a16-cloud.md:698` | orvion-70l.28 |
| A16 next L699 |  | `docs/d3/a16-cloud.md:699` | orvion-70l.31 |
| A16 next L700 |  | `docs/d3/a16-cloud.md:700` | orvion-70l.5 |
| A16 next L701 |  | `docs/d3/a16-cloud.md:701` | orvion-70l.29, orvion-70l.64 |
| A16 next L702 |  | `docs/d3/a16-cloud.md:702` | orvion-70l.30 |
| A16 next L703 |  | `docs/d3/a16-cloud.md:703` | orvion-70l.57 |
| A16 next L704 |  | `docs/d3/a16-cloud.md:704` | orvion-70l.61, orvion-70l.62 |
| A16 next L705 |  | `docs/d3/a16-cloud.md:705` | orvion-70l.46, orvion-70l.87, orvion-70l.88 |
| A17 next L1287 |  | `docs/d3/a17-clients.md:1287` | orvion-70l.32 |
| A17 next L1288 |  | `docs/d3/a17-clients.md:1288` | orvion-70l.32 |
| A17 next L1289 |  | `docs/d3/a17-clients.md:1289` | orvion-70l.66 |
| A17 next L1290 |  | `docs/d3/a17-clients.md:1290` | orvion-70l.32, orvion-70l.15 |
| A17 next L1291 |  | `docs/d3/a17-clients.md:1291` | orvion-70l.32 |
| A17 next L1292 |  | `docs/d3/a17-clients.md:1292` | orvion-70l.27 |
| A17 next L1293 |  | `docs/d3/a17-clients.md:1293` | выполнено: ответ уже записан в кодах, хранилище и согласии, открытого «Нужно» в строке нет. Экран и тесты ведут p3-rpc и p3-wallet (docs/d3/a17-clients.md#codes) |
| A17 next L1294 |  | `docs/d3/a17-clients.md:1294` | orvion-6yc.41 |
| A17 next L1295 |  | `docs/d3/a17-clients.md:1295` | orvion-70l.32 |
| A17 next L1296 |  | `docs/d3/a17-clients.md:1296` | orvion-70l.64 |
| A17 next L1297 |  | `docs/d3/a17-clients.md:1297` | orvion-70l.66, orvion-70l.69 |
| A17 next L1298 |  | `docs/d3/a17-clients.md:1298` | orvion-70l.54, orvion-70l.79 |
| A17 open L1306 |  | `docs/d3/a17-clients.md:1306` | orvion-6yc.20 |
| A17 open L1307 |  | `docs/d3/a17-clients.md:1307` | orvion-6yc.1 |
| A17 open L1308 |  | `docs/d3/a17-clients.md:1308` | orvion-70l.89 |
| A17 open L1309 |  | `docs/d3/a17-clients.md:1309` | orvion-70l.66 |
| A17 open L1310 |  | `docs/d3/a17-clients.md:1310` | orvion-70l.66 |
| A17 open L1311 |  | `docs/d3/a17-clients.md:1311` | orvion-6yc.41 |
| A17 open L1312 |  | `docs/d3/a17-clients.md:1312` | orvion-70l.58, orvion-70l.79 |
| A17 open L1313 |  | `docs/d3/a17-clients.md:1313` | orvion-70l.89 |
| A17 open L1314 |  | `docs/d3/a17-clients.md:1314` | orvion-70l.37 |
| A17 open L1315 |  | `docs/d3/a17-clients.md:1315` | orvion-70l.69 |
| A17 open L1316 |  | `docs/d3/a17-clients.md:1316` | orvion-70l.36 |
| A17 open L1317 |  | `docs/d3/a17-clients.md:1317` | orvion-6yc.31 |
| A17 open L1318 |  | `docs/d3/a17-clients.md:1318` | orvion-70l.67 |
| A17 open L1319 |  | `docs/d3/a17-clients.md:1319` | orvion-70l.68 |
| A17 open L1320 |  | `docs/d3/a17-clients.md:1320` | orvion-70l.64 |
| A17 open L1321 |  | `docs/d3/a17-clients.md:1321` | orvion-70l.19 |
| A19 next L763 |  | `docs/d4/a19-verification.md:763` | orvion-kls.13 |
| A19 next L764 |  | `docs/d4/a19-verification.md:764` | orvion-kls.33 |
| A19 next L765 |  | `docs/d4/a19-verification.md:765` | orvion-kls.21, orvion-kls.26 |
| A19 next L766 |  | `docs/d4/a19-verification.md:766` | orvion-kls.12, orvion-kls.25 |
| A19 next L767 |  | `docs/d4/a19-verification.md:767` | orvion-kls.42 |
| A19 next L768 |  | `docs/d4/a19-verification.md:768` | orvion-kls.44 |
| A19 next L774 |  | `docs/d4/a19-verification.md:774` | orvion-x09.55, orvion-x09.56, orvion-70l.88 |
| A19 next L775 |  | `docs/d4/a19-verification.md:775` | orvion-x09.36, orvion-70l.1, orvion-70l.80 |
| A19 next L776 |  | `docs/d4/a19-verification.md:776` | orvion-x09.51, orvion-x09.53, orvion-x09.54, orvion-x09.65 |
| A19 next L777 |  | `docs/d4/a19-verification.md:777` | orvion-6yc.17, orvion-6yc.22 |
| A19 next L778 |  | `docs/d4/a19-verification.md:778` | orvion-6yc.9, orvion-6yc.10, orvion-70l.76 |
| A19 next L779 |  | `docs/d4/a19-verification.md:779` | orvion-6yc.38 |
| A19 next L780 |  | `docs/d4/a19-verification.md:780` | orvion-70l.61, orvion-70l.62 |
| A19 next L781 |  | `docs/d4/a19-verification.md:781` | orvion-70l.69 |
| A19 next L782 |  | `docs/d4/a19-verification.md:782` | orvion-x09.69, orvion-8e4.2 |
| A19 next L783 |  | `docs/d4/a19-verification.md:783` | orvion-6yc.20 |
| A19 next L784 |  | `docs/d4/a19-verification.md:784` | orvion-6yc.42 |
| A19 next L790 |  | `docs/d4/a19-verification.md:790` | orvion-70l.88 |
| A19 next L791 |  | `docs/d4/a19-verification.md:791` | orvion-70l.79 |
| A19 next L792 |  | `docs/d4/a19-verification.md:792` | orvion-6yc.18 |
| A19 next L793 |  | `docs/d4/a19-verification.md:793` | orvion-x09.15 |
| A19 next L794 |  | `docs/d4/a19-verification.md:794` | orvion-70l.48 |
| A19 next L795 |  | `docs/d4/a19-verification.md:795` | выполнено: переход и слова о паузе внесены в ТЗ 23 декабря 2026 года, владелец утвердил (docs/d1/a03-requirements.md#srs-change) |
| A19 next L796 |  | `docs/d4/a19-verification.md:796` | orvion-kls.1 |
| A19 next L797 |  | `docs/d4/a19-verification.md:797` | orvion-x09.8 |
| A19 next L798 |  | `docs/d4/a19-verification.md:798` | orvion-kls.42 |
| A19 next L799 |  | `docs/d4/a19-verification.md:799` | orvion-kls.45 |
| A19.4 evidence-open L361 |  | `docs/d4/a19-evidence.md:361` | orvion-x09.69 |
| A19.4 evidence-open L362 |  | `docs/d4/a19-evidence.md:362` | orvion-l41 |
| A19.4 evidence-open L363 |  | `docs/d4/a19-evidence.md:363` | orvion-8e4.2 |
| A19.4 evidence-open L364 |  | `docs/d4/a19-evidence.md:364` | orvion-7nh, orvion-cmn, orvion-70l.20, orvion-8e4.5, orvion-8e4.6, orvion-8e4.7, orvion-fcf, orvion-l7a |
| A20 next L996 |  | `docs/d4/a20-operations.md:996` | orvion-70l.18, orvion-70l.88 |
| A20 next L997 |  | `docs/d4/a20-operations.md:997` | orvion-x09.20 |
| A20 next L998 |  | `docs/d4/a20-operations.md:998` | orvion-70l.16, orvion-70l.74, orvion-70l.75 |
| A20 next L999 |  | `docs/d4/a20-operations.md:999` | orvion-70l.16, orvion-70l.74 |
| A20 next L1000 |  | `docs/d4/a20-operations.md:1000` | orvion-70l.73 |
| A20 next L1001 |  | `docs/d4/a20-operations.md:1001` | orvion-8e4.9 |
| A20 next L1002 |  | `docs/d4/a20-operations.md:1002` | orvion-70l.79 |
| A20 next L1003 |  | `docs/d4/a20-operations.md:1003` | orvion-70l.46, orvion-70l.87, orvion-70l.88 |
| A20 next L1004 |  | `docs/d4/a20-operations.md:1004` | orvion-70l.58, orvion-70l.52 |
| A20 next L1005 |  | `docs/d4/a20-operations.md:1005` | orvion-70l.19 |
| A20 next L1006 |  | `docs/d4/a20-operations.md:1006` | orvion-70l.19 |
| A20 next L1007 |  | `docs/d4/a20-operations.md:1007` | orvion-70l.79, orvion-70l.80, orvion-70l.88 |
| A20 next L1008 |  | `docs/d4/a20-operations.md:1008` | orvion-cmn, orvion-70l.20, orvion-8e4.5, orvion-8e4.6, orvion-8e4.7 |
| A20 next L1009 |  | `docs/d4/a20-operations.md:1009` | orvion-70l.91, orvion-8e4.10, orvion-8e4.15 |
| A20 next L1015 |  | `docs/d4/a20-operations.md:1015` | orvion-70l.15, orvion-70l.16 |
| A20 next L1016 |  | `docs/d4/a20-operations.md:1016` | orvion-70l.15, orvion-70l.16 |
| A20 next L1017 |  | `docs/d4/a20-operations.md:1017` | orvion-70l.16, orvion-70l.75 |
| A20 next L1018 |  | `docs/d4/a20-operations.md:1018` | orvion-70l.49 |
| A20 next L1019 |  | `docs/d4/a20-operations.md:1019` | orvion-70l.15 |
| A20 next L1020 |  | `docs/d4/a20-operations.md:1020` | orvion-70l.58, orvion-70l.79 |
| A20 next L1021 |  | `docs/d4/a20-operations.md:1021` | orvion-70l.79, orvion-8e4.1 |
| A20 next L1027 |  | `docs/d4/a20-operations.md:1027` | orvion-8e4.12, orvion-z9b |
| A20 next L1028 |  | `docs/d4/a20-operations.md:1028` | orvion-77c |
| A20 next L1029 |  | `docs/d4/a20-operations.md:1029` | orvion-8e4.3, orvion-8e4.4 |
| A20 next L1030 |  | `docs/d4/a20-operations.md:1030` | orvion-70l.1, orvion-70l.17 |
| A20 next L1031 |  | `docs/d4/a20-operations.md:1031` | orvion-8e4.3, orvion-8e4.4 |
| A20 next L1032 |  | `docs/d4/a20-operations.md:1032` | orvion-8e4.9, orvion-05j |
| A20 next L1033 |  | `docs/d4/a20-operations.md:1033` | orvion-b0m |
| A20 next L1034 |  | `docs/d4/a20-operations.md:1034` | orvion-70l.19, orvion-26d |
| A20 next L1035 |  | `docs/d4/a20-operations.md:1035` | orvion-cmn, orvion-70l.20, orvion-8e4.5, orvion-8e4.6, orvion-fcf |
| A20 next L1036 |  | `docs/d4/a20-operations.md:1036` | orvion-70l.18, orvion-26d |

## Записи A19

| Условие | Срок | Источник | Задача или итог |
|---|---|---|---|
| PUR-01 | P2 | `docs/d4/a19-records.md:30` | T08: orvion-6yc.38; T12: orvion-70l.69; T12+простой: orvion-70l.69; ДП-35: orvion-6yc.42, orvion-70l.89 |
| PUR-02 | P3 | `docs/d4/a19-records.md:31` | orvion-70l.88, orvion-70l.91 |
| FLOW-01 | P2 | `docs/d4/a19-records.md:32` | T08: orvion-6yc.38; T08+вдвоём: orvion-6yc.38 |
| FLOW-02 | P2 | `docs/d4/a19-records.md:33` | T08: orvion-6yc.38 |
| RULE-01 | P0 | `docs/d4/a19-records.md:34` | orvion-kls.46 |
| RULE-02 | P0 | `docs/d4/a19-records.md:35` | orvion-kls.46 |
| RULE-03 | P3 | `docs/d4/a19-records.md:36` | orvion-3jz, orvion-70l.91, orvion-bjq |
| DEC-NET | P1 | `docs/d4/a19-records.md:37` | orvion-x09.75, orvion-70l.91 |
| DEC-SH | P3 | `docs/d4/a19-records.md:38` | orvion-70l.91 |
| DEC-TX | P1 | `docs/d4/a19-records.md:39` | T02: orvion-kls.30, orvion-kls.31, orvion-x09.42; T08: orvion-6yc.38 |
| DEC-PRIV | P3 | `docs/d4/a19-records.md:40` | orvion-6yc.5, orvion-70l.91 |
| DEC-ECO | P4 | `docs/d4/a19-records.md:41` | orvion-70l.91 |
| DEC-JOB | P3 | `docs/d4/a19-records.md:42` | T08: orvion-6yc.38; T12: orvion-70l.69; ДП-19: orvion-6yc.28; ДП-20: orvion-6yc.31 |
| DEC-APP | P3 | `docs/d4/a19-records.md:43` | T10: orvion-70l.61; T16: orvion-70l.62; ДП-27: orvion-70l.63; ДП-28: orvion-70l.63 |
| DEC-UX | P3 | `docs/d4/a19-records.md:44` | T12: orvion-70l.69; ДП-31: orvion-70l.67; ДП-33: orvion-70l.66 |
| DEC-GOV | P3 | `docs/d4/a19-records.md:45` | orvion-70l.87 |
| PH-0 | P0 | `docs/d4/a19-records.md:46` | orvion-kls.48 |
| PH-1 | P1 | `docs/d4/a19-records.md:47` | T01: orvion-x09.35; T02: orvion-kls.30, orvion-kls.31, orvion-x09.42; T03: orvion-x09.51; T04: orvion-x09.54; ДП-01: orvion-x09.55; Готовность P1: orvion-x09.76; Матрица нагрузки P1: orvion-x09.72, orvion-x09.73 |
| PH-2 | P2 | `docs/d4/a19-records.md:48` | T05: orvion-6yc.20; T06: orvion-6yc.17; T08: orvion-6yc.38; ДП-11: orvion-6yc.4, orvion-6yc.5; ДП-12: orvion-6yc.3, orvion-6yc.21; ДП-13: orvion-6yc.22; Готовность P2: orvion-6yc.45 |
| PH-3 | P3 | `docs/d4/a19-records.md:49` | orvion-70l.86, orvion-70l.92 |
| PH-4 | P4 | `docs/d4/a19-records.md:50` | orvion-8e4.15, orvion-bjq |
| PH-5 | P5 | `docs/d4/a19-records.md:51` | orvion-jb9 |
| LIMIT-01 | P3 | `docs/d4/a19-records.md:52` | orvion-70l.91, orvion-rdb |
| ROLE-01 | P1 | `docs/d4/a19-records.md:58` | T01: orvion-x09.35; T01+журнал: orvion-x09.36 |
| ROLE-02 | P2 | `docs/d4/a19-records.md:59` | T08: orvion-6yc.38; T08+закрытие: orvion-6yc.38 |
| ROLE-03 | P3 | `docs/d4/a19-records.md:60` | T10: orvion-70l.61; T10+нехватка: orvion-70l.61; T15: orvion-70l.11 |
| ROLE-04 | P1 | `docs/d4/a19-records.md:61` | T13: orvion-70l.88, orvion-8e4.11; ДП-03: orvion-x09.59; ДП-41: orvion-x09.66, orvion-70l.84 |
| ROLE-05 | P1 | `docs/d4/a19-records.md:62` | T09: orvion-70l.7, orvion-70l.37; T09+роли: orvion-x09.67, orvion-70l.7, orvion-70l.37 |
| NET-01.a | P1 | `docs/d4/a19-records.md:63` | T03: orvion-x09.51; ДП-41: orvion-x09.66, orvion-70l.84 |
| NET-01.b | P1 | `docs/d4/a19-records.md:64` | ДП-04: orvion-x09.60 |
| NET-02.a | P1 | `docs/d4/a19-records.md:65` | orvion-x09.1, orvion-x09.75 |
| NET-02.b | P1 | `docs/d4/a19-records.md:66` | T01: orvion-x09.35; T01+клон: orvion-x09.36; ДП-06: orvion-6yc.23, orvion-70l.1, orvion-70l.3 |
| NET-02.c | P1 | `docs/d4/a19-records.md:67` | T01: orvion-x09.35; T01+вес: orvion-x09.36; T01+журнал: orvion-x09.36 |
| NET-03.a | P1 | `docs/d4/a19-records.md:68` | ДП-05: orvion-x09.62, orvion-70l.77; ДП-06: orvion-6yc.23, orvion-70l.1, orvion-70l.3 |
| NET-03.b | P3 | `docs/d4/a19-records.md:69` | ДП-05: orvion-x09.62, orvion-70l.77; ДП-06: orvion-6yc.23, orvion-70l.1, orvion-70l.3 |
| NET-03.c | P3 | `docs/d4/a19-records.md:70` | ДП-05: orvion-x09.62, orvion-70l.77 |
| NET-03.d | P1 | `docs/d4/a19-records.md:71` | T03: orvion-x09.51; T03+отказ: orvion-x09.52; T07+отказ: orvion-70l.78; ДП-37: orvion-70l.80, orvion-8e4.4 |
| NET-04.a | P1 | `docs/d4/a19-records.md:72` | T13: orvion-70l.88, orvion-8e4.11; ДП-03: orvion-x09.59 |
| NET-04.b | P3 | `docs/d4/a19-records.md:73` | T13: orvion-70l.88, orvion-8e4.11; ДП-41: orvion-x09.66, orvion-70l.84 |
| SH-01.a | P1 | `docs/d4/a19-records.md:74` | T03: orvion-x09.51; T04: orvion-x09.54 |
| SH-01.b | P1 | `docs/d4/a19-records.md:75` | T03: orvion-x09.51; T02+маршрут: orvion-x09.46 |
| SH-02.a | P1 | `docs/d4/a19-records.md:76` | ДП-38: orvion-x09.65 |
| SH-02.b | P1 | `docs/d4/a19-records.md:77` | T03+порог: orvion-x09.53; ДП-38: orvion-x09.65 |
| SH-03 | P1 | `docs/d4/a19-records.md:78` | T04: orvion-x09.54; T04+соседи: orvion-x09.54; T04+wasm: orvion-6yc.16; Матрица нагрузки P1: orvion-x09.72, orvion-x09.73 |
| SH-04.a | P1 | `docs/d4/a19-records.md:79` | T03: orvion-x09.51; T04: orvion-x09.54; ДП-02: orvion-x09.56, orvion-x09.57, orvion-x09.58, orvion-x09.70, orvion-6yc.29, orvion-6yc.43, orvion-70l.60, orvion-70l.70, orvion-70l.50, orvion-70l.86 |
| SH-04.b | P1 | `docs/d4/a19-records.md:80` | T03: orvion-x09.51 |
| SH-04.c | P1 | `docs/d4/a19-records.md:81` | T03: orvion-x09.51; T03+копия: orvion-x09.52 |
| SH-04.d | P1 | `docs/d4/a19-records.md:82` | T03: orvion-x09.51; T03+отказ: orvion-x09.52 |
| TX-01.a | P0 | `docs/d4/a19-records.md:88` | ДП-07: orvion-kls.7, orvion-x09.7, orvion-x09.14, orvion-x09.17, orvion-6yc.13, orvion-6yc.25, orvion-70l.33, orvion-70l.38 |
| TX-01.b | P0 | `docs/d4/a19-records.md:89` | T03: orvion-x09.51; T05: orvion-6yc.20; T05+виды: orvion-6yc.21; E01–E14: orvion-kls.27, orvion-kls.28; E16: orvion-kls.29 |
| TX-02.a | P1 | `docs/d4/a19-records.md:90` | ДП-08: orvion-x09.63, orvion-6yc.16 |
| TX-02.b | P1 | `docs/d4/a19-records.md:91` | T04: orvion-x09.54; T04+wasm: orvion-6yc.16; ДП-08: orvion-x09.63, orvion-6yc.16 |
| TX-03.a | P0 | `docs/d4/a19-records.md:92` | T02: orvion-kls.30, orvion-kls.31, orvion-x09.42; Клетки A10: orvion-kls.33, orvion-kls.34 |
| TX-03.b | P0 | `docs/d4/a19-records.md:93` | T02: orvion-kls.30, orvion-kls.31, orvion-x09.42; Клетки A10: orvion-kls.33, orvion-kls.34 |
| TX-03.c | P0 | `docs/d4/a19-records.md:94` | T02: orvion-kls.30, orvion-kls.31, orvion-x09.42; 1 000 seed: orvion-kls.35; E01–E14: orvion-kls.27, orvion-kls.28; E16: orvion-kls.29 |
| TX-03.d | P0 | `docs/d4/a19-records.md:95` | T02: orvion-kls.30, orvion-kls.31, orvion-x09.42; 1 000 seed: orvion-kls.35 |
| TX-03.e | P0 | `docs/d4/a19-records.md:96` | T02: orvion-kls.30, orvion-kls.31, orvion-x09.42 |
| TX-03.f | P1 | `docs/d4/a19-records.md:97` | T01: orvion-x09.35; T01+передача: orvion-x09.40; T02: orvion-kls.30, orvion-kls.31, orvion-x09.42; T03: orvion-x09.51 |
| TX-03.g | P0 | `docs/d4/a19-records.md:98` | T02: orvion-kls.30, orvion-kls.31, orvion-x09.42; T02+плата: orvion-70l.76, orvion-6yc.46 |
| TX-04.a | P2 | `docs/d4/a19-records.md:99` | T08: orvion-6yc.38; T08+плата: orvion-6yc.38; ДП-02: orvion-x09.56, orvion-x09.57, orvion-x09.58, orvion-x09.70, orvion-6yc.29, orvion-6yc.43, orvion-70l.60, orvion-70l.70, orvion-70l.50, orvion-70l.86 |
| TX-04.b | P2 | `docs/d4/a19-records.md:100` | T08: orvion-6yc.38; T08+неверно: orvion-6yc.38; E15: orvion-6yc.26 |
| INV-01 | P0 | `docs/d4/a19-records.md:101` | T02: orvion-kls.30, orvion-kls.31, orvion-x09.42; T05: orvion-6yc.20; 1 000 seed: orvion-kls.35 |
| INV-02 | P0 | `docs/d4/a19-records.md:102` | T02: orvion-kls.30, orvion-kls.31, orvion-x09.42; T07: orvion-6yc.9, orvion-70l.78, orvion-70l.86; Проверки после события: orvion-kls.23 |
| INV-03 | P2 | `docs/d4/a19-records.md:103` | orvion-6yc.5 |
| PRIV-01.a | P1 | `docs/d4/a19-records.md:104` | orvion-x09.2, orvion-x09.64, orvion-x09.75 |
| PRIV-01.b | P1 | `docs/d4/a19-records.md:105` | ДП-09: orvion-x09.64; ДП-10: orvion-6yc.20, orvion-70l.37, orvion-70l.63, orvion-70l.66 |
| PRIV-01.c | P1 | `docs/d4/a19-records.md:106` | ДП-09: orvion-x09.64 |
| PRIV-02.a | P2 | `docs/d4/a19-records.md:107` | T05: orvion-6yc.20; T05+виды: orvion-6yc.21; T05+поиск: orvion-6yc.20; T05+плата: orvion-6yc.21 |
| PRIV-02.b | P2 | `docs/d4/a19-records.md:108` | T03: orvion-x09.51; T05: orvion-6yc.20; ДП-11: orvion-6yc.4, orvion-6yc.5 |
| PRIV-02.c | P2 | `docs/d4/a19-records.md:109` | T05: orvion-6yc.20; T12: orvion-70l.69 |
| PRIV-02.d | P2 | `docs/d4/a19-records.md:110` | orvion-6yc.5 |
| PRIV-02.e | P2 | `docs/d4/a19-records.md:111` | ДП-11: orvion-6yc.4, orvion-6yc.5 |
| VIS-01 | P2 | `docs/d4/a19-records.md:112` | T05: orvion-6yc.20; T05+виды: orvion-6yc.21 |
| VIS-02 | P2 | `docs/d4/a19-records.md:113` | ДП-12: orvion-6yc.3, orvion-6yc.21 |
| VIS-03 | P2 | `docs/d4/a19-records.md:114` | ДП-13: orvion-6yc.22; T05: orvion-6yc.20 |
| VIS-04 | P2 | `docs/d4/a19-records.md:115` | T09: orvion-70l.7, orvion-70l.37; ДП-25: orvion-6yc.40 |
| PRIV-03.a | P2 | `docs/d4/a19-records.md:116` | T06: orvion-6yc.17; T06+пределы: orvion-6yc.17; T06+отзыв: orvion-70l.73; ДП-14: orvion-6yc.17 |
| PRIV-03.b | P1 | `docs/d4/a19-records.md:117` | orvion-x09.75, orvion-6yc.7 |
| PRIV-04.a | P2 | `docs/d4/a19-records.md:118` | T05: orvion-6yc.20; ДП-13: orvion-6yc.22; ДП-25: orvion-6yc.40 |
| PRIV-04.b | P2 | `docs/d4/a19-records.md:119` | ДП-13: orvion-6yc.22 |
| ECO-01.a | P4 | `docs/d4/a19-records.md:125` | T07: orvion-6yc.9, orvion-70l.78, orvion-70l.86; T07+открыто: orvion-8e4.11; ДП-40: orvion-70l.87, orvion-8e4.10 |
| ECO-01.b | P3 | `docs/d4/a19-records.md:126` | T07: orvion-6yc.9, orvion-70l.78, orvion-70l.86; T07+старт: orvion-70l.78; ДП-18: orvion-70l.78 |
| ECO-01.c | P3 | `docs/d4/a19-records.md:127` | T07: orvion-6yc.9, orvion-70l.78, orvion-70l.86; T07+отказ: orvion-70l.78 |
| ECO-01.d | P4 | `docs/d4/a19-records.md:128` | T07: orvion-6yc.9, orvion-70l.78, orvion-70l.86; T07+отказ: orvion-70l.78; ДП-06: orvion-6yc.23, orvion-70l.1, orvion-70l.3; ДП-17: orvion-70l.77, orvion-8e4.2, orvion-8e4.12 |
| ECO-02.a | P3 | `docs/d4/a19-records.md:129` | orvion-70l.78 |
| ECO-02.b | P4 | `docs/d4/a19-records.md:130` | orvion-8e4.2, orvion-77c |
| ECO-02.c | P3 | `docs/d4/a19-records.md:131` | T07: orvion-6yc.9, orvion-70l.78, orvion-70l.86; ДП-39: orvion-kls.37 |
| ECO-02.d | P4 | `docs/d4/a19-records.md:132` | orvion-8e4.2, orvion-8e4.9, orvion-77c |
| ECO-02.e | P3 | `docs/d4/a19-records.md:133` | ДП-17: orvion-70l.77, orvion-8e4.2, orvion-8e4.12 |
| ECO-03.a | P2 | `docs/d4/a19-records.md:134` | ДП-16: orvion-6yc.10, orvion-70l.76, orvion-6yc.46 |
| ECO-03.b | P2 | `docs/d4/a19-records.md:135` | T07: orvion-6yc.9, orvion-70l.78, orvion-70l.86; T02+плата: orvion-70l.76, orvion-6yc.46 |
| ECO-03.c | P2 | `docs/d4/a19-records.md:136` | T07: orvion-6yc.9, orvion-70l.78, orvion-70l.86; T02+плата: orvion-70l.76, orvion-6yc.46; ДП-16: orvion-6yc.10, orvion-70l.76, orvion-6yc.46 |
| ECO-04.a | P2 | `docs/d4/a19-records.md:137` | T14: orvion-6yc.10, orvion-70l.76, orvion-70l.86; T14+единицы: orvion-70l.76; T14+вызовы: orvion-70l.76 |
| ECO-04.b | P2 | `docs/d4/a19-records.md:138` | T14: orvion-6yc.10, orvion-70l.76, orvion-70l.86; T14+ожидание: orvion-6yc.10, orvion-70l.76; T14+приватность: orvion-70l.76 |
| MODEL-01 | P0 | `docs/d4/a19-records.md:139` | T07: orvion-6yc.9, orvion-70l.78, orvion-70l.86; ДП-39: orvion-kls.37 |
| MODEL-02 | P0 | `docs/d4/a19-records.md:140` | T07: orvion-6yc.9, orvion-70l.78, orvion-70l.86; ДП-39: orvion-kls.37 |
| MODEL-03 | P0 | `docs/d4/a19-records.md:141` | ДП-39: orvion-kls.37 |
| MODEL-04 | P0 | `docs/d4/a19-records.md:142` | T07: orvion-6yc.9, orvion-70l.78, orvion-70l.86; ДП-39: orvion-kls.37 |
| MODEL-05 | P0 | `docs/d4/a19-records.md:143` | T07: orvion-6yc.9, orvion-70l.78, orvion-70l.86; ДП-39: orvion-kls.37 |
| JOB-01 | P2 | `docs/d4/a19-records.md:149` | ДП-24: orvion-6yc.39 |
| JOB-02.a | P2 | `docs/d4/a19-records.md:150` | T08: orvion-6yc.38; ДП-19: orvion-6yc.28 |
| JOB-02.b | P2 | `docs/d4/a19-records.md:151` | ДП-19: orvion-6yc.28 |
| JOB-02.c | P2 | `docs/d4/a19-records.md:152` | ДП-19: orvion-6yc.28 |
| JOB-02.d | P2 | `docs/d4/a19-records.md:153` | ДП-19: orvion-6yc.28 |
| JOB-02.e | P2 | `docs/d4/a19-records.md:154` | T08: orvion-6yc.38; T08+плата: orvion-6yc.38 |
| JOB-03.a | P2 | `docs/d4/a19-records.md:155` | T08: orvion-6yc.38; ДП-02: orvion-x09.56, orvion-x09.57, orvion-x09.58, orvion-x09.70, orvion-6yc.29, orvion-6yc.43, orvion-70l.60, orvion-70l.70, orvion-70l.50, orvion-70l.86 |
| JOB-03.b | P2 | `docs/d4/a19-records.md:156` | T08: orvion-6yc.38; T08+закрытие: orvion-6yc.38 |
| JOB-03.c | P2 | `docs/d4/a19-records.md:157` | T08: orvion-6yc.38; T08+закрытие: orvion-6yc.38; ДП-23: orvion-6yc.32, orvion-70l.12 |
| JOB-03.d | P2 | `docs/d4/a19-records.md:158` | T08: orvion-6yc.38; T08+неверно: orvion-6yc.38 |
| JOB-03.e | P2 | `docs/d4/a19-records.md:159` | T08: orvion-6yc.38; T08+закрытие: orvion-6yc.38; ДП-22: orvion-6yc.32, orvion-70l.12; ДП-23: orvion-6yc.32, orvion-70l.12 |
| JOB-04.a | P2 | `docs/d4/a19-records.md:160` | T12: orvion-70l.69; T12+рост: orvion-70l.69; ДП-20: orvion-6yc.31; ДП-34: orvion-6yc.31, orvion-6yc.41, orvion-70l.36 |
| JOB-04.b | P2 | `docs/d4/a19-records.md:161` | ДП-22: orvion-6yc.32, orvion-70l.12; ДП-42: orvion-6yc.30 |
| UNIT-01 | P2 | `docs/d4/a19-records.md:162` | T08: orvion-6yc.38; ДП-21: orvion-6yc.33, orvion-70l.12 |
| UNIT-02 | P3 | `docs/d4/a19-records.md:163` | T15: orvion-70l.11; T15+серия: orvion-70l.11 |
| UNIT-03 | P3 | `docs/d4/a19-records.md:164` | T15: orvion-70l.11; T15+часть: orvion-70l.11 |
| UNIT-04 | P3 | `docs/d4/a19-records.md:165` | ДП-26: orvion-70l.36 |
| UNIT-05 | P2 | `docs/d4/a19-records.md:166` | ДП-24: orvion-6yc.39 |
| JOB-05.a | P2 | `docs/d4/a19-records.md:167` | ДП-25: orvion-6yc.40 |
| JOB-05.b | P3 | `docs/d4/a19-records.md:168` | T09: orvion-70l.7, orvion-70l.37; T09+GPU: orvion-70l.7, orvion-70l.37 |
| JOB-06.a | P2 | `docs/d4/a19-records.md:169` | T09: orvion-70l.7, orvion-70l.37; T09+GPU: orvion-70l.7, orvion-70l.37 |
| JOB-06.b | P2 | `docs/d4/a19-records.md:170` | T09: orvion-70l.7, orvion-70l.37 |
| APP-01.a | P3 | `docs/d4/a19-records.md:176` | T16: orvion-70l.62; ДП-27: orvion-70l.63 |
| APP-01.b | P3 | `docs/d4/a19-records.md:177` | T10: orvion-70l.61; T16: orvion-70l.62; T16+слот: orvion-70l.62 |
| APP-01.c | P3 | `docs/d4/a19-records.md:178` | ДП-27: orvion-70l.63 |
| APP-02.a | P3 | `docs/d4/a19-records.md:179` | T10: orvion-70l.61; T10+площадка: orvion-70l.61; ДП-29: orvion-70l.64 |
| APP-02.b | P3 | `docs/d4/a19-records.md:180` | T16: orvion-70l.62; T10+нехватка: orvion-70l.61 |
| APP-03.a | P3 | `docs/d4/a19-records.md:181` | T10: orvion-70l.61; T10+хранилища: orvion-70l.61; T10+снимок: orvion-70l.61; T15: orvion-70l.11; ДП-30: orvion-70l.65 |
| APP-03.b | P3 | `docs/d4/a19-records.md:182` | T10: orvion-70l.61; T16: orvion-70l.62; T16+граница: orvion-70l.62 |
| APP-04.a | P3 | `docs/d4/a19-records.md:183` | T16: orvion-70l.62; T16+имя: orvion-70l.62 |
| APP-04.b | P3 | `docs/d4/a19-records.md:184` | T13: orvion-70l.88, orvion-8e4.11; T16: orvion-70l.62 |
| APP-05.a | P3 | `docs/d4/a19-records.md:185` | ДП-28: orvion-70l.63 |
| APP-05.b | P3 | `docs/d4/a19-records.md:186` | ДП-28: orvion-70l.63 |
| UX-01 | P3 | `docs/d4/a19-records.md:187` | T12: orvion-70l.69; T12+простой: orvion-70l.69; T12+расписание: orvion-70l.69; ДП-35: orvion-6yc.42, orvion-70l.89 |
| UX-02 | P3 | `docs/d4/a19-records.md:188` | T09: orvion-70l.7, orvion-70l.37; T09+GPU: orvion-70l.7, orvion-70l.37; T12: orvion-70l.69; T12+стоп: orvion-70l.69; T12+расписание: orvion-70l.69 |
| UX-03 | P2 | `docs/d4/a19-records.md:189` | T05: orvion-6yc.20; T12: orvion-70l.69; T12+кошелёк: orvion-6yc.41, orvion-70l.69; ДП-35: orvion-6yc.42, orvion-70l.89 |
| UX-04 | P3 | `docs/d4/a19-records.md:190` | ДП-31: orvion-70l.67 |
| UX-05 | P3 | `docs/d4/a19-records.md:191` | T13: orvion-70l.88, orvion-8e4.11; T16: orvion-70l.62; ДП-33: orvion-70l.66 |
| RPC-01 | P2 | `docs/d4/a19-records.md:192` | T13: orvion-70l.88, orvion-8e4.11; ДП-33: orvion-70l.66 |
| RPC-02 | P2 | `docs/d4/a19-records.md:193` | T16: orvion-70l.62; ДП-32: orvion-70l.66 |
| ERR-01 | P1 | `docs/d4/a19-records.md:194` | T02: orvion-kls.30, orvion-kls.31, orvion-x09.42; T02+маршрут: orvion-x09.46; T03: orvion-x09.51 |
| ERR-02 | P2 | `docs/d4/a19-records.md:195` | T09: orvion-70l.7, orvion-70l.37; T09+лимит: orvion-6yc.37 |
| ERR-03 | P2 | `docs/d4/a19-records.md:196` | T05: orvion-6yc.20; T05+отказ: orvion-6yc.20; T08: orvion-6yc.38 |
| GOV-01 | P3 | `docs/d4/a19-records.md:202` | orvion-70l.53 |
| GOV-02 | P3 | `docs/d4/a19-records.md:203` | T11: orvion-70l.53, orvion-70l.79, orvion-70l.86; T11+состав: orvion-70l.52 |
| GOV-03 | P3 | `docs/d4/a19-records.md:204` | T11: orvion-70l.53, orvion-70l.79, orvion-70l.86; T11+класс: orvion-70l.52 |
| GOV-04 | P4 | `docs/d4/a19-records.md:205` | orvion-8e4.12, orvion-z9b |
| GOV-05 | P3 | `docs/d4/a19-records.md:206` | orvion-70l.87 |
| GOV-06 | P3 | `docs/d4/a19-records.md:207` | orvion-70l.21, orvion-70l.83 |
| GOV-07 | P3 | `docs/d4/a19-records.md:208` | orvion-70l.88 |
| GOV-08 | P3 | `docs/d4/a19-records.md:209` | orvion-70l.88 |
| PERF-01 | P3 | `docs/d4/a19-records.md:215` | Матрица нагрузки P3: orvion-6yc.44, orvion-70l.90 |
| PERF-02 | P3 | `docs/d4/a19-records.md:216` | orvion-70l.90 |
| PERF-03 | P1 | `docs/d4/a19-records.md:217` | orvion-x09.75 |
| PERF-04 | P3 | `docs/d4/a19-records.md:218` | Матрица нагрузки P3: orvion-6yc.44, orvion-70l.90 |
| PERF-05 | P3 | `docs/d4/a19-records.md:219` | Матрица нагрузки P3: orvion-6yc.44, orvion-70l.90 |
| PERF-06 | P1 | `docs/d4/a19-records.md:220` | Матрица нагрузки P1: orvion-x09.72, orvion-x09.73 |
| PERF-07 | P1 | `docs/d4/a19-records.md:221` | orvion-x09.75, orvion-70l.90 |
| PERF-08 | P3 | `docs/d4/a19-records.md:222` | orvion-70l.90 |
| GATE-01 | P1 | `docs/d4/a19-records.md:223` | orvion-x09.10, orvion-x09.76, orvion-8e4.14 |
| GATE-02 | P2 | `docs/d4/a19-records.md:224` | orvion-6yc.6, orvion-8e4.14 |
| GATE-03 | P3 | `docs/d4/a19-records.md:225` | orvion-70l.2, orvion-70l.4, orvion-8e4.14 |
| GATE-04 | P3 | `docs/d4/a19-records.md:226` | orvion-70l.14, orvion-8e4.14 |
| GATE-05 | P4 | `docs/d4/a19-records.md:227` | orvion-8e4.12, orvion-bjq |
| GATE-06 | P4 | `docs/d4/a19-records.md:228` | orvion-8e4.8, orvion-b0m |
| GATE-07 | P4 | `docs/d4/a19-records.md:229` | orvion-8e4.13 |
| STOP-01 | P4 | `docs/d4/a19-records.md:230` | orvion-8e4.14, orvion-bjq |
| REF-01 | P1 | `docs/d4/a19-records.md:236` | orvion-x09.75 |
| DEV-01 | P0 | `docs/d4/a19-records.md:237` | orvion-kls.46 |
| DEV-02 | P0 | `docs/d4/a19-records.md:238` | orvion-kls.47 |
| DEV-03 | P0 | `docs/d4/a19-records.md:239` | T02: orvion-kls.30, orvion-kls.31, orvion-x09.42; 1 000 seed: orvion-kls.35 |
| DEV-04 | P0 | `docs/d4/a19-records.md:240` | T02: orvion-kls.30, orvion-kls.31, orvion-x09.42; Матрица остановок: orvion-kls.31 |
| DEV-05 | P0 | `docs/d4/a19-records.md:241` | T02: orvion-kls.30, orvion-kls.31, orvion-x09.42; Проверки после события: orvion-kls.23; Минимальная трасса: orvion-kls.26 |
| DEV-06 | P0 | `docs/d4/a19-records.md:242` | Отчёт CI: orvion-kls.32 |
| DEV-07 | P0 | `docs/d4/a19-records.md:243` | orvion-kls.47 |
| DEV-08 | P0 | `docs/d4/a19-records.md:244` | 1 000 seed: orvion-kls.35 |
| DEV-09 | P0 | `docs/d4/a19-records.md:245` | orvion-kls.46 |
| DEV-10 | P0 | `docs/d4/a19-records.md:246` | orvion-kls.47 |
| DEV-11 | P0 | `docs/d4/a19-records.md:247` | orvion-kls.46 |
