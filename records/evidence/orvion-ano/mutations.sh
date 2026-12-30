#!/bin/bash
# Намеренные ошибки в заготовке части, набор orvion-cbb и четыре новые в конце: каждая должна уронить тест. mut.sh <папка дерева> <папка сборки>
set -u
src=$1; work=$2; mkdir -p "$work"; tree=$work/tree; export CARGO_TARGET_DIR=$work/target CARGO_NET_OFFLINE=true CC=/usr/bin/cc AWS_LC_SYS_USE_SYSTEM=0 CARGO_BUILD_JOBS=2
try() { # название файл старое новое
  mkdir -p "$tree"; rsync -a --no-times --delete --exclude .git --exclude .local --exclude target "$src/" "$tree/"
  python3 - "$tree/$2" "$3" "$4" <<'PY'
import sys
f, old, new = sys.argv[1:]
t = open(f, encoding="utf-8").read()
assert t.count(old) == 1, (t.count(old), old)
open(f, "w", encoding="utf-8").write(t.replace(old, new))
PY
  [ $? = 0 ] || { echo "СТОП: $1"; exit 1; }
  (cd "$tree" && nice -n 10 cargo test --locked --offline -q -p store -p votes -- --skip answered_groups --skip every_damaged --skip two_journals) > "$work/last.txt" 2>&1
  code=$?
  cp "$work/last.txt" "$work/last-$1.txt" 2>/dev/null
  if grep -q "error\[E\|could not compile" "$work/last.txt"; then echo "НЕ СОБРАНО: $1"; elif [ $code = 0 ]; then echo "УЦЕЛЕЛА: $1"; else echo "поймана: $1 — $(grep -oE '^    tests::[a-z_]+' "$work/last.txt" | sort -u | tr -d '\n')"; fi
}
L=crates/store/src/lib.rs D=crates/store/src/disk.rs
# Контроль: замена на тот же текст, тесты обязаны пройти.
try control $L 'const SPARE: &str = "part.tmp";' 'const SPARE: &str = "part.tmp"; '
try start-keeps-spare $L 'if names.iter().any(|name| name == SPARE) {' 'if names.iter().any(|name| name == SPARE && size_of::<D>() == 0) {'
try clean-removes-live-spare $L 'name == TEMPORARY || number_of' 'name == TEMPORARY || name == SPARE || number_of'
try no-directory-sync $L '        self.disk.rename(SPARE, &part_name(part))?;
        self.disk.sync_dir()?;' '        self.disk.rename(SPARE, &part_name(part))?;'
try no-rename $L '        self.disk.rename(SPARE, &part_name(part))?;' ''
try full-disk-is-disk-error $L 'ErrorKind::StorageFull => Error::Full(error),' 'ErrorKind::StorageFull => Error::Disk(error),'
try drop-does-not-wait $D '        let _ = self.finish();' '        drop(self.spare.take());'
try thread-error-is-lost $D '.map_err(|_| io::Error::other("поток заготовки упал"))??;' '.map_err(|_| io::Error::other("поток заготовки упал"))?.or_else(|_| File::open(self.path.join(name)))?;'
try short-spare $D 'create(&path, &vec![0; size]).inspect_err' 'create(&path, &vec![0; size - 1]).inspect_err'
try foreign-file-removed $D 'if error.kind() != io::ErrorKind::AlreadyExists {' 'if error.kind() != io::ErrorKind::NotFound {'
try pause-not-interrupted $D '        drop(hurry);
        Some(spare.join())' '        let joined = spare.join();
        drop(hurry);
        Some(joined)'
try no-pause $D '                let _ = wait.recv_timeout(delay);' '                let _ = (&wait, delay);'
try same-pause $D 'RandomState::new().hash_one(()) % limit.max(1)' '7 % limit.max(1)'
try prepare-without-pause $D 'let delay = self.delay(Instant::now());' 'let delay = Duration::ZERO;'
try delay-forgets-time $D 'let before = self.prepared_at.replace(now);' 'let before = self.prepared_at;'
