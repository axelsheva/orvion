//! Один каталог журнала: настоящие файлы или модель диска в тестах.

use std::collections::HashMap;
use std::fs::{self, File, OpenOptions, TryLockError};
use std::hash::{BuildHasher, RandomState};
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Sender, channel};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

/// Действия с файлами, из которых складывается порядок ADR 0003. Имя — имя файла в каталоге.
pub trait Disk {
    fn list(&self) -> io::Result<Vec<String>>;
    fn read(&self, name: &str) -> io::Result<Vec<u8>>;
    /// Ровно `length` байтов с места `at`.
    fn read_at(&self, name: &str, at: u64, length: usize) -> io::Result<Vec<u8>> {
        let bytes = self.read(name)?;
        let found = bytes.get(at as usize..).and_then(|rest| rest.get(..length));
        found
            .map(<[u8]>::to_vec)
            .ok_or_else(|| io::ErrorKind::UnexpectedEof.into())
    }
    /// Создать новый файл, записать и зафиксировать его. Имя в каталоге фиксирует [`Disk::sync_dir`].
    fn create(&mut self, name: &str, bytes: &[u8]) -> io::Result<()>;
    /// Записать байты в существующий файл. На диск их переносит [`Disk::sync`].
    fn write(&mut self, name: &str, at: u64, bytes: &[u8]) -> io::Result<()>;
    fn sync(&mut self, name: &str) -> io::Result<()>;
    fn sync_dir(&mut self) -> io::Result<()>;
    fn rename(&mut self, from: &str, to: &str) -> io::Result<()>;
    fn remove(&mut self, name: &str) -> io::Result<()>;
    /// Начать готовить новый файл из `size` нулей, не задерживая вызвавшего. Ошибку вернёт [`Disk::prepared`].
    fn prepare(&mut self, _name: &str, _size: usize) {}
    /// Дождаться файла из `size` нулей. Он зафиксирован, его имя в каталоге — ещё нет.
    fn prepared(&mut self, name: &str, size: usize) -> io::Result<()> {
        self.create(name, &vec![0; size])
    }
}

/// Создать новый файл, записать и зафиксировать.
fn create(path: &Path, bytes: &[u8]) -> io::Result<File> {
    let mut file = File::create_new(path)?;
    file.write_all(bytes)?;
    file.sync_all()?;
    Ok(file)
}

/// Самая долгая задержка заготовки: после простоя нагрузка может прийти сразу.
const LONGEST: Duration = Duration::from_secs(10);

/// Случайная задержка, меньше половины времени, за которое заполнилась прошлая часть.
/// Журналы одной машины меняют части вместе. Без неё все заготовки пошли бы на диск в один миг.
pub(crate) fn pause(filled: Duration) -> Duration {
    let limit = (filled / 2).min(LONGEST).as_micros() as u64;
    Duration::from_micros(RandomState::new().hash_one(()) % limit.max(1))
}

/// Каталог на настоящем диске. Пока он открыт, другой писатель его не откроет.
pub struct Dir {
    path: PathBuf,
    folder: File,
    /// Файл и каталог держат открытыми: ошибку фоновой записи ОС сообщает тому, кто открыл их раньше неё.
    open: HashMap<String, File>,
    /// Поток, который готовит файл. Закрытый канал прерывает его задержку.
    spare: Option<(Sender<()>, JoinHandle<io::Result<File>>)>,
    /// Когда начали прошлую заготовку.
    prepared_at: Option<Instant>,
    _lock: File,
}

/// Файл блокировки. Журналу он не виден.
const LOCK: &str = "lock";

impl Dir {
    /// Новый каталог. Если он уже есть — ошибка.
    pub fn create(path: &Path) -> io::Result<Self> {
        fs::create_dir(path)?;
        let parent = path.parent().filter(|parent| *parent != Path::new(""));
        File::open(parent.unwrap_or(Path::new(".")))?.sync_all()?;
        Self::open(path)
    }

    pub fn open(path: &Path) -> io::Result<Self> {
        let lock = OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .open(path.join(LOCK))?;
        lock.try_lock().map_err(|error| match error {
            TryLockError::Error(error) => error,
            TryLockError::WouldBlock => io::ErrorKind::WouldBlock.into(),
        })?;
        Ok(Self {
            path: path.into(),
            folder: File::open(path)?,
            open: HashMap::new(),
            spare: None,
            prepared_at: None,
            _lock: lock,
        })
    }

    /// Задержка заготовки, которую начинают в этот миг. У первой её нет.
    pub(crate) fn delay(&mut self, now: Instant) -> Duration {
        let before = self.prepared_at.replace(now);
        before.map_or(Duration::ZERO, |before| pause(now - before))
    }

    /// Готовить файл в другом потоке после задержки.
    pub(crate) fn prepare_after(&mut self, delay: Duration, name: &str, size: usize) {
        let path = self.path.join(name);
        let (hurry, wait) = channel();
        // Поток не начался — файл создаст `prepared`.
        self.spare = thread::Builder::new()
            .spawn(move || {
                let _ = wait.recv_timeout(delay);
                create(&path, &vec![0; size]).inspect_err(|error| {
                    // Остаток держал бы место, которое нужно снимку и запуску. Чужой файл не трогают.
                    if error.kind() != io::ErrorKind::AlreadyExists {
                        let _ = fs::remove_file(&path);
                    }
                })
            })
            .ok()
            .map(|thread| (hurry, thread));
    }

    /// Прервать задержку и дождаться потока.
    fn finish(&mut self) -> Option<thread::Result<io::Result<File>>> {
        let (hurry, spare) = self.spare.take()?;
        drop(hurry);
        Some(spare.join())
    }

    fn file(&mut self, name: &str) -> io::Result<&mut File> {
        if !self.open.contains_key(name) {
            let file = OpenOptions::new().write(true).open(self.path.join(name))?;
            self.open.insert(name.into(), file);
        }
        self.open
            .get_mut(name)
            .ok_or_else(|| io::ErrorKind::NotFound.into())
    }
}

impl Disk for Dir {
    fn list(&self) -> io::Result<Vec<String>> {
        let mut names = Vec::new();
        for entry in fs::read_dir(&self.path)? {
            // Имя не в UTF-8 дал не журнал.
            if let Ok(name) = entry?.file_name().into_string()
                && name != LOCK
            {
                names.push(name);
            }
        }
        Ok(names)
    }

    fn read(&self, name: &str) -> io::Result<Vec<u8>> {
        fs::read(self.path.join(name))
    }

    fn read_at(&self, name: &str, at: u64, length: usize) -> io::Result<Vec<u8>> {
        let mut file = File::open(self.path.join(name))?;
        file.seek(SeekFrom::Start(at))?;
        let mut bytes = vec![0; length];
        file.read_exact(&mut bytes)?;
        Ok(bytes)
    }

    fn create(&mut self, name: &str, bytes: &[u8]) -> io::Result<()> {
        let file = create(&self.path.join(name), bytes)?;
        self.open.insert(name.into(), file);
        Ok(())
    }

    fn write(&mut self, name: &str, at: u64, bytes: &[u8]) -> io::Result<()> {
        let file = self.file(name)?;
        file.seek(SeekFrom::Start(at))?;
        file.write_all(bytes)
    }

    fn sync(&mut self, name: &str) -> io::Result<()> {
        self.file(name)?.sync_data()
    }

    fn sync_dir(&mut self) -> io::Result<()> {
        self.folder.sync_all()
    }

    fn rename(&mut self, from: &str, to: &str) -> io::Result<()> {
        self.open.remove(from);
        self.open.remove(to);
        fs::rename(self.path.join(from), self.path.join(to))
    }

    fn remove(&mut self, name: &str) -> io::Result<()> {
        self.open.remove(name);
        fs::remove_file(self.path.join(name))
    }

    fn prepare(&mut self, name: &str, size: usize) {
        let delay = self.delay(Instant::now());
        self.prepare_after(delay, name, size);
    }

    fn prepared(&mut self, name: &str, size: usize) -> io::Result<()> {
        let Some(spare) = self.finish() else {
            return self.create(name, &vec![0; size]);
        };
        let file = spare.map_err(|_| io::Error::other("поток заготовки упал"))??;
        self.open.insert(name.into(), file);
        Ok(())
    }
}

/// Блокировку снимают после потока: иначе он писал бы в каталог следующего писателя.
impl Drop for Dir {
    fn drop(&mut self) {
        let _ = self.finish();
    }
}
