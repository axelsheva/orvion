# Журнал узла: хранилища и диск (проверено 2026-12-26)

Исходники тегов: ../src/. Ничего не собиралось и не запускалось; поведение выведено из кода и документации.

## Хранилища

### Версии, лицензии, компилятор
- SQLite 3.55.0 (2026-12-07), public domain (https://github.com/sqlite/sqlite/blob/version-3.55.0/LICENSE.md); C. rusqlite 0.44.0 (MIT, 2026-12-10), libsqlite3-sys 0.41.0 содержит 3.55.0; bundled требует cc.
- redb 5.0.1 (2026-12-02), MIT/Apache-2.0, чистый Rust, MSRV 1.90. https://crates.io/crates/redb
- fjall 3.1.13 (2026-10-25), lsm-tree 3.1.10 (2026-08-30), MIT/Apache-2.0, Rust (default feature lz4 = lz4_flex, Rust).
- RocksDB 11.14.0 (2026-12-02), GPLv2 или Apache-2.0, C++. crate rocksdb 0.25.0 (2026-08-16) -> librocksdb-sys 0.19.0+11.8.1; нужны C++ компилятор и bindgen (libclang).
- LMDB 1.0.2 (2026-09-08), OpenLDAP Public License, C. heed 0.23.1 (MIT) вендорит НЕ 1.0, а форк meilisearch/lmdb@cd767228 с версией 0.9.70; lmdb-master-sys 0.2.6, нужен cc.
- sled 0.34.7 (2021-09-12), MIT/Apache-2.0, Rust. README: "beta", формат на диске изменится (https://github.com/spacejam/sled/blob/v0.34.7/README.md#L147-L150). 1.0 - только alpha.

### Фиксация, хвост, середина, контрольные суммы, fsync

SQLite
- WAL: FULL синхронизирует WAL на каждом commit; NORMAL - нет (https://sqlite.org/wal.html). EXTRA в WAL = FULL; в rollback FULL "not necessarily durable across a power loss", EXTRA синхронизирует каталог (https://sqlite.org/pragma.html#pragma_synchronous).
- fullfsync по умолчанию выключен; нужен на macOS, checkpoint_fullfsync отдельно (там же).
- WAL-восстановление останавливается на первом неверном кадре без ошибки: https://github.com/sqlite/sqlite/blob/version-3.55.0/src/wal.c#L1548-L1549. Значит порча принятого кадра неотличима от хвоста (вывод).
- Rollback journal: неверная cksum -> SQLITE_DONE (конец), src/pager.c#L2415-L2416; сумма слабая выборочная (pager_cksum, #L2308).
- Страницы БД без контрольных сумм по умолчанию (есть расширение cksumvfs - не проверялось).
- fsync error: Rebello ATC20: SQLite возвращает ошибку; в WAL после перезапуска приложения читает записи из page cache, которых может не быть на диске (FalseFailure) https://www.usenix.org/system/files/atc20-rebello.pdf
- Дефект: WAL-reset race, порча БД, 3.7.0-3.51.2, исправлен в 3.51.3 (бэкпорты 3.44.6, 3.50.7) https://sqlite.org/wal.html

redb
- По умолчанию 1PC+C: один fsync, проверка XXH3-128 при восстановлении, неполный primary откатывается на secondary: https://github.com/cberner/redb/blob/v5.0.1/docs/design.md#L339-L354. 2PC (set_two_phase_commit): два fsync; порча primary -> StorageError::Corrupted (src/tree_store/page_store/header.rs#L324-L335, src/db.rs#L1630-L1645).
- Следствие: при 1PC+C порча данных последнего принятого commit выглядит как незаконченный, repair молча откатывает (src/db.rs#L1648). Это вывод из кода.
- Чтения не проверяют контрольные суммы страниц: issue https://github.com/cberner/redb/issues/1334 закрыт not_planned. Проверка - check_integrity / set_check_integrity_on_open (CHANGELOG 5.0.1).
- Ошибка I/O защёлкивает базу: StorageError::PreviousIo (src/tree_store/page_store/cached_file.rs#L268). sync_data (file_backend/optimized.rs#L335) -> на macOS F_FULLFSYNC через std. Fsync родительского каталога при создании grep-ом не найден.
- Дефекты 2026: CHANGELOG (тихий откат commit после check_integrity; перечень фиксов порчи) https://github.com/cberner/redb/blob/v5.0.1/CHANGELOG.md

fjall
- Commit по умолчанию только в буфер ОС; durability через persist(SyncAll/SyncData). Ошибка persist отравляет БД (src/db.rs#L358).
- Хвост: любая ошибка декодирования UnexpectedEof/Other или не-Io -> молча обрезает файл по last_valid_pos (src/journal/reader.rs#L56-L80). Порча тега в середине = тихая потеря всего хвоста, включая принятые записи (вывод). Несовпадение суммы batch -> ошибка ChecksumMismatch (batch_reader.rs#L129). xxh3.
- Открытые: #358 рваный незаконченный хвост даёт ChecksumMismatch (ложная порча) https://github.com/fjall-rs/fjall/issues/358 ; #356 не синхронизируется каталог keyspaces/ https://github.com/fjall-rs/fjall/issues/356 ; #311 нет strict-режима, порча середины тихо теряет данные https://github.com/fjall-rs/fjall/issues/311 . Закрыт #329 (частичный batch после потери питания) https://github.com/fjall-rs/fjall/issues/329

RocksDB
- WriteOptions::sync=false по умолчанию; true ~ write+fdatasync (include/rocksdb/options.h#L2795-L2811).
- WALRecoveryMode (options.h#L412-L449), default kPointInTimeRecovery: молча останавливается на первой несогласованности. kAbsoluteConsistency - ошибка даже на хвосте; kTolerateCorruptedTailRecords - отказ открыть при порче не в хвосте; kSkipAny - пропуск. https://github.com/facebook/rocksdb/blob/v11.14.0/include/rocksdb/options.h#L412
- CRC32C на запись WAL (db/log_format.h#L56), контрольные суммы блоков SST.
- macOS: F_FULLFSYNC (env/io_posix.cc#L1608). Ошибка WAL I/O при paranoid_checks ставит bg_error, дальнейшие записи отвергаются (db/db_impl/db_impl_write.cc, WALIOStatusCheck).
- HISTORY.md 11.x: исправления потери данных и порчи https://github.com/facebook/rocksdb/blob/v11.14.0/HISTORY.md

LMDB (версия heed, 0.9.70)
- Copy-on-write, две meta-страницы; выбирается с большим txnid, без контрольной суммы (mdb.c#L4545-L4550) https://github.com/meilisearch/lmdb/blob/cd767228d31285a73af44f7fb15267e95d1df86f/libraries/liblmdb/mdb.c
- Страницы без контрольных сумм; порча середины обнаруживается только если ломает структуру. LMDB 1.0 добавил опциональные checksum/encryption (lmdb.h, mdb_env_set_checksum), heed 0.23.1 этого не берёт.
- Ошибка sync данных: commit -> fail, MDB_FATAL_ERROR не ставится (mdb.c#L4246-L4247); при ошибке записи meta - ставится (#L4522). Останавливать узел должно приложение. Rebello: false failure.
- macOS: F_FULLFSYNC (#L171). NOSYNC/NOMETASYNC ослабляют durability.
- Дефекты: ITS#10296 (fdatasync на macOS, исправлен 2025) ; жалобы на порчу в 1.0.0 (по поиску, не проверено).

sled
- На Linux flush = pwrite + sync_file_range, без flush кэша диска (src/pagecache/iobuf.rs#L728-L750) https://github.com/spacejam/sled/blob/v0.34.7/src/pagecache/iobuf.rs#L736 ; man: "does not provide any data integrity on systems with volatile disk write caches" https://man7.org/linux/man-pages/man2/sync_file_range.2.html
- Восстановление молча режет на torn batch / torn segment (iterator.rs#L105-L120, #L237). CRC32.
- Открытые issues: #1533 паника порчи после остановки контейнера, #1509, #1545 https://github.com/spacejam/sled/issues

Простой файл + граница: свойства задаёт наш код; см. рекомендацию. Две чередующиеся ячейки НЕ различают "рваная запись новой ячейки" и "порча подтверждённой новой ячейки": в обоих случаях берётся старая, и принятая группа выглядит как хвост (рассуждение, не источник).

## Диск

- Linux fsync сбрасывает и кэш диска; fdatasync не пишет ненужные метаданные; запись в каталоге требует fsync каталога: https://man7.org/linux/man-pages/man2/fsync.2.html
- Кэш записи, REQ_PREFLUSH/FUA: https://docs.kernel.org/block/writeback_cache_control.html
- ext4: data=ordered, barrier, data_err=abort, errors= https://docs.kernel.org/admin-guide/ext4.html . XFS: barrier опции удалены в 4.19 https://man7.org/linux/man-pages/man5/xfs.5.html ; отдельной гарантии fsync в документации XFS не найдено.
- Ошибка writeback сообщается один раз; следующий fsync успешен: https://docs.kernel.org/filesystems/vfs.html#handling-errors-during-writeback
- fsyncgate: PostgreSQL паникует; на Darwin буферы инвалидируются https://wiki.postgresql.org/wiki/Fsync_Errors
- Rebello: ext4/XFS помечают страницы чистыми, в кэше остаётся новое содержимое, на диске нет; Btrfs откатывает; XFS при сбое журнала выключает ФС; ext4 data=journal может сообщить ошибку на следующем вызове. https://www.usenix.org/system/files/atc20-rebello.pdf
- macOS fsync не сбрасывает кэш накопителя, возможна перестановка; нужен F_FULLFSYNC: man 2 fsync (локально) и https://developer.apple.com/library/archive/documentation/System/Conceptual/ManPages_iPhoneOS/man2/fsync.2.html
- Rust std 1.101.0: на Apple и sync_all, и sync_data = fcntl(F_FULLFSYNC); на Linux fsync / fdatasync; EINTR повторяется (cvt_r), фоллбэка нет: https://github.com/rust-lang/rust/blob/1.101.0/library/std/src/sys/fs/unix.rs#L1268-L1325
- fsync каталога: нужен на Linux (man выше). fjall #356 - пример пропуска. Для macOS прямого утверждения Apple не найдено.
- Секторы: SQLite по умолчанию считает запись сектора не атомарной, но предполагает powersafe overwrite https://sqlite.org/atomiccommit.html https://www.sqlite.org/psow.html . NVMe гарантирует атомарность при потере питания в пределах AWUPF (https://www.usenix.org/system/files/fast25-jeon.pdf, по результатам поиска); Linux RWF_ATOMIC только O_DIRECT и с поддержкой устройства https://docs.kernel.org/filesystems/ext4/atomic_writes.html . Общая гарантия атомарности 512/4096 для любого диска, в т.ч. virtio и Apple SSD: НЕ УСТАНОВЛЕНО.
- QEMU cache=writeback (default): запись завершена в page cache хоста, безопасно только при flush гостя; none: то же по writeback, но O_DIRECT; writethrough: flush каждой записи; unsafe игнорирует flush https://www.qemu.org/docs/master/system/qemu-manpage.html
- QEMU v11.2.0: flush гостя = qemu_fdatasync (block/file-posix.c#L1746; util/osdep.c#L614-L621). CONFIG_FDATASYNC требует _POSIX_SYNCHRONIZED_IO>0 (meson.build#L2781-L2788); в macOS SDK он -1 (unistd.h:139) -> fsync() без F_FULLFSYNC. Значит на хосте macOS flush гостя не доходит до носителя (вывод из трёх источников, не испытано). https://github.com/qemu/qemu/blob/v11.2.0/block/file-posix.c#L1736-L1766
- QEMU после ошибки fdatasync без O_DIRECT навсегда проваливает flush (тот же участок). Другие гипервизоры (Virtualization.framework и т.п.): не исследовались.
