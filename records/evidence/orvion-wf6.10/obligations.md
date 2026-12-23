# Обязательства между контрактами Orvion

Таблица сверки [orvion-wf6.10](../../reports/2026-12-22-orvion-wf6.10.md). Автор — агент сверки D3, читатель — рецензент D5.

Номера строк в графах «Правило» относятся к commit 62fc354, до правок сверки. Графа «Было» — вердикт на этом commit, «Стало» — после правок.

- **MATCH** — обе стороны говорят одно.
- **OPEN** — ответа ещё нет, но названы роль, срок, проверка и запрет продолжать без ответа. Если строка требования своей проверки не называет, действует [общая](../../../docs/d3/README.md#consistency).
- **OPEN-INCOMPLETE** — чего-то из этих четырёх не было.
- **STALE** — правило было, но текст описывал прежнюю редакцию соседа.
- **CONFLICT** — правила сторон были несовместимы.

Номер правки — это номер находки из той же части. Одна правка может закрывать несколько строк. Пары, которые проверили две части, стоят в обеих.

## Итог

| Часть: кто даёт | Строк | CONFLICT было | STALE было | OPEN-INCOMPLETE было | MATCH стало | OPEN стало |
|---|---:|---:|---:|---:|---:|---:|
| A11 | 85 | 7 | 13 | 10 | 48 | 37 |
| A10, A13, A14 | 83 | 7 | 11 | 11 | 59 | 24 |
| A07, A08, A09 | 106 | 7 | 2 | 11 | 90 | 16 |
| A15, A16, A17 и термины | 88 | 13 | 3 | 13 | 79 | 9 |
| A06, A12, A18, A19, A20 и владелец | 99 | 17 | 17 | 14 | 53 | 46 |
| Всего | 461 | 51 | 46 | 59 | 329 | 132 |

## A11

| Даёт | Нужно | Что | Правило у дающего | Правило у получателя | Было | Стало | Правка |
|---|---|---|---|---|---|---|---|
| A11 | A14, A15 | Отметки «закрыто» и «заказ закончен» в корне | d2/records.md#root:192-199, список закрыт, отметок нет | d3/a14-economy.md#close-right:314; d3/a15-market.md#close:341-342 | CONFLICT | MATCH | И1 |
| A11 | A15 | Назначения и сроки единиц сверяет корень состояния | d2/records.md#root:192-199, состояния единицы нет | d3/a15-market.md#clock:63 | CONFLICT | MATCH | И1 |
| A11 | A09 | Сжигание в снимке переносимого диапазона | d2/a11-data.md#retention:182; d2/records.md#snapshot:342 | d3/a09-shards.md#steps:280; d3/a09-examples.md:287 | CONFLICT | MATCH | И2 |
| A11 | A17 | Состав курсора | d2/records.md#message:108, «позиция, номер» | d3/a17-clients.md#cursor:959, четыре части | CONFLICT | MATCH | И3 |
| A11 | A17 | Входит ли версия обмена в сравнение повтора | d2/records.md#message:111; d3/a10-ledger.md#ids:190, сравнивают нормализованное действие | d3/a17-clients.md#envelope:755, `rpc_v` входит | CONFLICT | MATCH | И4 |
| A11 | A09, A10, A17 | STALE_MAP при старой карте и прежнем владельце | d2/records.md#answers:144, только «владеет другой» | d3/a10-ledger.md#intake:241; d3/a09-shards.md#route:77; d3/a17-clients.md#codes:877 | CONFLICT | MATCH | И5 |
| A11 | A15 | Чем проверяют суточный снимок состояния | d2/records.md#root:205 и #snapshot:339, занятое лежит только в `open_ref`; d2/a11-data.md#a11-4:154 | d3/a15-market.md#internal:459, 506, 510 | CONFLICT | MATCH | И6 |
| A11 | A09 | Все случаи «перегрузки» | d2/records.md#answers:143, два случая | d3/a09-shards.md#route:71, 73, ещё новая карта у отправителя и диапазон до открытия | STALE | MATCH | И7 |
| A11 | A09, A17 | В чём измеряют срок T и границу W | d2/records.md#intent:71 и #state:178, высота D | d3/a09-shards.md#scale:89 и #windows:107-108; d3/a17-clients.md#client-window:805 | STALE | MATCH | И8 |
| A11 | A14 | NOT_READY у вывода залога и CLOSE | d2/records.md#reasons:280, только единица заказа | d3/a14-economy.md#stake:273 и #close-right:312 | STALE | MATCH | И9 |
| A11 | A15 | Плата за запись меняет остатки без X | d2/records.md#state:167, 169 | d3/a15-market.md#records-fee:123 | STALE | MATCH | И10 |
| A11 | A13, A14, A15, A16 | Виды намерений кроме перевода и заказа M2 | d2/records.md#intent:67, срока нет | d3/a13-contracts.md#call:99; d3/a14-economy.md#day-report:197, #stake:261, #close-right:312; d3/a16-cloud.md#app:55 | STALE | MATCH | И11 |
| A11 | A14 | Кто задаёт профиль больше M1 | d2/records.md#profile:36, «A10 и A19» | d3/a14-economy.md#g1:23 | STALE | MATCH | И12 |
| A11 | A17 | Срок окна клиента | d2/a11-data.md#retention:177, 183, «задаёт A17» | d3/a17-clients.md#client-window:802 задал 86400, но #next:1088 просит этот срок у A11 | STALE | MATCH | И13 |
| A11 | A17 | Срок событий подписки и ключа ревизии | d2/a11-data.md#retention:183, всё до конца окна клиента | d3/a17-clients.md#w1:30, 604800 с; #register:787, пока есть приложение | STALE | MATCH | И13 |
| A11 | A17 | Публичные коды, `state.get`, вопрос о `replay_key` | d2/records.md#answers:131, 147, ещё «задаёт A17» | d3/a17-clients.md#codes:870, #missing:855-866 | STALE | MATCH | И14 |
| A11 | A14, A17 | Ключ закрытого права | d2/records.md#state:174, «нет записи — свободен» | d3/a14-economy.md#close-right:314; d3/a17-clients.md#client-window:804 | STALE | MATCH | И15 |
| A11 | A13 | Код и расход в отказе вызова | d2/records.md#reasons:284, уже есть | d3/a13-contracts.md#next:485, ещё просит | STALE | MATCH | И16 |
| A11 | A15 | Возврат называет `job_id` | d2/records.md#answers:148, уже есть | d3/a15-market.md#next:767, ещё просит | STALE | MATCH | И17 |
| A11 | A08 | Поля голоса в образце K6 | d2/compatibility.md:107, нет назначения и версии правил | d3/a08-consensus.md#messages:120 | STALE | MATCH | И18 |
| A11 | A08 | Записи реестра и передачи: валидатор, план, закрытие, готовность, передача, заморозка, отмена, восстановление | нет | d3/a08-consensus.md#registry:319, #handover:345-350, #plan-rules:386-389, #recovery:502; в #next:551 их нет | OPEN-INCOMPLETE | OPEN | И19 |
| A11 | A09 | Записи реестра: план, новая карта, отмена, проверка копий, запись без плана | нет | d3/a09-shards.md#steps:270, 275, #cancel:379, #old-data:430, #policy:204; в #next:479 их нет | OPEN-INCOMPLETE | OPEN | И19 |
| A11 | A14 | Запрос вывода, нарушение, состояние залога и часы ответственности | нет | d3/a14-economy.md#stake:270, 282, 285, #violation:296-297; в #next:526 их нет | OPEN-INCOMPLETE | OPEN | И19 |
| A11 | A14 | Журнал запуска: три числа, возражение, заявка залога, подтверждение синхронизации | нет | d3/a14-economy.md#rules-pack:54-60, #accept:105, #first-stake:121-122; в #next:526 их нет | OPEN-INCOMPLETE | OPEN | И19 |
| A11 | A15 | Отметка о выдаче, новое право возврата, список внутренней работы | нет | d3/a15-market.md#records-fee:135, #card:85, #internal:508; в #next:767 их нет | OPEN-INCOMPLETE | OPEN | И19 |
| A11 | A16 | Предложение, ключ аренды, замена и отказ провайдера, решение владельца о точке, подпись удаления, «мало денег», доверенный ключ | нет | d3/a16-cloud.md#offers:185-186, #secrets:290, #replace:286, #writer-table:353-361, #end:391-395, #rights:128; в #next:615 их нет | OPEN-INCOMPLETE | OPEN | И19 |
| A11 | A16 | Остаток «связано по приложению» и хвост H в состоянии и корне | нет, d2/records.md#state:165-171, #root:194 | d3/a16-cloud.md#money:134-137; #next:614 просит только A10 | OPEN-INCOMPLETE | OPEN | И19 |
| A11 | A17 | Формат ответа, курсора, событий и виды `state.get` | частично: d2/records.md#answers:131-145 | d3/a17-clients.md#next:1088 | OPEN-INCOMPLETE | OPEN | И19 |
| A11 | A17 | Доказательство границы W, свободного и занятого `replay_key`, полноты их списка | нет, d2/records.md#root:205-206 исключает их из корня | d3/a17-clients.md#next:1088, #send:655 | OPEN-INCOMPLETE | OPEN | И19 |
| A11 | A17 | Поле, из-за которого дан FEE_LIMIT | нет, d2/records.md#kinds:243 | d3/a17-clients.md#codes:879 | OPEN-INCOMPLETE | OPEN | И19 |
| A11 | A07 | Точные байты сообщений, приветствия, точки и записи адреса | d2/a11-data.md#a11-3:141-142 | d3/a07-network.md#next:473; роль — d1/gaps.md#f17:119 | OPEN | OPEN | — |
| A11 | A08 | Хеш журнала и полного снимка в блоке | нет | d3/a08-consensus.md#next:551 | OPEN | OPEN | — |
| A11 | A08 | Точные байты голоса и сертификата | d2/compatibility.md:103-120, только образец K6 | d3/a08-consensus.md#next:551 | OPEN | OPEN | — |
| A11 | A08 | Сжатие журнала голосов | d2/a11-data.md#retention:184, срок без формата | d3/a08-consensus.md#next:551 | OPEN | OPEN | — |
| A11 | A09 | Записи «приём закрыт», граница, открытие, доказательство отмены | нет | d3/a09-shards.md#next:479 | OPEN | OPEN | — |
| A11 | A09 | Итоги окна | нет | d3/a09-shards.md#next:479 | OPEN | OPEN | — |
| A11 | A09 | Байты позиции ключа | d2/records.md#state:159-161, три части названы | d3/a09-shards.md#next:479 | OPEN | OPEN | — |
| A11 | A09 | `op_id` с позицией `source` впереди | d2/records.md#intent:77, частей нет | d3/a09-shards.md#next:479, #decider:51 | OPEN | OPEN | — |
| A11 | A09 | Сдвиг шкалы в снимке. Он бывает отрицательным, а «номер» A11 — без знака | нет | d3/a09-shards.md#next:479, #scale:94 | OPEN | OPEN | — |
| A11 | A09 | Таблица W в снимке | d2/records.md#snapshot:341, одно число | d3/a09-shards.md#next:479, #windows:108 | OPEN | OPEN | — |
| A11 | A13 | Байты намерения CALL, ключа, значения и ABI, доказательство вне входа | нет | d3/a13-contracts.md#next:485 | OPEN | OPEN | — |
| A11 | A13 | «Подготовка» вызова: значения, события, результат, занятые ключи | d2/records.md#kinds:245, только деньги | d3/a13-contracts.md#next:485 | OPEN | OPEN | — |
| A11 | A13 | Запись «версия раздела» с сертификатом реестра | d2/records.md#root:199, только ключ корня | d3/a13-contracts.md#next:485 | OPEN | OPEN | — |
| A11 | A14 | Числа до 10¹⁸ − 1 | d2/records.md#profile:30, предел M1 | d3/a14-economy.md#next:526 | OPEN | OPEN | — |
| A11 | A14 | Записи: таблица цен, итог суток, закрытие суток, изъятый залог, CLOSE | нет | d3/a14-economy.md#next:526 | OPEN | OPEN | — |
| A11 | A14 | Списание при ABORT в итоге и применении | d2/records.md#kinds:249-250, суммы нет. #state:169 на неё ссылается | d3/a14-economy.md#next:526, #charge:381 | OPEN | OPEN | — |
| A11 | A14 | Два счётчика комиссии, сбор с двумя суммами | d2/records.md#fee:266, сказано «хранят отдельно», полей нет | d3/a14-economy.md#next:526 | OPEN | OPEN | — |
| A11 | A14 | Переход `fee_limit` − f из залога в «свободно» | нет | d3/a14-economy.md#next:526 | OPEN | OPEN | — |
| A11 | A14 | Один сертификат на высоту и ссылки на него | нет | d3/a14-economy.md#next:526 | OPEN | OPEN | — |
| A11 | A14 | Запуск: байты входа единицы, квитанции, цены входа, выборки | нет | d3/a14-economy.md#next:526 | OPEN | OPEN | — |
| A11 | A15 | Виды: резерв, расчёт, плата за проверку, возврат | d2/records.md#intent:67, названы без меток | d3/a15-market.md#next:767 | OPEN | OPEN | — |
| A11 | A15 | Записи заказа, спора, апелляции, запрета, отметок и истории | нет | d3/a15-market.md#next:767 | OPEN | OPEN | — |
| A11 | A15 | Поля состояния заказа. b₀, Z и W в привязке | d2/records.md#fee:259-262, их нет | d3/a15-market.md#next:767, #card:88 | OPEN | OPEN | — |
| A11 | A15 | Семь кодов и причины отбора | d2/records.md#reasons:273-284, нет | d3/a15-market.md#next:767 | OPEN | OPEN | — |
| A11 | A16 | Байты применения, аренды, сигнала, записей тома, секрета, закрытия, имени, записи сервиса | нет | d3/a16-cloud.md#next:615 | OPEN | OPEN | — |
| A11 | A16 | Семь кодов и причины резолвера | нет | d3/a16-cloud.md#next:615 | OPEN | OPEN | — |
| A11 | A17 | Полнота списка `open_jobs` | нет | d3/a17-clients.md#next:1088, #demand:519. Проверка — T05 | OPEN | OPEN | — |
| A11 | A10 | Виды записей D, A и B | d2/records.md#kinds:239-251 | d3/a10-ledger.md#next:497, #decider:262-274, #participant:287-294 | MATCH | MATCH | — |
| A11 | A10 | Ответы на подачу и статус, кроме C6 | d2/records.md#answers:124-125 | d3/a10-ledger.md#intake:236-253 | MATCH | MATCH | — |
| A11 | A10 | «X применили все» с высотой D | d2/records.md#answers:129, 142 | d3/a10-ledger.md#forget-exchange:361 | MATCH | MATCH | — |
| A11 | A10 | Комиссия 14, 11, 5, 6, 3 | d2/records.md#fee:264-266 | d3/a10-ledger.md#fee:168-171 | MATCH | MATCH | — |
| A11 | A10 | Восемь причин отказа перевода и расчёта | d2/records.md#reasons:277-283 | d3/a10-ledger.md#limits:75-82 | MATCH | MATCH | — |
| A11 | A10 | Состав корня для профилей M1–M3 | d2/records.md#root:192-207 | d3/a10-ledger.md#reference:420-421 | MATCH | MATCH | — |
| A11 | A10 | Условия сокращения и вечные ключи | d2/a11-data.md#retention:177-182 | d3/a10-ledger.md#forget:338-347 | MATCH | MATCH | — |
| A11 | A10 | Предел M1 — 999 999 999 999 | d2/records.md#profile:30 | d3/a10-ledger.md#numbers:29 | MATCH | MATCH | — |
| A11 | A07 | Повтор каждого обмена и «перегрузка» без записи | d2/records.md#answers:126-130, 143 | d3/a07-network.md#messages:301-310, #classes:288 | MATCH | MATCH | — |
| A11 | A07 | Начальное доверие при долгом отсутствии | d2/a11-data.md#a11-4:162 | d3/a07-network.md#checkpoint | MATCH | MATCH | — |
| A11 | A08 | Граница принятия для записей голоса | d2/a11-data.md#durable:79-80 | d3/a08-consensus.md#vote-log:162 | MATCH | MATCH | — |
| A11 | A08 | Срок журнала голосов | d2/a11-data.md#retention:184 | d3/a08-consensus.md#vote-log:184 | MATCH | MATCH | — |
| A11 | A08 | Поля сертификата высоты в K6 | d2/compatibility.md:109 | d3/a08-consensus.md#certificate:150 | MATCH | MATCH | — |
| A11 | A08 | Все открытые X, запреты повтора и W в снимке | d2/records.md#snapshot:339-341 | d3/a08-consensus.md#handover:345, #open-x:428 | MATCH | MATCH | — |
| A11 | A09 | Снимок переносит ключи, входы и X с T > W | d2/records.md#snapshot:339-340 | d3/a09-shards.md#steps:279 | MATCH | MATCH | — |
| A11 | A09 | «Перегрузка» в закрытом диапазоне внесена в словарь | d2/records.md#answers:143 | d3/a09-shards.md#choices:460 | MATCH | MATCH | — |
| A11 | A09 | Карта: один владелец, без пробелов и перекрытий | d2/records.md#snapshot:327-330 | d3/a09-shards.md#map:41-45 | MATCH | MATCH | — |
| A11 | A13 | Четыре версии вызова | d2/records.md#profile:47-50 | d3/a13-contracts.md#versions:29-36 | MATCH | MATCH | — |
| A11 | A13 | Пять причин вызова и CONFLICT у ключа | d2/records.md#reasons:284 | d3/a13-contracts.md#checks:151-157 | MATCH | MATCH | — |
| A11 | A13 | Ключи раздела и его версия в корне | d2/records.md#root:198-199 | d3/a13-contracts.md#partition:87 | MATCH | MATCH | — |
| A11 | A14 | База и надбавка в привязке | d2/records.md#fee:261-262 | d3/a14-economy.md#fee:364 | MATCH | MATCH | — |
| A11 | A14 | Запись о закрытии права освобождает ключи | d2/a11-data.md#retention:191 | d3/a14-economy.md#close-right:314, #next:518 | MATCH | MATCH | — |
| A11 | A15 | Запись о прекращении заказа | d2/a11-data.md#retention:181, 191 | d3/a15-market.md#close:342, #next:760 | MATCH | MATCH | — |
| A11 | A15 | Состояния единицы, ключ — заказ и единица | d2/records.md#answers:148, #root:197 | d3/a15-market.md#table:350, #next:760 | MATCH | MATCH | — |
| A11 | A16 | Том отделён от срока журнала сети | d2/a11-data.md#retention:194-195 | d3/a16-cloud.md#next:608 | MATCH | MATCH | — |
| A11 | A17 | Ответы без записи и с записью | d2/records.md#answers:137-145 | d3/a17-clients.md#register:794-795, #codes:872-888 | MATCH | MATCH | — |
| A11 | A17 | Право на статус, одинаковый отказ | d2/a11-data.md#identity:39 | d3/a17-clients.md#methods:823 | MATCH | MATCH | — |
| A11 | A17 | Причины X и вызова в `reason` | d2/records.md#reasons:277-284 | d3/a17-clients.md#codes:899-907 | MATCH | MATCH | — |

## A10, A13, A14

| Даёт | Нужно | Что | Правило у дающего | Правило у получателя | Было | Стало | Правка |
|---|---|---|---|---|---|---|---|
| A10 | A15 | Доля единицы в условии возврата | A10#settle:465 | A15#next:765 | STALE | MATCH | П8 |
| A10 | A15 | Плата за записи из «связано по заказу» без X | A10#settle:465 | A15#records-fee:123 | STALE | MATCH | П8, П9 |
| A10 | A15 | REFUNDED после срока обращения | A10#settle:465 | A15#pay:319 | STALE | MATCH | П8 |
| A10 | A15 | Сумма расчёта m = p − max(0, f − φ) | нет: A10#settle:451 пишет «Цена → исполнителю» | A15#pay:315 | OPEN | OPEN | — |
| A10 | A15 | Проверка φ, c₁ и c₂ до привязки, ответ FEE_LIMIT | нет: A10#intake:246 знает только f > `fee_limit` | A15#card:88 | OPEN | OPEN | — |
| A10 | A15 | b₀, Z и W в привязке | нет | A15#card:88 | OPEN | OPEN | — |
| A10 | A15 | Меньшая p у неполного трафика | нет | A15#traffic:496 | OPEN | OPEN | — |
| A10 | A15 | Одна X за долги проверяющим, решающим и хранителям | нет: в A10#settle:450 только резерв, расчёт и возврат | A15#pay:321 | OPEN-INCOMPLETE | OPEN | П8 |
| A10 | A15 | Взнос апелляции: отдельный остаток реестра, выплаты, возврат | нет | A15#appeal:620 | OPEN-INCOMPLETE | OPEN | П8 |
| A10 | A15, A14 | X, которую открывает сам комитет: без R и без разрешения | нет: A10#intake:243 отказывает X без разрешения | A15#pay:314, A14#day-report:197 | OPEN-INCOMPLETE | MATCH | П8, П10 |
| A10, A15 | A17 | CLASS_CLOSED — отказ до привязки без записи | нет: в A10#intake:236 такой строки нет. A15#verifiers:544 о записи молчит | A17#register:794, A17#next:1092 | OPEN-INCOMPLETE | MATCH | П8, П11 |
| A10 | A15 | Причина отказа, если возврат больше свободной части | A10#limits:79, A10#limits:84 | A15#money:113 | CONFLICT | MATCH | К4 |
| A10 | A16 | Остаток «связано по приложению» | нет | A16#next:614 | OPEN | OPEN | — |
| A10 | A16 | Хвост H внутри этого остатка | нет | A16#money:137 | OPEN | OPEN | — |
| A10 | A16 | Расчёт за аренду и копию, ключ оплаты | нет: A10#amount:62 знает единицу заказа и приватный выход | A16#money:148 | OPEN | OPEN | — |
| A10 | A16 | Возврат только из свободной части приложения | нет | A16#money:149 | OPEN | OPEN | — |
| A10 | A16 | Плата за сигналы и записи из остатка приложения без X. Виды «резерв приложения» и пополнение | нет: A10#settle:465 говорит только о заказе | A16#money:145, A16#app:55 | OPEN-INCOMPLETE | OPEN | П12 |
| A10 | A17 | Замена вправе менять получателя и сумму | A10#ids:199: названы только лимит и срок | A17#replace:706 | OPEN-INCOMPLETE | MATCH | П13, П14 |
| A10 | A17 | `source` и `recipient` — одно право | нет | A17#next:1084 | OPEN | OPEN | — |
| A10 | A17 | Когда для отправителя применён ABORT и чем кончается операция | A10#sender:325, A10#sender:327 | A17#applied:662, A17#send-table:696 | CONFLICT | MATCH | К2 |
| A10 | A17 | EXPIRED и «X не привязана» с высоты больше T у принятой X | A10#sender:320, A10#sender:322 | A17#send-table:681, A17#send-table:685 | CONFLICT | MATCH | К3 |
| A10 | A17 | Предел срока T | нет: A10#limits:74 срок не ограничивает | A17#client-window:806, A17#next:1084 | OPEN | OPEN | — |
| A10 | A17 | Вопрос к A о `replay_key` и три ответа | A10#forget-exchange:364 | A17#client-window:803 | MATCH | MATCH | — |
| A10 | A17 | Какие ответы D записывает | A10#intake:239 | A17#register:794 | MATCH | MATCH | — |
| A17 | A10 | Место R и S, окно, коды, «вне окна», прежний срез | A17#register:780, A17#client-window:802, A17#codes:895, A17#missing:858 | A10#next:504 | MATCH | MATCH | — |
| A10 | A07 | Повтор и перестановка, COMMIT без подготовки, «вне окна» | A10#participant:291, A10#forget:352 | A07#messages:330 | MATCH | MATCH | — |
| A10 | A09 | Подъём W, порядок приёма, замкнутый срез | A10#forget:344, A10#intake:233, A10#slice:150 | A09#windows:111, A09#route:67, A09#slice:117 | MATCH | MATCH | — |
| A13 | A10 | Доступы, отказ ACCESS, комиссия по объявленному пределу | A13#access:123, A13#call:111 | A10#next:501 | MATCH | MATCH | — |
| A13 | A09 | Единица, предел блока, порядок разделов, деление единиц | A13#meter:166, A13#e1:206, A13#next:480 | A09#next:481 | MATCH | MATCH | — |
| A13 | A15 | Правила ставки: `source` создателя, наибольшая цена, H₁ и H₂ | A13#bid:347 | A15#sealed:217 | MATCH | MATCH | — |
| A13 | A15 | Когда применяют правило победителя | A13#winner:382 | A15#sealed:224 | MATCH | MATCH | — |
| A15 | A13 | Залог, объявление, канал, доказательство, закрытый приём | A15#sealed:217, A15#sealed:231 | A13#next:488 | MATCH | MATCH | — |
| A15 | A13 | Как победитель доказывает себя | A15#sealed:225 | A13#winner:384 | STALE | MATCH | П15 |
| A13 | A17 | Причины VERSION, RESOURCE, ACCESS, PROGRAM, PROOF_INVALID, срок раскрытия, добавка | A13#checks:151, A13#bid:377 | A17#codes:907, A17#consent:629, A17#wallet-store:570 | MATCH | MATCH | — |
| A13 | A17 | Причина CONFLICT у вызова: занят объявленный ключ | A13#checks:152 | A17#codes:901 | CONFLICT | MATCH | К7 |
| A17 | A13 | Экран согласия на внешнего исполнителя | нет: A17#consent:621 говорит только о подписи операции | A13#next:489, A13#consent:310 | OPEN-INCOMPLETE | OPEN | П16 |
| A14 | A13 | Кто и за сколько публикует контракт | A14#place:335 | A13#upgrade:437 | STALE | MATCH | П17 |
| A14 | A13 | Цена единицы и байта, плата по расходу q, публикация, новый раздел, занятие ключей | A14#place:332, A14#charge:376, A14#unpaid:399 | A13#next:487 | MATCH | MATCH | — |
| A13 | A14 | Место вызова по пределу. A отказал — запроса к B нет | A13#call:114 | A14#unpaid:399 | MATCH | MATCH | — |
| A14 | A07 | Срок ответственности и порядок классов в К2 и К3 | A14#stake:270, A14#queue:425 | A07#next:466 | MATCH | MATCH | — |
| A14 | A08 | Минимум и вывод залога, срок, наказание, genesis, убыток ветки | A14#stake:263, A14#violation:296, A14#first-stake:129, A14#rejected-branch:306 | A08#next:553 | MATCH | MATCH | — |
| A14 | A08 | Плата, если в одном комитете отказал B | A14#charge:375, A14#place:333 | A08#local:441 | CONFLICT | MATCH | К5 |
| A14 | A09 | Цена заполнения, оплата нового комитета | A14#attack:403, A14#next:517 | A09#next:482 | MATCH | MATCH | — |
| A14 | A09 | Итог и сбор перед роспуском, служебные права вне карты | A14#day-report:200, A14#service:186 | A09#open:349, A09#map:42 | MATCH | MATCH | — |
| A14 | A10 | Тариф, плата при ABORT, распределение, залог | A14#fee:360, A14#charge:373, A14#purses:239, A14#stake:261 | A10#next:502 | MATCH | MATCH | — |
| A14 | A15 | Куда уходит залог закрытой ставки | нет | A15#next:769 | OPEN | OPEN | — |
| A14 | A15 | Плата за записи заказа делится как база | нет: A14#charge:384 делит только базу X | A15#next:769 | OPEN | OPEN | — |
| A14 | A15 | Право «залог проверяющего»: частичная заморозка, вывод через 21 сутки после запроса | нет: A14#service:184 знает валидатора и исполнителя, A14#stake:273 — вывод после часов | A15#verifiers:532 | OPEN | OPEN | — |
| A14 | A15 | Разморозка этой части по итогу апелляции | нет: по A14#violation:302 изъятое нельзя тратить до решения P4 | A15#appeal:621 | OPEN-INCOMPLETE | OPEN | П18 |
| A14 | A15 | Остаток взносов апелляции в равенстве сумм | нет: A14#check:451 | A15#next:769 | OPEN-INCOMPLETE | OPEN | П18 |
| A14 | A15 | Потолок награды π | нет, A14#purses:249 называет выбор открытым | A15#internal:513 | OPEN | OPEN | — |
| A14 | A15 | C — баллы всего списка | нет, A14#purses:249 называет выбор открытым | A15#internal:512 | OPEN | OPEN | — |
| A14 | A15 | Полный список встречных требований | A14#next:528 | A15#next:769 | STALE | MATCH | П19 |
| A15 | A14 | Кто платит за расчёт, перечень работ, цена новой регистрации | A15#pay:313, A15#internal:508, A15#cheating:588 | A14#next:528 | MATCH | MATCH | — |
| A14 | A16 | Цена имени и куда она уходит | нет | A16#next:617 | OPEN | OPEN | — |
| A14 | A16 | Хватает ли φ в 10 b₀ на аренду | нет | A16#next:617 | OPEN-INCOMPLETE | OPEN | П20 |
| A14 | A17 | Показ базы, надбавки, лимита, платы при ABORT, доход разными строками | A14#fee:365, A14#charge:382 | A17#consent:621, A17#balances:615 | MATCH | MATCH | — |
| A14 | A17 | Предел записей статуса | A14#unpaid:398: общий предел 1/10 байтов | A17#next:1091 | OPEN | OPEN | — |
| A14 | A17 | Ответ «право закрыто» на вопрос о `replay_key` | нет: A14#close-right:314 говорит только об отметке | A17#client-window:804 | OPEN-INCOMPLETE | MATCH | П21 |
| A10 | A14, A15, A16 | Сумма m = 0 у операций без перевода | A10#limits:74 | A14#unpaid:394, A15#records-fee:127, A16#names:432 | CONFLICT | MATCH | К1 |
| A14 | A10 | NOT_READY у вывода залога и CLOSE в порядке проверок | A14#stake:273, A14#close-right:312 | A10#limits:78 | STALE | MATCH | П2 |
| A14 | A17 | Что клиент пишет при NOT_READY | A14#stake:273, A14#close-right:312 | A17#codes:903 | CONFLICT | MATCH | К6 |
| A14 | A10 | Равенство сумм в сети: изъятое и кошельки реестра | A14#check:451 | A10#check:107 | STALE | MATCH | П9 |
| A16 | A14 | «Связано» в равенстве сумм без «связано по приложению» | A16#money:134 | A14#check:453 | STALE | MATCH | П22 |
| A14 | A15 | Источник денег внутренней работы | A14#purses:246 | A15#records-fee:141 | STALE | MATCH | П23 |
| A15 | A14 | Проверяющий и решающий в потоках по ролям | A15#who-pays:659 | A14#flows:433 | STALE | MATCH | П24 |
| A14 | A15 | b₀ = 10 при цене 170 и n = 500 | A14#place:333 | A15:12, обозначения | MATCH | MATCH | — |
| A14 | A15 | База при ABORT расчёта из φ, затем из p | A14#charge:377 | A15#pay:316 | MATCH | MATCH | — |
| A14 | A15 | Расчёт в очереди как Standard, старение | A14#queue:414 | A15#pay:311 | MATCH | MATCH | — |
| A14 | A15 | Списание малого остатка как базы | A14#close-right:312 | A15#close:340 | MATCH | MATCH | — |
| A14 | A15 | Цена входа заявки и работы | A14#unit:95 | A15#offer:163 | MATCH | MATCH | — |
| A14 | A15, A17 | Последняя записанная таблица цен | A14#price:354 | A15#clock:64, A17#consent:622 | MATCH | MATCH | — |
| A10 | A15 | Срок спора включает последнюю высоту | A10#settle:460 | A15#clock:65 | MATCH | MATCH | — |
| A10 | A15 | Одна оплата единицы, новая X после ABORT, отмена остатка | A10#settle:458 | A15#lists:249, A15#pay:317, A15#close:333 | MATCH | MATCH | — |
| A10 | A15 | До какого времени хранят израсходованный вход | A10#forget:346 | A15#close:342 | MATCH | MATCH | — |
| A10 | A15 | Закрытый заказ не принимает пополнение: RECIPIENT | A10#limits:81 | A15#money:114 | MATCH | MATCH | — |
| A15 | A16 | Плата за записи, комиссия сверх φ, повторы | A15#records-fee:123, A15#pay:315 | A16#money:145, A16#money:148 | MATCH | MATCH | — |
| A10 | A17 | Связано m + f до применения, ожидаемое не в сумме | A10#balances:45, A10#balances:49 | A17#balances:607, A17#balances:611 | MATCH | MATCH | — |
| A14 | A17 | Условия закрытия права | A14#close-right:312 | A17#actions:318 | MATCH | MATCH | — |
| A14 | A17 | Когда вносят и выводят залог | A14#stake:277, A14#stake:282 | A17#actions:335, A17#actions:336 | MATCH | MATCH | — |
| A10 | A14 | Нулевая плата при ABORT только в M3 | A10#fee:166 | A14#charge:386 | MATCH | MATCH | — |
| A10 | A14 | RECIPIENT у служебного и закрытого права, INSUFFICIENT у закрытого | A10#limits:81, A10#limits:79 | A14#service:187, A14#close-right:313 | MATCH | MATCH | — |
| A10 | A13 | Проверки вызова вместо строк RECIPIENT и LIMIT | A10#limits:80 | A13#checks:147 | MATCH | MATCH | — |

## A07, A08, A09

| Даёт | Нужно | Что | Правило у дающего | Правило у получателя | Было | Стало | Правка |
|---|---|---|---|---|---|---|---|
| A07 | A08 | Класс К1 для всех сообщений консенсуса | a07-network.md#classes:278 | a08-consensus.md#messages:120 | MATCH | MATCH | — |
| A07 | A08 | История решённых высот идёт К4 | a07-network.md#classes:281 | a08-consensus.md#leader:144 | MATCH | MATCH | — |
| A07 | A08 | Предел К1 1 МиБ, очередь 64, резерв 16 | a07-network.md#n1:363,367,370 | a08-consensus.md#b1:294,296,308 | MATCH | MATCH | — |
| A07 | A08 | Ветку после противоречия выбирают операторы | a07-network.md#after-conflict:155-160 | a08-consensus.md#recovery:500 | MATCH | MATCH | — |
| A07 | A10 | Подготовка, итог и применение допускают повтор и перестановку | a07-network.md#messages:304-308,329 | a10-ledger.md#next:498 | MATCH | MATCH | — |
| A07 | A10 | Запрос подготовки несёт всю привязку | a07-network.md#messages:304 | a10-ledger.md#next:498 | MATCH | MATCH | — |
| A07 | A10 | «Вне окна» — не свидетельство | a07-network.md#messages:310 | a10-ledger.md#next:498 | MATCH | MATCH | — |
| A07 | A10 | «Все ли применили X?» и ответ D | a07-network.md#messages:309 | a10-ledger.md#next:498 | MATCH | MATCH | — |
| A07 | A09 | Сообщения переноса: итоги окна, «снимок сверен», готовность, сертификаты плана, границы, карты, отмены | нет | a09-shards.md#next:478 | OPEN | OPEN | — |
| A07 | A09 | Повтор до ответа | a07-network.md#receive:352-353 | a09-shards.md#next:478 | MATCH | MATCH | — |
| A07 | A09 | Отчёты валидаторов о нагрузке и записи о проверке копий | нет | a09-shards.md#signals:152, a09-shards.md#old-data:430 | OPEN-INCOMPLETE | OPEN | F01 |
| A07 | A13 | Вызов с доказательством и образ помещаются в К3, запись подготовки — в К2 | a07-network.md#n1:363-364 | a13-contracts.md#e1:213-215 | MATCH | MATCH | — |
| A07 | A14 | Класс приоритета действует внутри К2 и К3 | a07-network.md#classes:286 | a14-economy.md#queue:425 | MATCH | MATCH | — |
| A07 | A14 | Итог суток, ответ «записан», запрос пропущенного итога; доказательство нарушения от любого | нет | a14-economy.md#day-report:195, a14-economy.md#day-table:228-229, a14-economy.md#violation:296-299 | OPEN-INCOMPLETE | OPEN | F01 |
| A07 | A15 | Комитет заказа передаёт реестру историю, решения «неверно» и размер снимков; апелляция | нет | a15-market.md#offer:169, a15-market.md#levels:562, a15-market.md#internal:512, a15-market.md#appeal:619 | OPEN-INCOMPLETE | OPEN | F01 |
| A07 | A16 | Предложения провайдеров, сигналы, ответы хранилищ, объявления шлюзов | нет | a16-cloud.md#offers:185, a16-cloud.md#volume:307, a16-cloud.md#generation:321, a16-cloud.md#gateway:476 | OPEN-INCOMPLETE | OPEN | F01 |
| A07 | A16 | Образ по digest из любого источника | a07-network.md#a07-3:411 | a16-cloud.md#offers:200, a16-cloud.md#next:607 | MATCH | MATCH | — |
| A07 | A16 | Сертификаты шлюза отдельно от сеансов | a07-network.md#external:434 | a16-cloud.md#gateway:471, a16-cloud.md#next:607 | MATCH | MATCH | — |
| A07 | A16 | Префиксы /24 и /48 | a07-network.md#connect:240 | a16-cloud.md#domain:207 | MATCH | MATCH | — |
| A07 | A17 | Класс доставки `events.read` | нет | a17-clients.md#next:1086 | OPEN-INCOMPLETE | OPEN | F02 |
| A07 | A17 | Класс доставки остальных методов (`job.*`, `deploy.*`, `state.get` кроме среза, `proof.get`, `app.logs`) | a07-network.md#classes:280 называет только подачу, статус и срез | a17-clients.md#methods:812-821, a17-clients.md#missing:833-853 | OPEN-INCOMPLETE | OPEN | F01 |
| A07 | A17 | «Перегрузка» не регистрирует R и S, повторяют тот же ключ | a07-network.md#classes:288-289 | a17-clients.md#register:794, a17-clients.md#codes:878 | MATCH | MATCH | — |
| A07 | A17 | Состояния узла, genesis ID и источники точки выбирает владелец | a07-network.md#trust:28, a07-network.md#source:60, a07-network.md#states:93-94 | a17-clients.md#install:365, a17-clients.md#node-check:394 | MATCH | MATCH | — |
| A07 | A17 | Заявление «сеть стоит» от двух источников | a07-network.md#source:61, a07-network.md#messages:312 | a17-clients.md#causes:729 | MATCH | MATCH | — |
| A07 | A17 | Входящий порт не нужен, сборку берут из любой копии | a07-network.md#connect:235, a07-network.md#a07-3:403-405 | a17-clients.md#install:364,369, a17-clients.md#panel:75 | MATCH | MATCH | — |
| A08 | A07 | Проверка точки и цепочки, три ответа | a08-consensus.md#check-point:323-334 | a07-network.md#next:465, a07-network.md#checkpoint:42 | MATCH | MATCH | — |
| A08 | A07 | Время каждой высоты и его ошибка | a08-consensus.md#time:102-113 | a07-network.md#next:465 | MATCH | MATCH | — |
| A08 | A07 | Содержание К1 | a08-consensus.md#messages:118-136 | a07-network.md#next:465 | MATCH | MATCH | — |
| A08 | A07 | Вытеснение К1 по высотам | a08-consensus.md#next:545 | a07-network.md#next:465, a07-network.md#classes:278 | MATCH | MATCH | — |
| A08 | A07 | Продолжение после разобранного противоречия | a08-consensus.md#recovery:492-505 | a07-network.md#next:465 | MATCH | MATCH | — |
| A08 | A07 | Топология и пересылка внутри комитета | a08-consensus.md#next:545, a08-consensus.md#b1:294 | a07-network.md#connect:243 | CONFLICT | MATCH | F03 |
| A08 | A07 | Ключи узлов членов комитета | a08-consensus.md#registry:319 | a07-network.md#next:465, a07-network.md#connect:242 | MATCH | MATCH | — |
| A08 | A07 | Валидатор за ретранслятором | a08-consensus.md#choices:538 | a07-network.md#connect:246 | CONFLICT | MATCH | F04 |
| A08 | A07 | Длина окна доверия | a08-consensus.md#window:338, a08-consensus.md#b1:306 | a07-network.md#next:465, a07-network.md#source:63 | MATCH | MATCH | — |
| A08 | A07 | Размер сертификата при наибольшем составе | a08-consensus.md#certificate:156 | a07-network.md#next:465, a07-network.md#n1:388 | MATCH | MATCH | — |
| A08 | A10 | Передача открытых X без пропусков и второй привязки | a08-consensus.md#open-x:424-431 | a10-ledger.md#next:499 | MATCH | MATCH | — |
| A08 | A10 | Граница голосов и непрерывная шкала высот | a08-consensus.md#open-x:426-427 | a10-ledger.md#next:499, a10-ledger.md#deadline:227 | MATCH | MATCH | — |
| A08 | A10 | Перевод внутри комитета, EXPIRED при h > T | a08-consensus.md#local:438-444 | a10-ledger.md#next:499, a10-ledger.md#intake:245 | MATCH | MATCH | — |
| A08 | A14 | Плата при ABORT, когда обе стороны ведёт один комитет | a08-consensus.md#local:441 | a14-economy.md#place:333-334, a14-economy.md#charge:375-377 | CONFLICT | MATCH | F05 |
| A08 | A09, A13, A14, A15 | Полный список условий верного блока | a08-consensus.md#block:86-93 | a09#signals:168, a13#e1:219, a14#day-table:230-232, a14#unpaid:398, a14#price:354, a15#pay:314 | CONFLICT | MATCH | F06 |
| A08 | A09 | Вид плана среди данных назначения | a08-consensus.md#plan-rules:391, a08-consensus.md#admission:457 | a09-shards.md#snapshot-height:302 | CONFLICT | MATCH | F07 |
| A08 | A09 | Начало первой эпохи и первая высота нового комитета | a08-consensus.md#plan-rules:386, a08-consensus.md#leader:141 | a09-shards.md#policy:183,197, a09-shards.md#steps:270, a09-shards.md#epoch-order:399 | CONFLICT | MATCH | F08 |
| A08 | A09 | Нет безопасного состава — новый комитет не создают | a08-consensus.md#admission:460 | a09-shards.md#policy:197 | MATCH | MATCH | — |
| A08 | A09 | Перенос и смена состава не идут вместе, заморозка реестра | a08-consensus.md#handover:341-375, a08-consensus.md#registry-handover:397 | a09-shards.md#epoch-order:393-400 | MATCH | MATCH | — |
| A08 | A09 | Отдельные назначения подписи | a08-consensus.md#messages:121 | a09-shards.md#snapshot-height:302 | MATCH | MATCH | — |
| A08 | A09 | Время высоты для окон, залог распущенного комитета | a08-consensus.md#time:102, a08-consensus.md#window:338-339 | a09-shards.md#signals:167, a09-shards.md#old-data:434 | MATCH | MATCH | — |
| A08 | A13 | Версия правил стоит в блоке | a08-consensus.md#block:84 | a13-contracts.md#versions:36 | MATCH | MATCH | — |
| A08 | A13 | Ведущий сдвигает время в пределах допуска | a08-consensus.md#time:102 | a13-contracts.md#host:71 | MATCH | MATCH | — |
| A08 | A13 | Вызов внутри комитета — один блок | a08-consensus.md#local:440 | a13-contracts.md#call:114 | MATCH | MATCH | — |
| A08 | A13 | Блок, который узел не смог проверить из-за своей нехватки | a08-consensus.md#validator-table-1:216-227 знают только «верен», «неверен», «тела нет» | a13-contracts.md#wasm:53-54, a13-contracts.md#upgrade:435 | OPEN-INCOMPLETE | MATCH | F09 |
| A08 | A14 | Награда по подписям, когда выбран их учёт | a08-consensus.md#admission:462-463, a08-consensus.md#next:562 | a14-economy.md#next:524, a14-economy.md#purses:248 | OPEN | OPEN | — |
| A08 | A14 | Срок ответа валидатора на обвинение | a08-consensus.md#recovery:513, a08-consensus.md#next:557 | a14-economy.md#next:524, a14-economy.md#violation:300 | OPEN-INCOMPLETE | OPEN | F10 |
| A08 | A14 | Случайное число состава | a08-consensus.md#admission:467-468, a08-consensus.md#next:559-565 | a14-economy.md#rules-pack:58, a14-economy.md#next:523 | OPEN | OPEN | — |
| A08 | A14 | Допуск, предел W/5, вес по залогу | a08-consensus.md#admission:454-458 | a14-economy.md#stake:263-267, a14-economy.md#scenarios:474 | MATCH | MATCH | — |
| A08 | A14 | Вес берут при плане, посреди состава не меняют | a08-consensus.md#handover:345, a08-consensus.md#weight:63 | a14-economy.md#stake:265 | MATCH | MATCH | — |
| A08 | A14 | Окно доверия — не больше половины 21 суток | a08-consensus.md#window:338 | a14-economy.md#g1:35, a14-economy.md#next:516 | MATCH | MATCH | — |
| A08 | A14 | Вывод залога только после передачи, при остановке реестра стоит | a08-consensus.md#window:339 | a14-economy.md#stake:270-273 | MATCH | MATCH | — |
| A08 | A14 | В заморозке реестра верны только пустые блоки, передача и отмена | a08-consensus.md#registry-handover:397 | a14-economy.md#day-table:233, a14-economy.md#stake:288 | MATCH | MATCH | — |
| A08 | A14 | Запись восстановления и доказательство двух сообщений | a08-consensus.md#recovery:501-510 | a14-economy.md#violation:296-300 | MATCH | MATCH | — |
| A08 | A14 | Genesis, два независимых расчёта, перенос запуска | a08-consensus.md#genesis:485-490 | a14-economy.md#first-stake:125-129, a14-economy.md#launch-stop:137-141 | MATCH | MATCH | — |
| A08 | A14 | Предел блока 960 КиБ равен 20000000 места | a08-consensus.md#b1:296 | a14-economy.md#place:324, a14-economy.md#attack:403 | MATCH | MATCH | — |
| A08 | A14 | Первой в блоке идёт запись высоты, затем закрытие суток | a08-consensus.md#block:95 | a14-economy.md#close-day:215 | MATCH | MATCH | — |
| A08 | A15 | Случайное число реестра не реже раза в 60 с | a08-consensus.md#admission:467-468, a08-consensus.md#next:559 | a15-market.md#next:766, a15-market.md#lists:253, a15-market.md#verifiers:535 | OPEN-INCOMPLETE | OPEN | F11 |
| A08 | A15 | Ошибка времени блока меньше 60 с | a08-consensus.md#time:112 | a15-market.md#j1:41 | MATCH | MATCH | — |
| A08 | A15 | Номер эпохи комитета в хеше отбора | a08-consensus.md#handover:345, a08-consensus.md#plan-rules:386 | a15-market.md#selection:201 | MATCH | MATCH | — |
| A08 | A15 | Название оператора — только заявление | a08-consensus.md#admission:465 | a15-market.md#verifiers:540 | MATCH | MATCH | — |
| A08 | A15 | Корень одного диапазона доказуем из блока | a08-consensus.md#block:84: корень один на комитет | a15-market.md#input-keepers:459, a15-market.md#internal:510 | OPEN-INCOMPLETE | MATCH | снято правкой И6: паспорт больше не сверяют с корнем блока |
| A08 | A13, A14, A15 | Что хранит реестр, кроме эпох | a08-consensus.md#registry:318 | a13#upgrade:422, a14#service:183-184, a15#clock:64, a15#appeal:619 | STALE | MATCH | F13 |
| A08 | A16 | Реестр имён рядом с реестром эпох и его доля в блоке | нет | a16-cloud.md#next:612, a16-cloud.md#names:426 | OPEN | OPEN | — |
| A08 | A17 | Показ передачи состава отдельно от отказа | a08-consensus.md#handover:352-358 | a17-clients.md#causes:731, a17-clients.md#next:1087 | MATCH | MATCH | — |
| A08 | A17 | Показ остановки комитета отдельно от отказа | a08-consensus.md#validator-table-2:268 | a17-clients.md#causes:728-729, a17-clients.md#next:1087 | MATCH | MATCH | — |
| A08 | A17 | Доля подписей на экране валидатора | a08-consensus.md#admission:463, a08-consensus.md#next:562 | a17-clients.md#screen-validator:269, a17-clients.md#next:1087 | OPEN | OPEN | — |
| A08 | A17 | Порог 90 %, режимы, один экземпляр ключа | a08-consensus.md#admission:455,472-474, a08-consensus.md#vote-log:185 | a17-clients.md#screen-validator:251,263,268 | MATCH | MATCH | — |
| A08 | A17 | Сертификат и путь до записи | a08-consensus.md#certificate:153 | a17-clients.md#send:653 | MATCH | MATCH | — |
| A09 | A08 | Карта и передача комитета | a09-shards.md#epoch-order:393 | a08-consensus.md#next:550 | MATCH | MATCH | — |
| A09 | A08 | Порядок, если меняются состав и диапазон | a09-shards.md#epoch-order:395-400 | a08-consensus.md#next:550 | MATCH | MATCH | — |
| A09 | A08 | Какой комитет — D у межшардовой X | a09-shards.md#decider:51-58 | a08-consensus.md#next:550 | MATCH | MATCH | — |
| A09 | A10 | Ожидание открытых операций до смены карты | a09-shards.md#open:344-351 | a10-ledger.md#next:500 | MATCH | MATCH | — |
| A09 | A10 | Перенос резервов, входов, W и `replay_key` | a09-shards.md#steps:279 | a10-ledger.md#next:500 | MATCH | MATCH | — |
| A09 | A10 | Отдельная W для каждого D | a09-shards.md#windows:101-111 | a10-ledger.md#next:500, a10-ledger.md#forget:336 | MATCH | MATCH | — |
| A09 | A10 | Порядок эталона при нескольких D | a09-shards.md#reference:126-136 | a10-ledger.md#next:500, a10-ledger.md#reference:424 | MATCH | MATCH | — |
| A09 | A10 | Поиск замкнутого среза | a09-shards.md#slice:113-124 | a10-ledger.md#slice:160 | MATCH | MATCH | — |
| A09 | A10 | Проверка владельца до таблицы приёма, «перегрузка» при закрытом диапазоне | a09-shards.md#route:67-75 | a10-ledger.md#intake:233 | MATCH | MATCH | — |
| A09 | A13 | Раздел — неделимая группа, порядок разделов | a09-shards.md#position:24,33 | a13-contracts.md#partition:83, a13-contracts.md#next:480 | MATCH | MATCH | — |
| A09 | A13 | Высота программы — шкала диапазона | a09-shards.md#scale:85-97 | a13-contracts.md#host:67 | MATCH | MATCH | — |
| A09 | A13 | Единица исполнения и чья это нагрузка | a09-shards.md#signals:154-160 | a13-contracts.md#meter:166, a13-contracts.md#e1:220, a13-contracts.md#next:480 | MATCH | MATCH | — |
| A09 | A13 | Закрытый диапазон не принимает вызовы и «версию раздела» | a09-shards.md#open:353-363 | a13-contracts.md#winner:392, a13-contracts.md#upgrade:431 | MATCH | MATCH | — |
| A09 | A14 | Порядок перед роспуском внесён в условие границы | a09-shards.md#open:349 | a14-economy.md#next:525, a14-economy.md#day-report:200 | MATCH | MATCH | — |
| A09 | A14 | Граница последнего диапазона, когда собирать нечего | a09-shards.md#open:349 | a14-economy.md#day-report:197,200 | CONFLICT | MATCH | F14 |
| A09 | A14 | Служебные права вне карты | a09-shards.md#map:42 | a14-economy.md#next:525, a14-economy.md#service:186 | MATCH | MATCH | — |
| A09 | A14 | Служебные права — диапазон со сдвигом 0 | a09-shards.md#scale:93 | a14-economy.md#service:186 | MATCH | MATCH | — |
| A09 | A14 | Накопленное сжигание при последнем диапазоне | a09-shards.md#steps:280 | a14-economy.md#day-report:201 | MATCH | MATCH | — |
| A09 | A14 | Ведущий реестра записывает цены вместе с итогами окна | a09-shards.md#signals:170 — только итоги | a14-economy.md#next:525, a14-economy.md#price:345 | OPEN | OPEN | — |
| A09 | A14 | Окно и порог 80 %, политика не касается реестра | a09-shards.md#signals:167-170, a09-shards.md#policy:179,184 | a14-economy.md#price:345-352, a14-economy.md#attack:403 | MATCH | MATCH | — |
| A09 | A15 | Состав группы «Заказ» | a09-shards.md#position:31 | a15-market.md#order:55 | STALE | MATCH | F15 |
| A09 | A15 | Комитет заказа — D и A | a09-shards.md#decider:51-54 | a15-market.md#order:55 | MATCH | MATCH | — |
| A09 | A15 | Шкала и закрытый приём для рабочих высот | a09-shards.md#scale:85-97, a09-shards.md#open:353-365 | a15-market.md#clock:60-61, a15-market.md#sealed:220, a15-market.md#table:376 | MATCH | MATCH | — |
| A09 | A15 | Снимок нужен переносу | a09-shards.md#steps:271 | a15-market.md#internal:506 | MATCH | MATCH | — |
| A09 | A16 | Группа «Приложение» | a09-shards.md#position:28-33 — такой строки нет | a16-cloud.md#next:613, a16-cloud.md#app:54 | OPEN | OPEN | — |
| A09 | A16 | Рабочие высоты по шкале диапазона | a09-shards.md#scale:85-97 | a16-cloud.md:10 | MATCH | MATCH | — |
| A09 | A17 | Место предыдущего события, в том числе через границу деления | нет: событий и такого поля в снимке A09 не называет (steps:279) | a17-clients.md#next:1085, a17-clients.md#cursor:961-968 | OPEN-INCOMPLETE | OPEN | F02 |
| A09 | A17 | D и A — один комитет | a09-shards.md#decider:54-55 | a17-clients.md:13, a17-clients.md#cancel:712 | MATCH | MATCH | — |
| A09 | A17 | Окно клиента и курсор идут по шкале | a09-shards.md#scale:94-97 | a17-clients.md#client-window:805, a17-clients.md#cursor:968 | MATCH | MATCH | — |
| A09 | A17 | STALE_MAP: проверить карту, повторить те же X и R | a09-shards.md#route:77-83 | a17-clients.md#send-table:676-677, a17-clients.md#register:795-796 | MATCH | MATCH | — |
| A09 | A17 | Прежний срез | a09-shards.md#slice:117-124 | a17-clients.md#missing:858, a17-clients.md#balances:614 | MATCH | MATCH | — |
| A09 | A17 | Высота шкалы и показ «диапазон переносят» | a09-shards.md#next:483 | a17-clients.md#missing:863, a17-clients.md#causes:730 | MATCH | MATCH | — |

## A15, A16, A17 и термины

| Даёт | Нужно | Что | Правило у дающего | Правило у получателя | Было | Стало | Правка |
|---|---|---|---|---|---|---|---|
| A15 | A10 | Срок спора | A15#card:81, A15#j1:27 | A10#next:503 | MATCH | MATCH | — |
| A15 | A10 | Исход спора без решения | A15#dispute:300 | A10#next:503 | MATCH | MATCH | — |
| A15 | A10 | Спор после ACCEPTED | A15#dispute:293, A15#table:365 | A10#next:503, A10#settle:464 | MATCH | MATCH | — |
| A15 | A10 | Бюджет проверок, доля единицы в возврате, записи без X | A15#money:99, A15#records-fee:123 | A10#settle:465 | MATCH | MATCH | — |
| A15 | A10 | Отмена остатка | A15#close:327 | A10#next:503 | MATCH | MATCH | — |
| A15 | A10 | Срок невостребованной оплаты | A15#pay:319 | A10#settle:465 | MATCH | MATCH | — |
| A15 | A11 | Когда убирают израсходованный вход единицы | A15#close:342 | A11#retention:191 | MATCH | MATCH | — |
| A15 | A13 | Залог больше выигрыша от выбора ставки | A15#sealed:231 | A13#next:488, A13#winner:391 | MATCH | MATCH | — |
| A15 | A13 | Способ внести залог ставки | A15#next:768, A15#next:769 | A13#next:488 | OPEN | OPEN | — |
| A15 | A13 | Объявление аукциона с создателем раздела: поля карточки | A15#sealed:217 — поля есть, A15#card:87 — «лишнее поле — отказ формы», в таблице карточки их нет | A13#bid:347, A13#next:488 | CONFLICT | MATCH | К9 |
| A15 | A13 | Канал победителя к заказчику | A15#sealed:223 | A13#winner:384 | MATCH | MATCH | — |
| A15 | A13 | Доказательство победителя для другого комитета | A15#sealed:224 | A13#winner:382 | MATCH | MATCH | — |
| A15 | A13 | Запас H₂ − H₁ и закрытый приём в окне раскрытия | A15#sealed:219, A15#sealed:220 | A13#next:488, A13#winner:392 | MATCH | MATCH | — |
| A15 | A14 | Комиссию за расчёт единицы платит заказ | A15#pay:313, A15#pay:316 | A14#next:528, A14#charge:377 | MATCH | MATCH | — |
| A15 | A14 | Перечень внутренней работы, баллы, приёмка | A15#internal:508 | A14#purses:249, A14#next:528 | MATCH | MATCH | — |
| A15 | A14 | C по всему списку и потолок награды π | A15#internal:512, A15#open-trust:686 | A14#purses:249, A14#next:528 | OPEN | OPEN | — |
| A15 | A14 | Цена повторной регистрации | A15#cheating:588 | A14#flows:445 | MATCH | MATCH | — |
| A15 | A16 | Рабочие высоты и чтение реестра | A15#clock:60, A15#clock:64 | A16:10 | MATCH | MATCH | — |
| A15 | A16 | Плата за записи | A15#records-fee:123 | A16#money:145 | MATCH | MATCH | — |
| A15 | A16 | Поля X, повторы, срок обращения, вычет комиссии из суммы | A15#pay:314–319 | A16#money:148 | MATCH | MATCH | — |
| A15 | A16 | Класс «хранение» у хранилищ тома | A15#storage:484, A15#passport:457 | A16#volume:300 | MATCH | MATCH | — |
| A15 | A16 | Проверка копии тома случайными частями: срок, спор, повтор, плата проверяющему | A15#j1:25, A15#storage:485–489: K от L + 180, спор, повтор раз в 30 интервалов | A16#snapshot:377, A16#end:396: сутки приняты через один интервал, 3600 высот. A17#screen-cloud:242: споров нет | CONFLICT | OPEN | К10 · к A15, до P3 |
| A15 | A17 | Запись «заявка отозвана» | нет (A15#offer:149 — только замена) | A17#next:1092, A17#node-states:481 | OPEN | OPEN | — |
| A15 | A17 | Открытые поля карточки и предел u для open_jobs | нет прямого правила. A15#card:89 — исполнитель видит сроки и статьи | A17#missing:865, A17#next:1092 | OPEN-INCOMPLETE | MATCH | Н1 |
| A15 | A17 | Одна отметка о выдаче на много файлов | нет. A15#lists:250 и A15#records-fee:135 — запись на единицу | A17#next:1092, A17#actions:322 | OPEN-INCOMPLETE | OPEN | Н2 |
| A15 | A17 | CLASS_CLOSED не пишут в журнал | A15#verifiers:544 — «до привязки», о записи молчит. A14#unpaid:390 — в списке бесплатных его нет | A17#codes:880, A17#next:1092 | OPEN-INCOMPLETE | MATCH | Н3 |
| A15 | A17 | FEE_LIMIT у резерва называет поле φ, c₁ или c₂ | A15#card:88 — поля в ответе нет | A17#codes:879 | OPEN-INCOMPLETE | MATCH | Н4 |
| A15 | A17 | NO_COMPATIBLE_PROVIDER: когда | A15#selection:192 | A17#codes:882 | CONFLICT | MATCH | К5 |
| A15 | A17 | Смена права возврата и последний возврат | A15#close:340–341 | A17#actions:324 | CONFLICT | MATCH | К2 |
| A15 | A17 | Сроки заявки и заказа в рабочих высотах | A15#clock:60, A15#offer:153 | A17:12, A17#u1:42–43, A17#missing:863 | CONFLICT | MATCH | К3 |
| A15 | A17 | Просьба о расчёте, новое право, срок обращения | A15#pay:318–319 | A17#actions:308, A17#missing:846 | MATCH | MATCH | — |
| A15 | A17 | Апелляция: кто, срок 7 суток, взнос 5 × c₁ | A15#appeal:618–622 | A17#actions:309, A17#missing:838 | MATCH | MATCH | — |
| A15 | A17 | Возражение: из ACCEPTED, один раз | A15#dispute:293–294 | A17#actions:323, A17#missing:837 | MATCH | MATCH | — |
| A15 | A17 | Закрытие и последний срок L + 4K + D + S + 4 | A15#close:338 | A17#order-consent:202, A17#actions:325 | MATCH | MATCH | — |
| A15 | A17 | Резерв N × (q + c₁ + c₂ + φ) + Z + W | A15#money:112 | A17#order-consent:200 | MATCH | MATCH | — |
| A15 | A17 | Замена, места k, новичок, 64 записи, плата за заявку | A15#offer:149–164 | A17#offer-rule:450, A17#work-right:380, A17#node-states:481 | MATCH | MATCH | — |
| A15 | A17 | Предел u и цена у «трафика» | A15#money:117–119, A15#traffic:496 | A17#price-rule:458–459 | MATCH | MATCH | — |
| A15 | A17 | Методы для записей проверяющих, решающих, хранителей и победителя закрытого отбора | записи есть: A15#records-fee:129–133, A15#pay:321, A15#sealed:225 | нет. A17#missing:829–853 о них молчит | OPEN-INCOMPLETE | OPEN | Н5 |
| A16 | A07 | Образ приложения по хешу из любого источника | A16#offers:200 | A07#next:468 | MATCH | MATCH | — |
| A16 | A07 | Публичные сертификаты шлюза отдельно от сеансов узлов | A16#gateway:471 | A07#next:468 | MATCH | MATCH | — |
| A16 | A11 | Поколение, предупреждения, окно, цена и предел потерь тома | A16#generation:314, A16#end:391–396 | A11#retention:194 — ссылка ведёт на план, а не на правило | STALE | MATCH | У2 |
| A16 | A15 | Аренда сервиса — не единица заказа: свои сроки и поколение | A16#money:140, A16#generation:314 | A15#next:770 | MATCH | MATCH | — |
| A16 | A15 | Сколько том лежит у одного исполнителя | A16#volume:307, A16#next:606 | A15#storage:485 — читается как открытое | STALE | MATCH | У1 |
| A16 | A15 | Льготный срок заказа «Хранение» | A16#next:606 — срока нет | A15#storage:489 — «до его ответа такого срока нет» | STALE | MATCH | У1 |
| A16 | A17 | Запись, которая называет и отзывает доверенный ключ | нет. A16#rights:128 даёт право, но не запись | A17#next:1093, A17#actions:313 | OPEN-INCOMPLETE | OPEN | Н6 |
| A16 | A17 | Высота удаления тома в плане остановки | нет в составе плана A16#plan:107. Расчёт есть, A16#end:396 | A17#next:1093, A17#actions:326 | OPEN-INCOMPLETE | MATCH | Н7 |
| A16 | A17 | Какая работа провайдера посильна домашнему узлу | нет | A17#next:1093, A17#open:1117 | OPEN | OPEN | — |
| A16 | A17 | INSUFFICIENT: мало резерва или мал предел периода, нижняя сумма | A16#plan:118 — один код на оба случая | A17#codes:889, A17#codes:909 | OPEN-INCOMPLETE | MATCH | Н8 |
| A16 | A17 | Как открыть приложение | A16#app:55 — отдельная операция «резерв приложения» | нет. A17#actions:320 и A17#missing:842 — только пополнение, A17#guides:994 — без резерва | OPEN-INCOMPLETE | MATCH | Н9 |
| A16 | A17 | Ревизия: ключ повтора, коды, права ключа | A16#plan:113–122 | A17#register:787, A17#methods:819, A17#codes:889 | MATCH | MATCH | — |
| A16 | A17 | Закрытие приложения | A16#money:150 | A17#actions:329 | CONFLICT | MATCH | К6 |
| A16 | A17 | Из чего состоит резерв приложения | A16#money:134–138 | A17#balances:609 | CONFLICT | MATCH | К7 |
| A16 | A17 | Согласие на потерю, когда ответило одно хранилище | A16#generation:333, A16#c1:33 | A17#actions:330 | CONFLICT | MATCH | К8 |
| A16 | A17 | Отвергнуть ответ, удалить том в окне | A16#writer-table:354, A16#end:402 | A17#actions:331–332 | MATCH | MATCH | — |
| A16 | A17 | Кто занимает и продлевает имя | A16#names:432–433 | A17#missing:843 | CONFLICT | MATCH | К1 |
| A16 | A17 | Отзыв записи имени, подпись нового владельца при передаче | A16#names:435–436 | нет в A17#actions:333 | OPEN-INCOMPLETE | MATCH | Н10 |
| A16 | A17 | Секреты и замена провайдера | A16#replace:286, A16#secrets:290 | A17#actions:328, A17#missing:848 | MATCH | MATCH | — |
| A16 | A17 | Записи провайдера и хранилища: методы | записи есть: A16#offers:186, A16#generation:321 | нет в A17#missing:829–853 | OPEN-INCOMPLETE | OPEN | Н5 |
| A16 | A17 | Клиент предупреждает о чужом корне, даёт два шлюза, CLI спрашивает о формате данных и о секрете | A16#snapshot:376, A16#gateway:473, A16#migration:518, A16#schema:100 | нет ни на экране A17#screen-cloud:227–243, ни в A17#cli:921–922 | OPEN-INCOMPLETE | MATCH | Н11 |
| A17 | A07 | Состояние узла, давность, причина остановки | A17#node-check:394, A17#diagnostics:1014 | A07#next:469 | MATCH | MATCH | — |
| A17 | A07 | Код «перегрузка» | A17#codes:878 | A07#next:469 | MATCH | MATCH | — |
| A17 | A07 | Источники точки выбирает оператор | A17#install:365, A17#backup:589 | A07#next:469 | MATCH | MATCH | — |
| A17 | A08 | «Комитет стоит» и «идёт передача» отдельно от отказа | A17#causes:729, A17#causes:731 | A08#next:554 | MATCH | MATCH | — |
| A17 | A09 | Высота шкалы, «диапазон переносят», прежний срез | A17#missing:863, A17#causes:730, A17#missing:858 | A09#next:483, A09#slice:124 | MATCH | MATCH | — |
| A17 | A10 | Место R и S, окно, «вне окна», вопрос о replay_key, прежний срез | A17#register:784–785, A17#w1:25, A17#codes:886, A17#missing:858–860 | A10#next:504, A10#forget:342 | MATCH | MATCH | — |
| A17 | A10 | Коды EXPIRED, CONFLICT, INSUFFICIENT, LIMIT, REPLAY, SPENT, RECIPIENT | A17#codes:881, A17#codes:899–905 | A10#next:504 | MATCH | MATCH | — |
| A17 | A10, A14 | Код NOT_READY | A17#codes:903 — только «срок спора» | A14#close-right:312, A14#stake:273. Ещё A15#table:371 | CONFLICT | MATCH | К4 |
| A17 | A13 | Причины вызова, экран согласия, срок раскрытия, хранение добавки | A17#codes:907, A17#consent:629, A17#wallet-store:570 | A13#next:489 | MATCH | MATCH | — |
| A17 | A14 | База, надбавка, лимит, плата при ABORT, два вида дохода | A17#consent:621–624, A17#balances:615 | A14#next:529 | MATCH | MATCH | — |
| A17 | A15 | Доли, свободная часть, четыре срока | A17#order-consent:201, A17#order-consent:209 | A15#next:771 | MATCH | MATCH | — |
| A17 | A15 | Причины отказа заявки | A17#offer-reasons:539–553 | A15#next:771, A15#selection:182–189 | MATCH | MATCH | — |
| A17 | A15 | Пять перечней отдельно | A17#screen-order:170 | A15#next:771, A15#lists:246–250 | MATCH | MATCH | — |
| A17 | A15 | Потери от новичков и от ключей с историей | A17#order-consent:203–204 | A15#next:771, A15#selection:205–206 | MATCH | MATCH | — |
| A17 | A15 | Срок обращения за оплатой | A17#screen-compute:136 | A15#next:771 | MATCH | MATCH | — |
| A17 | A15 | Проба входа, двойной рендер, риск «вход неверен», «две реплики», нет возмещения | A17#order-trial:191, A17#order-consent:205–207, A17#screen-compute:132 | A15#next:771 | MATCH | MATCH | — |
| A17 | A15, A16 | Публичный код для отказов в дополнениях: NAME_TAKEN, VOLUME_GONE, BANNED, OFFERS_FULL, NOT_AVAILABLE, ALREADY_SUBMITTED | нет в A17#codes:872–893. Тексты отказов заявки есть | A16#names:440, A16#writer-table:353, A15#attempt:266–269 | OPEN-INCOMPLETE | MATCH | Н12 |
| A17 | A16 | План, класс приложения, DEGRADED | A17#screen-cloud:229, A17#screen-cloud:232, A17#screen-cloud:239 | A16#next:618 | MATCH | MATCH | — |
| A17 | A16 | Предупреждения о деньгах, согласие на потерю | A17#screen-cloud:233–234, A17#screen-cloud:241 | A16#next:618 | MATCH | MATCH | — |
| A17 | A16 | Причины резолвера, резолвер в клиенте | A17#codes:892, A17#screen-cloud:243 | A16#next:618, A16#resolver:457–461 | MATCH | MATCH | — |
| Словарь | A17 / A15 | «Класс открыт» | A15#verifiers:544 — у класса хватает проверяющих | A17#demand:527–529 — класс прошёл проверку на этом узле, но A17#actions:319 — смысл A15 | CONFLICT | MATCH | К11 |
| Словарь | A15, A16 | «Резерв заказа», «резерв размещения» | DICT:92, DICT:95 — без денег на проверки и без предела расходов | A15#money:95, A16#money:134 — один остаток со всем этим внутри | CONFLICT | MATCH | К12 |
| Словарь | A15 | «Приёмка» | DICT:113, A05#job:111 — критерий выполнен | A15#verify:284 — единицу принимают и тогда, когда промолчали оба проверяющих | CONFLICT | MATCH | К13 |
| Словарь | A09, A10, A17 | «Срез», «граница окна», «позиция» журнала | A09#slice:115, A10#forget:335 | A17#balances:614, A17:12–13 | MATCH | MATCH | — |
| Словарь | A15, A16 | «Срок»: последняя высота ещё действует | A15#clock:65 | A16#app:58, A10#deadline:208 | MATCH | MATCH | — |
| Словарь | A14, A15 | «Хранители» | A14#keepers:63 — хранители журнала запуска | A15#lists:252 — хранители выдачи и входа | MATCH | MATCH | — |
| Словарь | A08, A15 | «Комитет», «эпоха» | DICT:29, DICT:37 | A15#order:55, A15#selection:201 | MATCH | MATCH | — |
| Словарь | A09, A16, A17 | «Владелец»: диапазона, приложения, компьютера | A05:7 | A09#decider:51, A16#rights:128, A17#send-table:676 | MATCH | MATCH | — |
| Словарь | A10, A15 | «Отказ» с записью и без записи | A10#limits:72 | A15#records-fee:137 | MATCH | MATCH | — |

## A06, A12, A18, A19, A20 и владелец

| Даёт | Нужно | Что | Правило у дающего | Правило у получателя | Было | Стало | Правка |
|---|---|---|---|---|---|---|---|
| A12 | A07 | Допуск профиля сеанса | a12-protection.md#a12-2:77-87 | a07-network.md#next:467, #session:211 | OPEN | OPEN | — |
| A12 | A07 | Оценка того, что видят сосед и ретранслятор | privacy-study.md#stages:17, #metadata:88-109 | a07-network.md#next:467 | CONFLICT | OPEN | C11 · до P2 |
| A12 | A08 | Параметры ML-DSA для голоса | a12-protection.md#a12-2:64, 79 | a08-consensus.md#next:552 | OPEN | OPEN | — |
| A12 | A08 | Защита ключа голоса от второго экземпляра | a12-protection.md#keys:104 | a08-consensus.md#next:552, #vote-log:185-186 | OPEN | OPEN | — |
| A12 | A09 | Метка расхода как позиция | privacy-study.md#series:74 | a09-shards.md#next:480, #private:440-442 | OPEN | OPEN | — |
| A12 | A09 | Раскрытие по ведущей части op_id | нет | a09-shards.md#next:480 | OPEN-INCOMPLETE | OPEN | N02 |
| A12 | A13 | Оценка схемы доказательств в ORV-06 | privacy-study.md#review:122-124, #stages:16-17 | a13-contracts.md#next:486, #binding:269 | OPEN | OPEN | — |
| A12 | A13 | Связь доказательства с одной X | нет | a13-contracts.md#next:486, #binding:265 | OPEN | OPEN | — |
| A12 | A13 | Приватная оплата вызова | a12-protection.md#a12-3:131 | a13-contracts.md#next:486, #payer:273 | OPEN-INCOMPLETE | OPEN | N02 |
| A12 | A13 | Цена ставки видна с раскрытия, а не с итога | a12-protection.md#a12-3:152 | a13-contracts.md#visibility:396-403, #next:486 | CONFLICT | MATCH | C08 |
| A12 | A14 | Оплата приватной операции без открытого source, видимость класса и лимита | a12-protection.md#a12-3:131 | a14-economy.md#next:527 | OPEN-INCOMPLETE | OPEN | N02 |
| A12 | A15 | Первая допущенная платформа | a12-protection.md#a12-5:209-210, 239 | a15-market.md#next:768, #offer:161 | OPEN | OPEN | — |
| A12 | A15 | Срок свидетельства среды | a12-protection.md#a12-5:205 | a15-market.md#next:768 | OPEN | OPEN | — |
| A12 | A15 | Приватный залог ставки | нет | a15-market.md#next:768, #sealed:231-232 | OPEN | OPEN | — |
| A12 | A15 | Ключ проверки для проверяющего, трёх решающих и пяти в апелляции, срок удаления | a12-protection.md#job-key:228-236 знает только попытку | a15-market.md#next:768, #input-keepers:444 | OPEN-INCOMPLETE | OPEN | N01 |
| A12 | A15 | Доказательство добавки и допуск у одноразового ключа победителя | нет | a15-market.md#next:768, #sealed:225-230 | OPEN | OPEN | — |
| A12 | A16 | Ключ аренды для секретов | a12-protection.md#keys:106-107 | a16-cloud.md#next:616, #secrets:290 | OPEN-INCOMPLETE | OPEN | N01 |
| A12 | A16 | Ключ тома | нет | a16-cloud.md#next:616, #volume:301, #snapshot:379 | OPEN-INCOMPLETE | OPEN | N01 |
| A12 | A16 | Режим Confidential | a12-protection.md#a12-5:205 | a16-cloud.md#next:616, #schema:88 | OPEN | OPEN | — |
| A12 | A16 | Что можно до ответа A12: только public или и encrypted | a12-protection.md#a12-5:204, 209 | a16-cloud.md#schema:88 и #next:616 | CONFLICT | OPEN | C16 · к A12, `encrypted` закрыт до ответа |
| A12 | A17 | Раздельные секреты распоряжения и просмотра | a12-protection.md#keys:102-103 | a17-clients.md#wallet-store:565, #next:1089 | MATCH | MATCH | — |
| A12 | A17 | Шифрование копии и хранилища на устройстве | a12-protection.md#keys:102 | a17-clients.md#next:1089, #work-right:382 | OPEN-INCOMPLETE | OPEN | N01 |
| A12 | A17 | Полномочие клиента authority | нет | a17-clients.md#next:1089, #wallet-store:573 | OPEN-INCOMPLETE | OPEN | N01 |
| A12 | A17 | Рабочее право узла | нет: a12:102 требует подтверждения владельцем | a17-clients.md#next:1089, #work-right:380-383 | OPEN-INCOMPLETE | OPEN | N01 |
| A12 | A17 | Связь панели только для чтения, подменённая страница | a12-protection.md#keys:107 | a17-clients.md#next:1089, #panel:77-84 | OPEN | OPEN | — |
| A12 | A17 | Допуск платформ узла | a12-protection.md#a12-5:209-211 | a17-clients.md#next:1089, #node-check:396, #platforms:416-422 | OPEN | OPEN | — |
| A12 | A17 | Приватный режим и поиск выходов | privacy-study.md#series:76 | a17-clients.md#open:1104 | OPEN | OPEN | — |
| A18 | A17 | Канал для ошибок | a18-development.md#disclosure:231-242 | a17-clients.md#help:1038, #open:1118 | OPEN | OPEN | — |
| A18 | A17, A07 | Побайтная повторная сборка | a18-development.md#repro:206-222 | a17-clients.md#guides:997, a07-network.md#a07-3:403-404 | MATCH | MATCH | — |
| A19 | A10 | Равные такты, предел прогона, трасса, запрещённые клетки и наборы | a18-development.md#a18-1:22 | a10-ledger.md#next:505 | OPEN | OPEN | — |
| A19 | A07 | Серии N1, каждая клетка таблиц, T01 | нет документа | a07-network.md#next:470 | OPEN | OPEN | — |
| A19 | A07 | T13 | нет документа | a07-network.md#next:470 | CONFLICT | MATCH | C12 |
| A19 | A08 | T01 с весами, перезапуск, потеря подтверждений, клоны ключа | нет документа | a08-consensus.md#next:556 | OPEN | OPEN | — |
| A19 | A08 | Модель захвата и состояние GATE-03 без неё | нет документа | a08-consensus.md#next:556 | CONFLICT | MATCH | C14 |
| A19 | A09 | T03, T04, колебания, u против очереди и p95, пороги S1 | нет документа | a09-shards.md#next:484, 487-488 | OPEN | OPEN | — |
| A19 | A13 | T06, опыт СТ, время предельного вызова, числа E1 | нет документа | a13-contracts.md#next:490, 493, #arch:446 | OPEN | OPEN | — |
| A19 | A14 | T07, T14, задержка ответа B, мусорные квитанции, рост состояния | нет документа | a14-economy.md#next:530, 535-537 | OPEN | OPEN | — |
| A19 | A15 | T08, повтор отбора, пустые заявки, опыты доверия | нет документа | a15-market.md#next:772, 776-784, #open-trust:678-685 | OPEN | OPEN | — |
| A19 | A16 | T10, T16 и опыты таблицы | нет документа | a16-cloud.md#next:619, #open:590-600 | CONFLICT | MATCH | C13 |
| A19 | A17 | T05, узлы со лживым отказом, курсор, цена опроса, трафик, панель, доступность | нет документа | a17-clients.md#next:1094, #open:1103-1116 | OPEN | OPEN | — |
| A20 | A07 | Кто публикует точки, независимость источников, пошаговый T13 | нет документа | a07-network.md#next:471 | OPEN | OPEN | — |
| A20 | A08 | Источники времени с ошибкой до 0,1 с и проверка их независимости | нет документа | a08-consensus.md#next:555, #b1:300 | OPEN | OPEN | — |
| A20 | A08 | D₀ или реестр навсегда потеряли кворум, процедура, срок ответа валидатора | нет документа | a08-consensus.md#next:557, #registry-handover:416 | OPEN-INCOMPLETE | OPEN | N04 |
| A20 | A09 | L до границы или M после карты навсегда потеряли кворум | нет документа | a09-shards.md#next:485, #failures:419 | OPEN-INCOMPLETE | OPEN | N04 |
| A20 | A13 | Кто публикует и меняет контракт, смена vm_v и meter_v, отзыв версии | нет документа | a13-contracts.md#next:491, #upgrade:437 | OPEN-INCOMPLETE | OPEN | N03 |
| A20 | A14 | Порядок смены чисел G1, публикация пакета, проверка хранителей | нет документа | a14-economy.md#next:531 | OPEN | OPEN | — |
| A20 | A16 | T13 без адресов команды, зависимости шлюза | нет документа | a16-cloud.md#next:620, #independent:536-548 | OPEN | OPEN | — |
| A20 | A17 | Запись голоса, право, ключ повтора, чтение предложений и итога | нет документа | a17-clients.md#next:1095, #open:1109, #screen-vote:291 | OPEN | OPEN | — |
| A17 | A06 | Кто хранит связь запроса и ответа | a17-clients.md#register:780, #choices:1049 | a06-architecture.md#a06-1:71 | CONFLICT | MATCH | C01 |
| A17, A09 | A06 | STALE_MAP: запись, повтор, один комитет для D и A | a17-clients.md#register:794, a09-shards.md#decider:54-55 | interactions.md#transfer:28-30 | STALE | MATCH | S06 |
| A10 | A06 | Ответ о применении к D | a10-ledger.md#decider:270-272 | interactions.md#transfer:25 | STALE | MATCH | S07 |
| A17 | A06 | Конец ABORT для отправителя: применение у A или обе стороны | a17-clients.md#applied:662, #next:1084 | interactions.md#transfer:25 | OPEN | MATCH | К2 (A10) |
| A10 | A06 | Срок, молчание, потеря кворума D | a10-ledger.md#deadline:208-219 | interactions.md#transfer:23-24, #partition:149 | MATCH | MATCH | — |
| A10 | A06 | Замена с прежними replay_key и source | a10-ledger.md#ids:198-202 | interactions.md#transfer:26 | MATCH | MATCH | — |
| A10 | A11, A06 | Точки остановки T02 и префиксы A, B, D | a10-ledger.md#decider:262-277, #participant:287-305 | recovery.md#cuts:75-136 | MATCH | MATCH | — |
| A17, A08, A14 | A11, A06 | Колонка «что остаётся решить» | a17-clients.md#client-window:802, a08-consensus.md#handover:343, a14-economy.md#charge:369 | recovery.md#exceptions:172-178 | STALE | MATCH | S08 |
| A09 | A06 | План несёт номер новой карты | a09-shards.md#steps:270-276, 296, #choices:455 | interactions.md#map:42 | CONFLICT | MATCH | C02 |
| A09 | A06 | Кто закрывает приём, что ждут, что сверяют | a09-shards.md#steps:271-274, #open:344-351, #scale:89-99 | interactions.md#map:44-46 | STALE | MATCH | S01 |
| A09 | A06 | Отмена после границы, переход роли D с диапазоном | a09-shards.md#cancel:379-384, #decider:57 | interactions.md#map:50-51 | STALE | MATCH | S02 |
| A09 | A06 | Один владелец, старые данные до проверки копий, отсрочка без безопасного состава | a09-shards.md#states:306-314, #old-data:430, #policy:197 | interactions.md#map:42-48 | MATCH | MATCH | — |
| A08 | A06 | Шаги 1–4 передачи, пауза, шкала высот | a08-consensus.md#handover:345-358, #open-x:420-432 | interactions.md#epoch:66-74 | MATCH | MATCH | — |
| A08 | A06 | D₁ отказал после передачи | a08-consensus.md#handover-table:373-374, #choices:530 | interactions.md#epoch:70 | CONFLICT | MATCH | C03 |
| A08 | A06 | «A08 и A10 должны определить», смена состава самого реестра | a08-consensus.md#open-x:420-429, #registry-handover:395-416 | interactions.md#epoch:75 | STALE | MATCH | S03 |
| A08 | A06 | Порог больше 2/3, запись голоса до отправки, Strict ждёт | a08-consensus.md#weight:73, #vote-log:162, #admission:474 | interactions.md#partition:148, #return:168 | MATCH | MATCH | — |
| A08 | A06 | Возврат валидатора без своего журнала голосов | a08-consensus.md#vote-log:186, #validator-table-2:262 | interactions.md#return:166 | STALE | MATCH | S04 |
| A07 | A06 | Подтверждённое время при возврате | a07-network.md#time:75-78, #return:173 | interactions.md#return:165 | STALE | MATCH | S05 |
| A07 | A06 | Источник доверия, ожидание без него, роли отдельно от состояния узла | a07-network.md#return:171-176, #roles:184-191 | interactions.md#return:165-168 | MATCH | MATCH | — |
| A15 | A06 | Заказ: попытка, поздняя сдача, спор на одну единицу, один расчёт, возврат остатка | a15-market.md#attempt:265-271, #dispute:291-300, #pay:311 | interactions.md#job:88-98 | MATCH | MATCH | — |
| A15 | A06 | Внутренняя работа: запасной путь без остановки консенсуса | a15-market.md#internal:511 | interactions.md#job:84 | MATCH | MATCH | — |
| A16 | A06 | Порядок смены писателя и чьё право после конца аренды | a16-cloud.md#generation:318-325, #writer-table:343-355 | interactions.md#volume:111-113, 118 | CONFLICT | MATCH | C04 |
| A16 | A06 | Запись в том при разрыве с журналом | a16-cloud.md#volume:306 | interactions.md#partition:150, a06-architecture.md#a06-1:78 | MATCH | MATCH | — |
| A16 | A06 | Окно после остановки | a16-cloud.md#end:387-398 | interactions.md#volume:115 | STALE | MATCH | S13 |
| A16 | A06 | DEGRADED или отказ, обновление реплик, имя не зависит от шлюза | a16-cloud.md#tiers:223, #rolling:495-504, #gateway:473 | a06-architecture.md#a06-1:77-79, interactions.md#update:134 | MATCH | MATCH | — |
| A13 | A06 | Кто меняет версию контракта | a13-contracts.md#upgrade:422-427 | interactions.md#update:126 | STALE | MATCH | S14 |
| A08, A09 | A06, A18 | Срок процедуры при навсегда потерянном кворуме | a08-consensus.md#next:557, a09-shards.md#next:485 | interactions.md#update:137, a18-development.md#disclosure:244, handoff.md#f37:93 | STALE | MATCH | S15 |
| A14, A08 | A06 | Первый состав и две реализации genesis | a14-economy.md#launch-stop:137-138, a08-consensus.md#genesis:485-488 | interactions.md#return:173-174 | MATCH | MATCH | — |
| A17 | A06 | Процессы домашнего узла и панель | a17-clients.md#programs:58-69, #panel:75-84, #install:366 | a06-architecture.md#a06-1:43, 70, 82 | STALE | MATCH | S10 |
| A08, A13–A16 | A06 | Что ведёт реестр эпох | a16-cloud.md#names:426, a13-contracts.md#upgrade:422, a15-market.md#appeal:618, a14-economy.md#service:176 | a06-architecture.md#a06-1:73 | STALE | MATCH | S11 |
| A07–A17 | A06 | «Ближайший шаг — A07 и A10» | docs/d3/README.md:9-19 | a06-architecture.md#boundaries:138, docs/d2/README.md:56 | STALE | MATCH | S09 |
| A12 | A17 | Версии алгоритмов в подписанных данных | a12-protection.md#a12-2:80-82 | a17-clients.md#envelope:753-764 | CONFLICT | MATCH | C09 |
| A12 | A08 | То же, с назначением и сетью | a12-protection.md#a12-2:80-82 | a08-consensus.md#messages:120-121 | MATCH | MATCH | — |
| A12 | A07 | Запрет понижения, явный набор версий | a12-protection.md#a12-2:80-83 | a07-network.md#session:227-229 | MATCH | MATCH | — |
| A07 | A12 | Протокол сеанса «открыт» | a07-network.md#session:203-211 | a12-protection.md#a12-2:67 | STALE | MATCH | S12 |
| A12 | A15, A17 | Когда исполнитель удаляет вход и результат | a12-protection.md#job-key:235 | a15-market.md#input-keepers:441-442, a17-clients.md#node-states:479 | CONFLICT | MATCH | C05 |
| A12 | A16 | Допуск среды кончился во время аренды слота | a12-protection.md#keys:106, #a12-1:43 | a16-cloud.md#slot-table:256-276, #offers:190 | CONFLICT | MATCH | C06 |
| A12 | A15 | Допуск среды кончился во время аренды единицы | a12-protection.md#job-key:235 | a15-market.md#attempt:265-271, #offer:160 | OPEN-INCOMPLETE | MATCH | N06 |
| A12 | A15, A17 | Допуск до ключа и новая проверка перед попыткой | a12-protection.md#job-key:231-234 | a15-market.md#offer:160, a17-clients.md#node-check:402 | MATCH | MATCH | — |
| A12 | A15 | Нет среды — NO_COMPATIBLE_PROVIDER без снижения режима | a12-protection.md#a12-5:205 | a15-market.md#selection:192 | MATCH | MATCH | — |
| A12 | A17 | Предел GPU, самая строгая граница, пауза | a12-protection.md#a12-5:216, 222-224 | a17-clients.md#gpu:406-410, #limits:428, #node-states:481 | MATCH | MATCH | — |
| A12 | A16 | Что видно в журнале об облачном задании | a12-protection.md#a12-3:126, 134 | a16-cloud.md#schema:101, #plan:109 | CONFLICT | OPEN | C07 · D5: проект шире строки ТЗ 125 |
| A12 | A17 | Номер приватной операции в отчёте для помощи | a12-protection.md#logs:168 | a17-clients.md#help:1035 | CONFLICT | MATCH | C15 |
| A12 | A13 | Предел публичного вызова, PROOF_INVALID без входа, разовое согласие | a12-protection.md#a12-3:143-149 | a13-contracts.md#wasm:42-50, #secret:304, #consent:310-318 | MATCH | MATCH | — |
| A13 | A12 | «A13 и A15 согласуют, что видят стороны» | a13-contracts.md#visibility:396-401, a15-market.md#sealed:213 | a12-protection.md#a12-3:151 | STALE | MATCH | C08 |
| A10, A13 | A12 | Представление закрытых условий и проверяемых оснований | a13-contracts.md#secret:295-304, a10-ledger.md#next:507-508 | a12-protection.md#a12-3:138-139 | OPEN-INCOMPLETE | OPEN | N05 |
| A12 | A17 | Публичный режим только явным согласием, восстановление кошелька | a12-protection.md:8, #keys:117-120 | a17-clients.md#consent:626-627, #backup:586-598 | MATCH | MATCH | — |
| A07, A13 | A12.4 | Предел размера приватной операции | a07-network.md#n1:364, a13-contracts.md#e1:214 | privacy-study.md#budgets:52 | CONFLICT | MATCH | C10 |
| A12 | D1, D2 | Сводки F18 и F28 не знают ответов D3 | a15-market.md#offer:160, a13-contracts.md#visibility:403 | handoff.md#f18:49, #f28:69, docs/d1/gaps.md#f28:191 | STALE | MATCH | S16 |
| A12 | A15 | Что видно в журнале о заказе | a12-protection.md#a12-3 | a15-market.md#card | CONFLICT | OPEN | R3 · D5: проект шире строки ТЗ 125 |
| Владелец | A14 | Хранители публичного старта, источник случайных чисел, период, веса классов, доли, залог, ставки после года 20, судьба изъятого | нет решения | a14-economy.md#next | OPEN | OPEN | — |
