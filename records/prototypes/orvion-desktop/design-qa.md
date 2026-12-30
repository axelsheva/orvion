# Проверка Orvion Desktop

30 декабря 2026 года. ORV-12, UX-01–04, A17. Сценарий T12 проверен только на модели интерфейса. Ни одна задача реализации сети или кошелька этим отчётом не закрывается.

| Параметр | Значение |
| --- | --- |
| Ветка | `codex/orvion-desktop-prototype` |
| База | `6558dda8127639e0f4306701bdfa5b78fb26996f` |
| Commit прототипа | `40acbbfaae22d55df1d017580fd197ba9fa194ff` |
| Среда | macOS 27.3.1 arm64, Node.js 26.15.1, npm 11.21.3, Rust 1.100.1, Tauri 2.13.1, Vite 6.4.6 |
| Интерфейс | Playwright CLI, Chrome 159, системный WebView для macOS |
| Данные | Шесть узлов, 8 577 исходных записей начислений, десять операций, пять заказов с резервом. Начало примера 30 декабря в 14:32 UTC. |

## Сборка и запуск

Из каталога `records/prototypes/orvion-desktop` выполнены команды.

```sh
npm ci
npm run build
npm run portable
shasum -a 256 dist/orvion-desktop.html
npm run preview -- --host 127.0.0.1 --port 5192 --strictPort
```

В чистый каталог попали только исходники Desktop, каталог `../orvion-operator/src` и модуль `../orvion-web/src/model.js`. В соседних каталогах не было `node_modules`. Установка прошла. npm предупредил о сценариях установки esbuild и fsevents без явной записи в allowScripts.

Ожидали одинаковый результат двух сборок. Команда `diff -qr` для каталогов `dist/client` не нашла различий. Команда `cmp` для HTML подтвердила совпадение. После переноса одной строки CSS в коммите отчёта сравнение прошло повторно.

Размер HTML составил 1 251 591 байт. SHA-256 равен `b2ac9111ac9a58496f47b3aac0a4d734d4bc64c41b1c7bbd4ef49009ed2fe478`.

Для настольного приложения выполнены команды.

```sh
(cd src-tauri && cargo fmt --all -- --check)
(cd src-tauri && cargo clippy --locked --release -- -D warnings)
npm run mac
app="src-tauri/target/release/bundle/macos/Orvion Desktop.app"
codesign --verify --deep --strict --verbose=2 "$app"
file "$app"/Contents/MacOS/*
cargo metadata --manifest-path ../../../Cargo.toml --no-deps --format-version 1 --locked
```

Проверки формата и Clippy прошли. Tauri собрал приложение arm64 размером 7,76 МиБ. Проверка локальной подписи прошла до упаковки и после распаковки ZIP. В окне macOS видны страницы кошелька и истории. Полные проверки переходов проходили в браузере. В корневом workspace осталось девять пакетов.

## Пройденные сценарии

Действия для повтора описаны в [инструкции](README.md). Данные в каждом независимом сценарии начинаются с исходного примера.

| Сценарий | Ожидали | Получили |
| --- | --- | --- |
| Перевод 25 ORV | Резерв до применения. Приватный Standard стоит 0,012 ORV. | Доступно 223,788 ORV. Резерв сначала 111,145 ORV, затем 86,133 ORV. |
| Отказ после резерва | Возврат суммы 10 ORV и надбавки Priority. | Для публичного перевода списано 0,008 ORV. Доступно 248,792 ORV. |
| Потеря ответа | Проверка прежней операции после восстановления связи. | Одна операция D-4211 и одно списание 25,012 ORV. |
| Согласие и лимит | Нет автоматического перехода к публичной отправке. Нельзя превысить лимит. | Нужен новый выбор. «Назад» сбрасывает согласие. Собственный адрес, лишние дробные знаки, превышение баланса и низкий лимит блокируют перевод. |
| Получение | До подтверждения 17,001234 ORV не входят в баланс. | Доступно 248,80 ORV до проверки и 265,801234 ORV после. Адрес сменился. |
| Черновик Web | Отзыв доступа убирает запрос. Неверный код не подключает панель. Отказ сохраняет баланс. | Код 4913 восстановил доступ. После подтверждения нового запроса B101 доступно 227,80 ORV и в резерве 107,133 ORV. |
| Восстановление | До сверки баланса отправка недоступна. Копия с ошибкой не заменяет проверенную. | Клиент показал ошибку повреждённой копии. Восстановление после потери связи продолжилось с этапа сверки без повторной отправки. |
| T12, модель | Начать с 0 ORV, создать копию, взять малое задание на CPU, включить паузу, получить оплату, восстановить кошелёк. | Одна выплата 0,10 ORV после восстановления. Узел остался на паузе. |
| Исполнитель | Atlas GPU завершает три кадра и получает 0,45 ORV однократно. | В кошельке 249,25 ORV. За семь дней начислено 192,95 ORV. В CSV 48 строк на ту же сумму. |
| Хранение | Вернуть Vault 02 в сеть и проверить копии. Не уменьшать диск ниже занятого объёма. | Проверены 30 из 30 частей и полное чтение. Для нового договора на 32 ГиБ лимит 15 ГиБ отклонён, 512 ГиБ принят. |
| Хостинг и валидатор | После сбоя восстановить реплики. Возобновить голосование после сверки. | Готовы 3 из 3 реплик. Sentinel возобновил голосование после синхронизации и сверки журнала. |
| Интерфейс | Добавить все четыре роли. Отдельно проверить поиск и состояния экрана. | Все роли добавлены при ширине 390 пикселей. Поиск, фильтры, блокировка кошелька, темы, сравнение трёх обзоров и сброс прошли. |

Проверены 16 маршрутов на 13 ширинах от 320 до 1440 пикселей. Для 14 диалогов проверены шесть размеров от 320 × 620 до 1360 × 900. В итоговой веб-сборке все 208 проверок страниц и 84 проверки диалогов прошли без горизонтального переполнения и ошибок JavaScript. Три варианта обзора доступны только в режиме разработки.

Google Chrome 159.0.8154.113 открыл все 16 маршрутов через `file://`. В автономном HTML браузер распознал QR-код с адресом 1842, новый адрес 1843 и код без суммы. Получение 4,123456 ORV и оплата Atlas дали 253,373456 ORV. В этом сценарии браузер не отправил HTTP-запросов.

## Нагрузка на локальную модель

Выполните команду из каталога Desktop. Цикл чередует режимы, классы и три исхода. Проверки охватывают баланс, резерв, согласие, лимит и повторную обработку одного события.

```sh
node --input-type=module <<'JS'
import assert from 'node:assert/strict'
import {initialDesktop, balance, update, contacts, feeFor, active, parseMoney} from './src/model.js'
let s=initialDesktop()
const t0=performance.now()
const first=balance(s.w).total
assert.equal(first, 5334933000)
assert.equal(parseMoney('0,000001'),1)
assert.equal(parseMoney('1000011.989799'),1000011989799)
for (const t of ['0.1234567','-1','1e2','2,3.4','','0x10']) assert.equal(parseMoney(t),null)
let spent=0, credits=0
for(let i=0;i<360;i++){
  const value=11000+i
  const mode=i%2?'public':'private'
  const tier=['Economy','Standard','Priority'][Math.floor(i/3)%3]
  const outcome=['success','lost','abort'][i%3]
  const {fee,base}=feeFor(tier,mode)
  const draft={address:contacts[1].address,mode,tier,limit:fee,value,consent:true}
  s=update(s,'scenario',{outcome})
  const before=balance(s.w).total
  const free=s.w.free
  if(mode==='public')assert.equal(update(s,'send',{...draft,consent:false}),s)
  assert.equal(update(s,'send',{...draft,limit:fee-1}),s)
  const previous=s
  s=update(s,'send',draft)
  assert.notEqual(s,previous)
  assert.equal(previous.w.free,free)
  const id=s.w.list[0].id
  assert.equal(balance(s.w).total,before)
  assert.equal(balance(s.w).payments,value+fee)
  assert.equal(update(s,'send',draft),s)
  if(outcome==='lost'){
    assert.equal(update(s,'advance',id),s)
    s=update(update(s,'network','online'),'advance',id)
  }
  s=update(s,'advance',id)
  assert.equal(s.w.list[0].state,'decided')
  assert.equal(balance(s.w).total,before)
  s=update(s,'advance',id)
  assert.equal(update(s,'advance',id),s)
  assert.equal(s.w.list[0].id,id)
  assert.equal(s.w.free,free-(outcome==='abort'?base:value+fee))
  spent+=outcome==='abort'?base:value+fee
  s=update(s,'receive',value)
  assert.equal(balance(s.w).expected,value)
  assert.equal(balance(s.w).total,first+credits-spent)
  assert.equal(update(s,'receive',value),s)
  const receipt=s.w.list[0].id
  s=update(s,'advance',receipt)
  assert.equal(update(s,'advance',receipt),s)
  credits+=value
  assert.equal(balance(s.w).total,first+credits-spent)
}
assert.ok(!s.w.list.some(active))
assert.equal(s.w.list.length,new Set(s.w.list.map(x=>x.id)).size)
assert.equal(s.w.list.length,730)
console.log({entries:s.w.list.length,spent,credits,free:s.w.free,total:balance(s.w).total,ms:Math.round(performance.now()-t0)})
JS
```

В чистой копии 360 исходящих и 360 входящих операций заняли 48 мс. В журнале 730 уникальных записей с учётом десяти начальных примеров. Списано 6,482960 ORV, получено 4,024620 ORV. Доступно 246,341660 ORV. С резервами и залогом итог составляет 5 332,474660 ORV. Все проверки прошли. Замер относится только к модели на указанном Mac.

## Исправленные сбои

- При ширине 320 пикселей фильтры истории выходили за границы полей. Изменены правила ширины и отступов. Повторный замер прошёл.
- При поиске по номеру операции клавиша Enter закрывала открывшееся окно. Поле получает фокус при открытии. Нажатие Enter теперь обрабатывает только поиск.
- Первая сборка содержала подпись исполняемого файла без подписи ресурсов пакета. В конфигурации Tauri включена локальная подпись всего приложения. Повторная проверка прошла.

## Что осталось за пределами проверки

Тесты не используют реальные ключи, платежи, сеть, адреса, файлы копий, фоновые службы или оборудование узлов. Клиент не подключается к другим экземплярам Web и Operator. Восстановление показывает сверку по данным текущего окна. После перезапуска эти данные исчезают.

Нет результата полного T12, оценки удобства владельцем, проверки VoiceOver, внешнего сканера QR или физического телефона. Экспорт CSV проверен в Chrome. Для Windows, Linux и Intel Mac сборки не создавались. Распространение через Apple и проверка на другом компьютере не проводились.
