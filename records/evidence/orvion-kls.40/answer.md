Ревизия `ee5ab6c` собрана по A18.1. **Все девять команд прошли с кодом 0, T02 пройден: 16 функций из 16, матрица 240 случаев, остановок процесса 122.** `records/` и `.beads/` в копию не выгружались, на GitHub я их не открывал, по ссылкам в `records/` не переходил.

## Оговорки
- **Образ не подтверждён по сумме.** В `/etc/cloud/build.info` стоит serial 20261213, но SHA-256 файла образа изнутри машины не проверить. Полное совпадение с СБ1 я поэтому не заявляю: сумму должен подтвердить тот, кто запускал машину.
- **Это не прогон `ci/vm.sh`.** `ci/check.sh` делает полный checkout, то есть выгрузил бы закрытые вами папки. Команды и сверки я выполнил по отдельности, намеренные ошибки CI не подавал. Строки «ВСЁ СОВПАЛО» нет, и условие 8 выхода P0 этим прогоном не закрыто.
- **Добавлено сверх A18.1.** Фоновые обновления и `snapd` я замаскировал, как делает `ci/vm.sh`.

## Среда
| Что | Значение |
|---|---|
| Машина | Ubuntu 24.04.5 LTS, x86-64, KVM, ядро 6.8.0-155, AMD Ryzen 9 8945HS, 6 vCPU, около 12 ГБ памяти |
| Rust | rustc 1.100.1 (20ddd0171 2026-11-25), cargo 1.100.1 (3acc79c0c), clippy 0.1.100, rustfmt 1.11.0, rustup 1.29.4 |
| Сумма описания канала | `5b7037ae…687d273`, совпала |
| Компоновщик | `cc` 13.3.0, GNU ld 2.42 |
| Пакеты | Снимок `20261213T000000Z`, четыре версии по A18.1. Всего добавлено 30, обновлено 0 |
| Список пакетов | 694 строки, SHA-256 `b1be530e…c25c39a` |

## Итоги T02

**14 именованных случаев** (О1 и О2 — обязательные остановки D):

| Ветвь | Первым применяет | Без остановки | О1 | О2 |
|---|---|---|---|---|
| COMMIT | A | ok | ok | ok |
| COMMIT | B | ok | ok | ok |
| ABORT по сроку | A | ok | ok | ok |
| ABORT по сроку | B | ok | ok | ok |
| ABORT по отказу | A | ok | — | — |
| ABORT по отказу | B | ok | — | — |

| Проверка | Ожидалось | Получено |
|---|---|---|
| Функций в списке / выполнено | 16 / 16 | 16 / 16, пропущено и отфильтровано 0 |
| Матрица остановок | 240 | 240 |
| Остановки процесса | 122 | 122 |
| Точечный повтор `t02_commit_a_first_o2 --exact` | 1 случай | 1 пройден, 15 отфильтровано |

Я прочитал `t02.rs`: тесты действительно проверяют следующее.
- **COMMIT:** остатки A и B 75 и 32, одно списание.
- **ABORT:** остатки 100 и 7, списаний нет.
- **В конце каждого случая:** связанных средств 0, один итог у D и по одному применению у A и B.
- **Записи A/B/D:** 2/2/4. Исключение — 8 случаев матрицы в ветви отказа, где A остановлена на подготовке: 1/2/3 в точках 1–3 и 2/2/3 в точке 4. Это совпадает с правилом A19.

**Весь workspace:** 541 тест пройден, 0 упавших и пропущенных. Число по каждой цели совпало с `ci/tests.txt`.

| Пакет | Тестов |
|---|---|
| `integration-tests` | 180 в библиотеке, 19 в `p0`, 16 в `t02` |
| `ledger` | 76 |
| `simulator` | 225 |
| `types` | 24 и 1 doc-тест |

**ДП-07:** 289 пар (принять 88, отказать 201), расхождений 0.

## Журнал команд
Все команды 26.12.2026, 20:05–20:10 UTC, **все с кодом 0**. «Сверки» означают: в выводе нет строк `warning`, `git status --porcelain` пуст.

```text
Клон (~/work)
001 git clone --filter=blob:none --no-checkout https://github.com/axelsheva/orvion orvion
002 git sparse-checkout set --no-cone '/*' '!/records/' '!/.beads/' && git checkout --detach ee5ab6c811ef8218e683c0f9a0614dc2a7df39aa
003 git rev-parse HEAD; git status --short; ls -a; ls docs/d2

Паспорт и пакеты
004 date; os-release; build.info; uname; systemd-detect-virt; lscpu; nproc; free; findmnt; locale; command -v cc gcc ld rustc cargo rustup
005 env | grep RUST/CARGO/CC; cloud-init status; ls ~/.cargo ~/.rustup
006 systemctl is-active (службы обновлений); pgrep apt; tail history.log
007 sudo systemctl mask --now apt-daily{,-upgrade}.{timer,service} unattended-upgrades.service snapd.{service,socket}
008 dpkg-query -W > packages.before
009 sudo apt-get update --snapshot 20261213T000000Z
010 sudo DEBIAN_FRONTEND=noninteractive apt-get install -y --no-install-recommends --snapshot 20261213T000000Z gcc=4:13.2.0-7ubuntu1 gcc-13=13.3.0-6ubuntu2~24.04.2 binutils=2.42-4ubuntu2.11 libc6-dev=2.39-0ubuntu8.13

Rust
011 curl -fsS https://static.rust-lang.org/dist/channel-rust-1.100.1.toml -o … && sha256sum -c
012 curl -fsS https://static.rust-lang.org/rustup/rustup-init.sh -o rustup-init.sh
013 sh rustup-init.sh -y --profile minimal --default-toolchain 1.100.1 -c clippy -c rustfmt
014 rustup --version; rustup show active-toolchain; cc --version; ld --version; поиск .cargo/config (нет)
015 версии 4 пакетов; packages.after и разница; копия 30 .deb и их SHA-256

Команды A18.1 (~/work/orvion, PATH с ~/.cargo/bin)
016 rustc -Vv
017 cargo --version
018 rustfmt --version
019 cargo clippy --version
020 построчная сверка четырёх версий с СБ1
021 cargo fetch --locked
022 сверка дерева
023 cargo metadata --locked --format-version 1 > metadata.json && python3 -I ci/graph.py < metadata.json
      -> пакетов 4, прямых связей 6, внешних пакетов 0, ошибок 0
024 cargo fmt --all -- --check                                   (вывода нет)
025 cargo build --workspace --locked
026–027 сверки
028 cargo clippy --workspace --all-targets --locked -- -D warnings
029–030 сверки
031 cargo test --locked -p integration-tests --test t02 -- --list        -> 16 tests
032 сверка warning
033 cargo test --locked -p integration-tests --test t02 -- --show-output -> 16 passed; 240; 122
034–035 сверки
036 cargo test --workspace --locked
037 сверка warning
038 python3 -I ci/tests.py < cmd9.out (копия вывода 036)         -> всего 541, ошибок 0
039 cargo test --locked -p integration-tests compare -- --show-output
040 сверка warning
041 grep '^ДП-07: пар [1-9]' 039.out
042 сверка дерева
043 cargo test --locked -p integration-tests --test t02 -- t02_commit_a_first_o2 --exact
044 сверка дерева
045 records/ и .beads/ отсутствуют; HEAD = ee5ab6c…; из неотслеживаемого только target/
```

Вне нумерации остались первичный осмотр машины, чтение документов, `ci/`, `scripts/` и `t02.rs`, служебные файлы журнала, `mkdir` и чтение самого журнала.

Полный текст команд лежит на машине в `~/log/commands.tsv`, выводы — в `~/log/NNN.out`, скачанные пакеты — в `~/log/debs/`.
