Ревизия `22317c5` собрана по A18.1 на машине СБ1, **T02 пройден в обеих ветвях, COMMIT и ABORT**. Все девять команд дали код 0, предупреждений нет, дерево и `Cargo.lock` не изменились.

`ci/vm.sh` я не запускал, а прошёл ручной путь из того же раздела. Сценарий упаковывает весь HEAD, и в госте развернулись бы `records/` и `.beads/`. Поэтому строки «ВСЁ СОВПАЛО» нет, и этот прогон не закрывает условие 8 выхода P0.

`records/` и `.beads/` я не открывал: клон на хосте и в госте частичный и разреженный (`--filter=blob:none`), их файлы не скачивались. На GitHub эти папки тоже не открывал.

## Итоги T02 (ORV-01)

`test result: ok. 16 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out`

| Ветвь | Именованные случаи | Итог | Остатки A и B | Списаний | Записи A/B/D |
|---|---:|---|---|---:|---|
| COMMIT | 6 из 6 | COMMIT | 75 и 32 | 1 | 2/2/4 |
| ABORT по сроку | 6 из 6 | ABORT | 100 и 7 | 0 | 2/2/4 |
| ABORT по отказу | 2 из 2 | ABORT | 100 и 7 | 0 | 2/2/4 |

- **Матрица остановок:** 240 случаев из 240.
- **Остановки процесса:** 122 из 122.
- **Особые случаи:** их 8, все в ветви отказа при остановке A на подготовке. В точках 1–3 записей 1/2/3, в точке 4 — 2/2/3, как описано в A19.
- **Откуда остатки и записи:** тест их не печатает. Значения в таблице взяты из проверок в `t02.rs`, которые прошли.

## Девять команд

| № | Команда | Результат |
|---:|---|---|
| 1 | версии `rustc`, `cargo`, `rustfmt`, `clippy` | совпали с таблицей СБ1 вместе с хешами и датами |
| 2 | `cargo fetch --locked` | код 0 |
| 3 | `cargo metadata` и `ci/graph.py` | 4 пакета, 6 прямых связей, 0 внешних пакетов |
| 4 | `cargo fmt --check` | код 0, вывода нет |
| 5 | `cargo build` | код 0 |
| 6 | `cargo clippy -D warnings` | код 0 |
| 7 | T02 `--list` | 16 функций |
| 8 | T02 `--show-output` | 16 из 16 |
| 9 | `cargo test --workspace` и `ci/tests.py` | пройден 541 тест, ошибок сверки 0 |

Дополнительно, как в `ci/check.sh`, запустил сверку ДП-07: 289 пар, принять 88, отказать 201, расхождений 0; элементов с испорченной парой 51.

## Среда

- **Образ:** Ubuntu 24.04 (в системе 24.04.5), выпуск 20261213, SHA-256 `ce8aacfc…c77e2` сверена до запуска.
- **Машина:** QEMU с KVM, 4 ядра, 8 ГиБ, диск 20 ГиБ, AMD Ryzen 9 8945HS, ядро 6.8.0-155. Хост — Debian 13, сам виртуальный (вложенная виртуализация).
- **Инструменты:** Rust 1.100.1, цель `x86_64-unknown-linux-gnu`, rustup 1.29.4, `cc` 13.3.0, `ld` 2.42, glibc 2.39. `RUSTFLAGS`, `CARGO_HOME` и `CARGO_TARGET_DIR` пустые.
- **Пакеты:** снимок `20261213T000000Z`, всего 694, SHA-256 списка `b1be530e…5c39a`.
- **`Cargo.lock`:** SHA-256 `224e88b4…e2c2aee`.

## Журнал команд

Все записанные команды завершились с кодом 0. Здесь они сокращены: без обёрток `ssh` и журнала.

```bash
# хост
sudo apt-get update && sudo apt-get install -y git
git clone --filter=blob:none --no-checkout https://github.com/axelsheva/orvion ~/orvion
git sparse-checkout set --no-cone "/*" "!/records/" "!/.beads/"
git checkout --detach 22317c57c8b91fd06a80534d4469bc1a2177b1e6
sudo apt-get install -y --no-install-recommends qemu-system-x86 qemu-utils cloud-image-utils openssh-client genisoimage
sudo usermod -aG kvm ubuntu
curl -fsS --retry 5 -O https://cloud-images.ubuntu.com/releases/noble/release-20261213/ubuntu-24.04-server-cloudimg-amd64.img
echo "ce8aacfc51dca2628edf87901336f21d0443bb9961d8523e727f33d76c2c77e2  ubuntu-24.04-server-cloudimg-amd64.img" | sha256sum -c
sg kvm -c "bash -ex up.sh"      # ssh-keygen, cloud-localds, qemu-img, qemu-system-x86_64, как в A18.1
# гость СБ1
cloud-init status --wait
sudo systemctl mask --now apt-daily.timer apt-daily-upgrade.timer apt-daily.service apt-daily-upgrade.service unattended-upgrades.service snapd.service snapd.socket
sudo apt-get update --snapshot 20261213T000000Z
sudo apt-get install -y --no-install-recommends --snapshot 20261213T000000Z gcc=4:13.2.0-7ubuntu1 gcc-13=13.3.0-6ubuntu2~24.04.2 binutils=2.42-4ubuntu2.11 libc6-dev=2.39-0ubuntu8.13
curl -fsS https://static.rust-lang.org/dist/channel-rust-1.100.1.toml -o channel.toml   # сумма 5b7037ae… сошлась
curl -fsS https://static.rust-lang.org/rustup/rustup-init.sh -o rustup-init.sh
sh rustup-init.sh -y --profile minimal --default-toolchain 1.100.1 -c clippy -c rustfmt
git clone / sparse-checkout / checkout --detach 22317c5…    # так же, как на хосте
. ~/.cargo/env
rustc -Vv; cargo --version; rustfmt --version; cargo clippy --version
cargo fetch --locked
cargo metadata --locked --format-version 1 > ~/out/03.json; python3 ci/graph.py < ~/out/03.json
cargo fmt --all -- --check
cargo build --workspace --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --locked -p integration-tests --test t02 -- --list
cargo test --locked -p integration-tests --test t02 -- --show-output
cargo test --workspace --locked; python3 ci/tests.py < ~/out/09
cargo test --locked -p integration-tests compare -- --show-output
sudo poweroff
```

## Пропуски, сбои и остаточный риск

- **Сбои:** сборка и тесты прошли без сбоев. Одна заминка на хосте: у пользователя не было доступа к `/dev/kvm`, исправил добавлением в группу `kvm`.
- **Отступление от A18.1:** вместо обычного `git clone` сделан частичный и разреженный.
- **Не делалось:** `project-ci`, сборка release, сравнение побайтно на двух машинах, набор из 1 000 seed, платный T02-FEE.
- **Проверка комплекта Rust:** сумму описания канала я сверил у отдельно скачанного файла, а `rustup` качает своё. Установленный комплект подтверждён четырьмя строками версий.

Полные материалы лежат на машине в `~/report/`:
- `journal.md` — команды с выводом. Команды разведки и чтения перечислены в начале без вывода.
- `out/` — вывод проверок.
- `packages.txt` — список пакетов гостя.
- `debs/` и `debs.sha256` — 30 скачанных пакетов и их суммы.

Образ сохранён в `~/sb1/`, виртуальная машина выключена. В репозиторий ничего не отправлялось.
