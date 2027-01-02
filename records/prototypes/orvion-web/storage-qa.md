# Orvion Web 0.4 · Проверка хранения

Задача `orvion-30y`. Область проверки охватывает ORV-10 и ORV-12, A15, A17, T15 (шаги 4–6), T15+часть и ДП-43.
[Условия и маршрут](storage-workspace.md) относятся к одному тестовому запуску Simulator 0.5.
Для проверки откройте `Storage.command`. Оставьте сервер запущенным. Подключите Web к Desktop по одноразовому коду.
В Web задайте срок. В Desktop выберите файл и режим `Encrypted`. Проверьте сумму перед подтверждением.

## Что сравнить

| Опыт | Ожидаемый результат |
|---|---|
| AC-1. Навигация | Все пять экранов доступны с клавиатуры. После обрыва связи и отзыва доступа в Web нет прежнего файла и имени хранителя. |
| AC-2. Один кошелёк | Расчёт и отказ стоят 0 ORV. Один принятый запрос создаёт один резерв при потере ответа и перезапуске. |
| AC-3. Осмотр и полное чтение | При потере 26 частей осмотр 30 частей может пропустить потерю. Полное чтение выявляет её в обоих опытах. |
| AC-4. Две выдачи | После удаления первой реплики вторая возвращает все байты. Изменение одного байта даёт отказ до истечения срока. Первая копия цела. |
| AC-5. Два интервала | Резерв 0,48 ORV покрывает две выплаты по 0,12 в первом интервале и одну во втором. Возврат равен 0,12 ORV. |
| AC-6. Отмена в интервале | Заказ оплачивает текущий интервал. При споре остаток заблокирован до сбора ответов. После этого получить файл нельзя. |
| AC-7. Повтор и совместимость | Баланс и состояние совпадают после 1 000 повторных доставок и воспроизведения. Старый журнал сохраняется отдельно. |

## Среда и команды

Проверки используют macOS 27.3.1 на arm64, Rust 1.100.1, Node.js 26.15.1, npm 11.21.3, Python 3.15.3, Playwright CLI 0.1.27 и Chrome 159.
Для автономных сборок скрипт берёт зависимости из файлов `package-lock.json` трёх клиентов.
Запустите команды из корня проекта.

```sh
set -e
(cd records/prototypes/orvion-simulator && CLEAN_INSTALL=1 ./scripts/package-macos.sh)
(cd records/prototypes/orvion-web && npm test && npm run build && npm run test:sites)
(cd records/prototypes/orvion-desktop && npm run build)
(cd records/prototypes/orvion-operator && npm run build)
cd records/prototypes/orvion-simulator
cargo fmt --all -- --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo test --release --locked --test storage --test cloud --test workspace -- --nocapture --test-threads=1
cargo test --release --locked -- --ignored --nocapture
```

Для повторной проверки укажите каталог прежних архивов через `BUNDLES`. По умолчанию команды используют `build`.
В этом каталоге нужны пакеты Simulator 0.2–0.5 и 0.5 с Web 0.2 и 0.3.
Продолжите из `records/prototypes/orvion-simulator`.

```sh
set -e
out=$(mktemp -d)
unpack() {
  ditto -x -k "$1/Orvion-Simulator-$2-macOS-$(uname -m).zip" "$out/$2"
  codesign --verify --strict "$out/$2/Orvion Simulator/orvion-simulator"
}
unpack build 0.5-Web-0.4
app="$out/0.5-Web-0.4/Orvion Simulator"
codesign --verify --strict --deep "$app/Orvion Desktop.app"
export SIM_BINARY="$app/orvion-simulator"
STORAGE_GALLERY="$out/gallery" ./scripts/check-ui.sh
for v in 2 3 4 5
do
  unpack "${BUNDLES:-build}" "0.$v"
  node tests/upgrade.mjs "$out/0.$v/Orvion Simulator/orvion-simulator" "$SIM_BINARY" "$v"
done
unpack "${BUNDLES:-build}" 0.5-Web-0.2
unpack "${BUNDLES:-build}" 0.5-Web-0.3
export WEB02_BINARY="$out/0.5-Web-0.2/Orvion Simulator/orvion-simulator"
export WEB03_BINARY="$out/0.5-Web-0.3/Orvion Simulator/orvion-simulator"
node --test tests/*.test.mjs
```

Для отдельного прогона двух сценариев хранения используйте `./scripts/check-ui.sh storage`.
Тесты открывают отдельные серверы на свободных портах. Проверка сохраняет временный `Atlas.rgba` размером 256 МиБ.
[Тест копии](../orvion-simulator/tests/storage-copy.mjs) строит эталон из пикселей и сравнивает его с выгрузкой Desktop.
После проверки скрипт удаляет свою временную папку. Снимки остаются в `STORAGE_GALLERY`.

## Проверка журналов

Перед переходом сохраните рабочий файл. Проверьте [правила возврата](storage-workspace.md#restore).
Если рядом уже есть другой файл с тем же именем резервной копии, сервер отклонит изменение.
В этом случае сохраните оба файла. Для нового опыта используйте отдельную копию журнала с новым именем.
Открытие прежнего файла не требует автоматического перехода. Первый принятый заказ хранения требует формат 8.

## Границы проверки

- Модель имитирует роли на одном компьютере. Она не запускает распределённое хранение и не доказывает независимость площадок.
- Эталон, передача и сохранённая копия относятся только к двум тестовым изображениям. Работу с файлами пользователя не проверяли.
- Модель использует открытое обратимое преобразование. Реальных ключей, шифрования и платежей нет.
- Прототип не проверяет BFT и не закрывает сетевые T12, T15 или связанные требования основного проекта.
- Разные размеры окна браузера не заменяют испытания на физических устройствах. Оценку удобства даёт пользователь.
- Пакет для macOS имеет локальную подпись. Подписи Developer ID и нотариального заверения Apple нет.
- Нативный Desktop использует порт 5191. Для другого порта откройте Desktop через браузер в том же запуске.
