# Компоненты подписи голоса и сеанса узлов

Перечень по [шагам 1–2 A12.2](../../../docs/d2/a12-protection.md#a12-2) для [ADR 0004](../../../docs/adr/0004-crypto-session.md#components). Источники и базы уязвимостей прочитаны 29 декабря 2026 года. Таблицы пакетов сверяет [`components.py`](components.py) с `Cargo.lock` стенда, сборкой Cargo и сборкой СБ2.

**Обновления у нас** по всем позициям ведёт ответственный за безопасность. Источник всех пакетов — crates.io. Архитектура сборки — Linux x86-64 и macOS ARM64, набор пакетов на них одинаков.

## Пакеты, которые собираются

| Пакет | Версия | Функции в стенде | Лицензия | Кто выпускает | Зачем | SHA-256 архива |
|---|---|---|---|---|---|---|
| `aws-lc-rs` | 1.20.0 | alloc, aws-lc-sys, prebuilt-nasm, unstable | ISC AND (Apache-2.0 OR ISC) | AWS | подпись, хеш, случайность | `2dbbdc8722ddc7f6da71858a981715a41419aec33c97fee383567cece1b67ba8` |
| `aws-lc-sys` | 0.48.0 | prebuilt-nasm, unstable | ISC AND (Apache-2.0 OR ISC) AND Apache-2.0 AND MIT AND BSD-3-Clause AND (Apache-2.0 OR ISC OR MIT) AND (Apache-2.0 OR ISC OR MIT-0) | AWS | AWS-LC 5.16.0: код C и ассемблера | `82ec955e13eec806cd038e664fd67b891ed5df90d973b525ce6b61464f0e2563` |
| `rustls` | 0.23.49 | aws-lc-rs, aws_lc_rs, std | Apache-2.0 OR ISC OR MIT | Команда rustls | сеанс TLS 1.3 | `4f50569e424c72a5b49c9f321ca3ecde65f8eb362d4e4c97d651575eb6bec11f` |
| `rustls-webpki` | 0.103.17 | alloc, aws-lc-rs, std | ISC | Команда rustls | проверка подписи рукопожатия | `e3a0760a887c14823fca5a1c970b01d47c328c696c0c64829d1df50e8f853fd5` |
| `rustls-pki-types` | 1.16.0 | alloc, default, std | MIT OR Apache-2.0 | Команда rustls | типы ключей | `102f35f7de7b06d8c61f1cff6592f5253e0dea431c74867aad5dfd70f44663fb` |
| `untrusted` | 0.9.0 | — | ISC | Brian Smith | разбор чужих байтов в `rustls-webpki` | `8ecb6da28b8a351d773b68d5825ac39017e680750f980f3a1a85cd8dd28a47c1` |
| `subtle` | 2.6.1 | — | BSD-3-Clause | dalek-cryptography | сравнение за постоянное время в `rustls` | `13c2bddecc57b384dee18652358fb23172facb8a2c51ccc10d74c157bdea3292` |
| `zeroize` | 1.9.2 | alloc, default | Apache-2.0 OR MIT | RustCrypto | стирание секретов | `85ccff8a4805aba1eaa4cd4afcd49f7557dd2cf5fd79ffc37f8959466effc5aa` |
| `once_cell` | 1.21.4 | alloc, race, std | MIT OR Apache-2.0 | matklad | однократная инициализация в `rustls` | `9f7c3e4beb33f85d45ae3e3a1792185706c8e16d043238c593331cc7cd313b50` |
| `cc` | 1.16.0 | parallel | MIT OR Apache-2.0 | Команда Rust | сборка: вызывает компилятор C | `7739e4728d64ba8d226aaa7b43327ae0f9c96845bd55e846e2611132900b3be4` |
| `jobserver` | 0.1.36 | — | MIT OR Apache-2.0 | Команда Rust | сборка: число потоков | `a1cd2b3c7d559deea925c21c9ec750b70fccb124d77d9d66bdaad54796a61be2` |
| `libc` | 0.2.192 | default, std | MIT OR Apache-2.0 | Команда Rust | сборка: вызовы ОС | `8cccbe505377e09edd634cc071be482879f2a2c6e8503a71693da34dba924308` |
| `find-msvc-tools` | 0.1.18 | — | MIT OR Apache-2.0 | Команда Rust | сборка: Windows | `4bdf85a5bc8b49a7a104626cda0d7687a65acf630529b5486b88f92a0d1160c1` |
| `shlex` | 2.0.1 | default, std | MIT OR Apache-2.0 | comex | сборка: разбор флагов | `f8fadd59c855ef2080decdef8ff161eb6661b86933c9d82e5ba29dc602a55aba` |
| `cmake` | 0.1.58 | — | MIT OR Apache-2.0 | Команда Rust | сборка: запасной путь | `c0f78a02292a74a88ac736019ab962ece0bc380e3f977bf72e376c5d78ff0678` |
| `dunce` | 1.0.5 | — | CC0-1.0 OR MIT-0 OR Apache-2.0 | Kornel Lesiński | сборка: пути Windows | `92773504d58c093f6de2459af4af33faa518c13451eb8f2b5698ed3d36e7c813` |
| `pkg-config` | 0.3.34 | — | MIT OR Apache-2.0 | Команда Rust | сборка: поиск системного AWS-LC, выключен | `f6b464fbc74e149a392436b17d523f769e057cb6877f6a5c4618bc6f11800548` |

**Отличие от СБ2 одно.** `rustls` включает у `aws-lc-rs` и `aws-lc-sys` функцию `prebuilt-nasm`: готовые объектные файлы для Windows. В Linux и macOS она ничего не меняет. Её внесёт в `ci/external.txt` orvion-x09.22 вместе с `rustls`.

**Нет в СБ2** шести пакетов сеанса: `rustls`, `rustls-webpki`, `rustls-pki-types`, `untrusted`, `subtle`, `once_cell`. Их добавит та же задача. До этого сборка узла сеанса не содержит.

## Пакеты, которые есть только в Cargo.lock

Они нужны другим системам или выключенным функциям. Код в программу не попадает. `ring` — запасная криптография `rustls-webpki`, она выключена.

| Пакет | Версия | Лицензия | SHA-256 архива |
|---|---|---|---|
| `cfg-if` | 1.0.5 | MIT OR Apache-2.0 | `4e7648175b45a9a48536d676f68d918270699102aa8dab5496df06904c914600` |
| `getrandom` | 0.2.17 | MIT OR Apache-2.0 | `ff2abc00be7fca6ebc474524697ae276ad847ad0a6b3faa4bcb027e9a4614ad0` |
| `getrandom` | 0.4.4 | MIT OR Apache-2.0 | `5f75376cdd048a779756122d303fbc591883b726d51683b0d6f681990d188f3f` |
| `r-efi` | 7.2.0 | MIT OR Apache-2.0 OR LGPL-2.1-or-later | `985ede7b27e96936c369ba18787c9178af0ef38d130792fc88e936242a7071c4` |
| `ring` | 0.17.14 | Apache-2.0 AND ISC | `a4689e6c2294d81e88dc6261c768b63bc4fcdb852be6d1352498b114f61383b7` |
| `wasi` | 0.11.1+wasi-snapshot-preview1 | Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT | `ccf3ec651a847eb01de73ccad15eb7d99f80485de043efb2f370cd654f4ea44b` |
| `windows-sys` | 0.52.0 | MIT OR Apache-2.0 | `282be5f36a8ce781fad8c8ae18fa3f9beff57ec1b52cb3de0789201425d9a33d` |
| `windows-targets` | 0.52.6 | MIT OR Apache-2.0 | `9b724f72796e036ab90c1021d4780d4d3d648aca59e491e6b98e725b84e99973` |
| `windows_aarch64_gnullvm` | 0.52.6 | MIT OR Apache-2.0 | `32a4622180e7a0ec044bb555404c800bc9fd9ec262ec147edd5989ccd0c02cd3` |
| `windows_aarch64_msvc` | 0.52.6 | MIT OR Apache-2.0 | `09ec2a7bb152e2252b53fa7803150007879548bc709c039df7627cabbd05d469` |
| `windows_i686_gnu` | 0.52.6 | MIT OR Apache-2.0 | `8e9b5ad5ab802e97eb8e295ac6720e509ee4c243f69d781394014ebfe8bbfa0b` |
| `windows_i686_gnullvm` | 0.52.6 | MIT OR Apache-2.0 | `0eee52d38c090b3caa76c563b86c3a4bd71ef1a819287c19d586d7334ae8ed66` |
| `windows_i686_msvc` | 0.52.6 | MIT OR Apache-2.0 | `240948bc05c5e7c6dabba28bf89d89ffce3e303022809e73deaefe4f6ec56c66` |
| `windows_x86_64_gnu` | 0.52.6 | MIT OR Apache-2.0 | `147a5c80aabfbf0c7d901cb5895d1de30ef2907eb21fbbab29ca94c5b08b1a78` |
| `windows_x86_64_gnullvm` | 0.52.6 | MIT OR Apache-2.0 | `24d5b23dc417412679681396f2b49f3de8c1473deb516bd34410872eff51ed0d` |
| `windows_x86_64_msvc` | 0.52.6 | MIT OR Apache-2.0 | `589f6da84c646204747d1270a2a5661ea66ed1cced2631d546fdfb155959f9ec` |

## Исправления и сроки

| Что | Известные уязвимости | Срок сопровождения | Предложение по риску |
|---|---|---|---|
| `aws-lc-sys` 0.48.0, AWS-LC 5.16.0 | [RustSec](https://rustsec.org/packages/aws-lc-sys.html): все закрыты с 0.39.0. [Бюллетени AWS-LC](https://github.com/aws/aws-lc/security/advisories): последний, CVE-2026-134056, закрыт в 5.7.0 | Нет данных: AWS срок не объявил, искали в README и SECURITY обоих репозиториев | Принять. У AWS-LC вышла 5.19.0, а пакета Rust с ней ещё нет. Правок уязвимостей в ней не названо |
| `aws-lc-rs` 1.20.0 | Записей в RustSec нет | Нет данных: то же | Принять. Это последний выпуск |
| `rustls` 0.23.49 | [RustSec](https://rustsec.org/packages/rustls.html): все закрыты с 0.23.46 | [Правило команды](https://github.com/rustls/rustls/blob/main/SECURITY.md): исправления для веток, первый выпуск которых моложе двух лет. Ветка 0.23 вышла 29 февраля 2024 года | **Главный риск.** По букве правила срок вышел в феврале 2026 года. На деле 0.23.49 вышла 11 декабря 2026 года, а у 0.24.0 есть только предварительные выпуски. Принять для P1 с коротким сроком пересмотра |
| `rustls-webpki` 0.103.17 | [RustSec](https://rustsec.org/packages/rustls-webpki.html): все закрыты с 0.103.16 | [То же правило](https://github.com/rustls/webpki/blob/main/SECURITY.md). Ветка 0.103 вышла 24 февраля 2025 года, её срок — февраль 2027 года | Принять, пересмотреть до 24 февраля 2027 года |
| `once_cell`, `untrusted`, `shlex` | RustSec: старые записи, закрыты с 1.0.1, 0.6.2 и 1.3.0 | Нет данных: в репозиториях срока нет | Принять. Код мал, версии закреплены |
| Остальные пакеты | Записей в RustSec нет | Нет данных: то же | Принять. Пакеты сборки в программу не входят |

«Записей нет» значит, что страницы пакета в базе нет. Это не доказательство, что ошибок нет.

## Система и средства сборки

| Что | Версия | Источник и лицензия | Исправления и срок |
|---|---|---|---|
| Компилятор Rust | 1.100.1, [СБ2](../../../docs/d2/a18-development.md#toolchain) | Rust, MIT или Apache-2.0 | Исправляют только свежий выпуск. Новая версия — новая редакция сборки |
| `gcc-13` | 13.3.0-6ubuntu2~24.04.2 | Ubuntu 24.04, GPL-3.0 с исключением | [Ветка GCC 13 закрыта](https://gcc.gnu.org/gcc-13/) авторами. Пакет ведёт Ubuntu [до мая 2029 года](https://ubuntu.com/about/release-cycle) |
| `libc6-dev`, `glibc` | 2.39-0ubuntu8.13 | Ubuntu 24.04, LGPL-2.1 | То же |
| Ядро Linux сборки | 6.8.0-155-generic | Ubuntu 24.04, GPL-2.0 | То же |
| Компилятор C на macOS | Apple clang 21.0.0: сборка 2100.3.34.2 на машине 5, 2100.4.1.1 на машине 4 | Инструменты Xcode, лицензия Apple | Нет данных: искали на [странице выпусков безопасности Apple](https://support.apple.com/en-us/100100), срока там нет. Принять для P1, обновлять вместе с Xcode, пересмотреть до P3 |
| `libSystem`, библиотека C в macOS | 1359.40.3 на машинах 4 и 5, спросили у работающей системы | Часть macOS, лицензия macOS | Срок и риск — у [систем машин](#machines). Отдельного файла на диске нет, поэтому нет и суммы: библиотека лежит в общем кэше системы, а его целостность держит подпись системного тома Apple |
| OpenSSL, только в проверках | 3.5.10 | Homebrew, Apache-2.0 | Ветка 3.5 [до 8 апреля 2030 года](https://openssl-library.org/policies/releasestrat/). Вышла 3.5.11, в ней [уязвимости только низкой важности](https://openssl-library.org/news/vulnerabilities-3.5/) |
| Go, только в проверках | 1.27.5 | Homebrew, BSD-3-Clause | Исправляют две последние ветки, 1.27 среди них |

Контрольные суммы пакетов Ubuntu задаёт снимок архива `20261213T000000Z`, подпись проверяет `apt`. Для программ из Homebrew сумму не записывали: в узел они не входят.

<a id="machines"></a>

**Системы машин стенда P1.** Узел подключает библиотеку C той машины, где работает.

| Машина | Система | Ядро | Библиотека C | Срок |
|---|---|---|---|---|
| 1 | Debian 12 | 6.1.0-58 | glibc 2.36 | Обычная поддержка кончилась в июле 2026 года. [Долгая](https://www.debian.org/releases/) — до 30 июня 2028 года |
| 2 | Ubuntu 26.04 | 7.0.0-48 | glibc 2.43 | До мая 2031 года |
| 3 | Debian 13 | 6.12.113 | glibc 2.41 | До 9 августа 2028 года, долгая — до 30 июня 2030 года |
| 4 | macOS 27.2.1 | Darwin 27.2.0 | libSystem 1359.40.3 | Нет данных: Apple срока не публикует, искали на [странице выпусков безопасности](https://support.apple.com/en-us/100100). Последний выпуск — 27.3.1 от 21 декабря 2026 года. Принять для P1 после обновления до него |
| 5 | macOS 27.3.1 | Darwin 27.3.0 | libSystem 1359.40.3 | Нет данных: искали там же. Принять для P1: выпуск последний. Новый ставить, когда он выйдет |

**Аппаратных служб** для ключей нет: ключи лежат в файлах, [ADR 0004](../../../docs/adr/0004-crypto-session.md#keys).

## Стандарты

Профиль и образцы — в [таблице ADR 0004](../../../docs/adr/0004-crypto-session.md#second). `draft-ietf-tls-mldsa-06` на 29 декабря стоит [в очереди на выпуск RFC](https://datatracker.ietf.org/doc/draft-ietf-tls-mldsa/), номера RFC ещё нет.
