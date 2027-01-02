//! Журнал узла на диске: docs/adr/0003-node-journal-root.md. Байты и имена файлов: docs/d2/format.md#node-journal.
//!
//! Действие, которое пишет на диск, забирает журнал и возвращает его только при успехе.
//! Поэтому после ошибки записи или фиксации писать и отвечать уже нечем: процесс завершают.

mod disk;

#[cfg(test)]
mod model;
#[cfg(test)]
mod tests;

pub use disk::{Dir, Disk};

use format::node::{Boundary, Frame};
use format::record::{Hash, Number, Version};
use format::{Coded, Kind, Num, Refusal, read, write};
use std::io::{self, ErrorKind};
use std::marker::PhantomData;

/// Каждая группа начинается с нового блока.
const BLOCK: usize = 4_096;
/// Часть журнала.
const PART: usize = 16_777_216;
/// Рамка записи без данных: длина, номер, код и хеш.
const FRAME: usize = 4 + 8 + 1 + 32;
const COPIES: [&str; 2] = ["boundary-a", "boundary-b"];
const BOUNDARY: usize = 170;
const PARTS: &str = "part-";
const SNAPSHOTS: &str = "snapshot-";
const TEMPORARY: &str = "snapshot.tmp";
/// Следующая часть, пока её готовят.
const SPARE: &str = "part.tmp";

#[derive(Debug)]
pub enum Error {
    /// Журнал утрачен: принятое не доказать. Файлы не тронуты.
    Lost(&'static str),
    /// Ошибка записи, фиксации, переименования или удаления. Результат неизвестен, повторять нельзя.
    Disk(io::Error),
    /// Диск не ответил на чтение файла или каталога. Принятое цело, это не утрата.
    Unread(io::Error),
    /// Новой части не хватило места. Принятое цело: место освобождают и открывают журнал заново.
    Full(io::Error),
    /// Неверный вызов. На диск ничего не писали, но журнал надо открыть заново.
    Refused(&'static str),
}

impl From<io::Error> for Error {
    fn from(error: io::Error) -> Self {
        Self::Disk(error)
    }
}

impl From<Refusal> for Error {
    fn from(_: Refusal) -> Self {
        Self::Refused("число вне предела")
    }
}

/// Где лежит запись: по нему её читают снова.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Place {
    /// Номер части.
    pub part: u64,
    at: usize,
    length: usize,
    /// Хеш записи перед ней.
    before: Hash,
}

/// Открытый журнал. `D` — данные записи: [`format::node::NodeData`] или [`format::votes::VoteData`].
pub struct Journal<D, S> {
    disk: S,
    /// Последняя граница. У новой пустой части место конца уже её, но на диске такой границы нет.
    boundary: Boundary,
    /// Нужные части и хеш записи перед каждой.
    parts: Vec<(u64, Hash)>,
    /// Место последней записи.
    last: Option<Place>,
    size: usize,
    data: PhantomData<D>,
}

fn part_name(part: u64) -> String {
    format!("{PARTS}{part:012}")
}

fn snapshot_name(height: u64) -> String {
    format!("{SNAPSHOTS}{height:012}")
}

/// Номер из имени, которое дала одна из функций выше.
fn number_of(name: &str, prefix: &str) -> Option<u64> {
    name.strip_prefix(prefix)?.parse().ok()
}

/// Где начнётся запись, если прежняя кончилась на `at`: длина обязана поместиться в блок.
fn record_start(at: usize) -> usize {
    if BLOCK - at % BLOCK < 4 {
        at.next_multiple_of(BLOCK)
    } else {
        at
    }
}

fn is_zero(bytes: &[u8]) -> bool {
    bytes.iter().all(|byte| *byte == 0)
}

/// Копия границы. `None` — не читается.
fn copy(disk: &impl Disk, name: &str) -> io::Result<Option<Boundary>> {
    match disk.read(name) {
        Ok(bytes) => Ok(read::<Boundary>(&bytes)
            .ok()
            .filter(|boundary| boundary.hash == boundary.expected_hash())),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error),
    }
}

/// Какую границу принять и с какой копии начать починку: таблица запуска ADR 0003.
fn choose(
    a: io::Result<Option<Boundary>>,
    b: io::Result<Option<Boundary>>,
) -> Result<(Boundary, [&'static str; 2]), Error> {
    let [first, second] = COPIES;
    match (a, b) {
        (Ok(Some(a)), Ok(Some(b))) => {
            if a == b {
                Ok((a, [second, first]))
            } else if a.journal == b.journal && a.group.get() == b.group.get() + 1 {
                Ok((a, [first, second]))
            } else {
                Err(Error::Lost("копии границы противоречат друг другу"))
            }
        }
        (Ok(Some(a)), _) => Ok((a, [second, first])),
        (_, Ok(Some(b))) => Ok((b, [first, second])),
        // Диск не ответил, и целой копии нет: это ещё не утрата.
        (Err(error), _) | (_, Err(error)) => Err(Error::Unread(error)),
        (Ok(None), Ok(None)) => Err(Error::Lost("обе копии границы не читаются")),
    }
}

impl<D: Coded + Clone, S: Disk> Journal<D, S>
where
    Frame<D>: Kind,
{
    /// Создать журнал в пустом каталоге. `number` — 32 случайных байта.
    ///
    /// Журнал есть, когда функция вернула его. После сбоя раньше каталог бросают и создают новый.
    pub fn create(disk: S, number: Hash) -> Result<Self, Error> {
        Self::create_sized(disk, number, PART)
    }

    /// Другая длина части нужна только тестам: с 16 МиБ перебор сбоев не кончится.
    #[doc(hidden)]
    pub fn create_sized(mut disk: S, number: Hash, size: usize) -> Result<Self, Error> {
        if !disk.list().map_err(Error::Unread)?.is_empty() {
            return Err(Error::Refused("каталог не пуст"));
        }
        let mut boundary = Boundary {
            version: Version,
            journal: number,
            group: Num::new(0)?,
            last: Num::new(0)?,
            last_hash: number,
            end_file: Num::new(1)?,
            end_place: Num::new(0)?,
            first_file: Num::new(1)?,
            before_first: number,
            hash: [0; 32],
        };
        boundary.hash = boundary.expected_hash();
        disk.create(&part_name(1), &vec![0; size])?;
        for name in COPIES {
            disk.create(name, &write(&boundary))?;
        }
        disk.sync_dir()?;
        disk.prepare(SPARE, size);
        Ok(Self {
            disk,
            boundary,
            parts: vec![(1, number)],
            last: None,
            size,
            data: PhantomData,
        })
    }

    /// Открыть журнал после любой остановки. `number` — ожидаемый номер журнала, если он известен.
    ///
    /// `each` получает место и запись, по порядку. Верить им можно, только когда функция вернула журнал.
    pub fn open(disk: S, number: Option<Hash>, each: impl FnMut(Place, D)) -> Result<Self, Error> {
        Self::open_sized(disk, number, PART, each)
    }

    #[doc(hidden)]
    pub fn open_sized(
        disk: S,
        number: Option<Hash>,
        size: usize,
        mut each: impl FnMut(Place, D),
    ) -> Result<Self, Error> {
        let (boundary, order) = choose(copy(&disk, COPIES[0]), copy(&disk, COPIES[1]))?;
        if number.is_some_and(|number| number != boundary.journal) {
            return Err(Error::Lost("номер журнала не тот"));
        }
        let mut journal = Self {
            disk,
            parts: Vec::new(),
            last: None,
            boundary,
            size,
            data: PhantomData,
        };
        journal.check(&mut each)?;
        journal.repair(order)?;
        journal.disk.prepare(SPARE, size);
        Ok(journal)
    }

    /// Проверить цепочку от первого нужного файла до границы.
    fn check(&mut self, each: &mut impl FnMut(Place, D)) -> Result<(), Error> {
        let boundary = &self.boundary;
        let (first, last) = (boundary.first_file.get(), boundary.end_file.get());
        let mut hash = boundary.before_first;
        // Номер первой записи известен только у первой части. Дальше его держит хеш.
        let mut number = (first == 1).then_some(0);
        for part in first..=last {
            self.parts.push((part, hash));
            let bytes = match self.disk.read(&part_name(part)) {
                Err(error) if error.kind() == ErrorKind::NotFound => {
                    return Err(Error::Lost("нет части журнала"));
                }
                other => other.map_err(Error::Unread)?,
            };
            let end = if part == last {
                boundary.end_place.get() as usize
            } else {
                self.size
            };
            if bytes.len() != self.size || end > self.size {
                return Err(Error::Lost("длина части не та"));
            }
            let mut at = 0;
            while at < end {
                let start = record_start(at);
                let length = bytes[start..]
                    .first_chunk()
                    .map_or(0, |b| u32::from_be_bytes(*b));
                if start > at || length == 0 {
                    let next = (at + 1).next_multiple_of(BLOCK);
                    if !is_zero(&bytes[at..next]) {
                        return Err(Error::Lost("не нули после группы"));
                    }
                    at = next;
                    continue;
                }
                let frame = bytes[at..end]
                    .get(..FRAME + length as usize)
                    .and_then(|bytes| read::<Frame<D>>(bytes).ok())
                    .ok_or(Error::Lost("запись не читается"))?;
                if frame.hash != frame.expected_hash(&hash)
                    || number.is_some_and(|number| frame.number.get() != number + 1)
                {
                    return Err(Error::Lost("цепочка записей не сошлась"));
                }
                let place = Place {
                    part,
                    at,
                    length: FRAME + length as usize,
                    before: hash,
                };
                hash = frame.hash;
                number = Some(frame.number.get());
                at += place.length;
                self.last = Some(place);
                each(place, frame.data);
            }
            if part == last && (at != end || !is_zero(&bytes[end..end.next_multiple_of(BLOCK)])) {
                return Err(Error::Lost("место конца не то"));
            }
        }
        if hash != boundary.last_hash || number.unwrap_or(0) != boundary.last.get() {
            return Err(Error::Lost("последняя запись не та"));
        }
        Ok(())
    }

    /// Починка при каждом запуске: на диске может быть не то, что прочитано из кэша ОС.
    fn repair(&mut self, order: [&str; 2]) -> Result<(), Error> {
        let names = self.disk.list().map_err(Error::Unread)?;
        // Заготовка прошлого запуска могла быть не дописана. Её удаляют первой: на полном диске починке нужно место.
        // `clean` её не трогает: он идёт и рядом с живой.
        if names.iter().any(|name| name == SPARE) {
            self.disk.remove(SPARE)?;
        }
        let end = part_name(self.boundary.end_file.get());
        self.disk.sync(&end)?;
        for name in COPIES {
            if names.iter().any(|other| other == name) {
                self.disk.sync(name)?;
            }
        }
        // Копию мог создать прошлый запуск, убитый до фиксации каталога.
        self.disk.sync_dir()?;
        for name in order {
            if self
                .disk
                .read(name)
                .is_ok_and(|bytes| bytes.len() == BOUNDARY)
            {
                self.write_copy(name)?;
            } else {
                if names.iter().any(|other| other == name) {
                    self.disk.remove(name)?;
                }
                self.disk.create(name, &write(&self.boundary))?;
                self.disk.sync_dir()?;
            }
        }
        // Забытый хвост продолжает ту же цепочку. Если его оставить, он позже сойдёт за принятое.
        let tail = self.free();
        if tail < self.size {
            self.disk
                .write(&end, tail as u64, &vec![0; self.size - tail])?;
            self.disk.sync(&end)?;
        }
        self.clean()
    }

    /// Удалить части вне границы и недописанный снимок.
    fn clean(&mut self) -> Result<(), Error> {
        let needed = self.boundary.first_file.get()..=self.boundary.end_file.get();
        self.remove(|name| {
            name == TEMPORARY || number_of(name, PARTS).is_some_and(|part| !needed.contains(&part))
        })
    }

    fn remove(&mut self, extra: impl Fn(&str) -> bool) -> Result<(), Error> {
        for name in self.disk.list().map_err(Error::Unread)? {
            if extra(&name) {
                self.disk.remove(&name)?;
            }
        }
        Ok(self.disk.sync_dir()?)
    }

    /// Первый блок, свободный для новой группы.
    fn free(&self) -> usize {
        (self.boundary.end_place.get() as usize).next_multiple_of(BLOCK)
    }

    fn write_copy(&mut self, name: &str) -> io::Result<()> {
        self.disk.write(name, 0, &write(&self.boundary))?;
        self.disk.sync(name)
    }

    /// Записать группу и принять её. Ответ на группу разрешён, когда функция вернула журнал.
    ///
    /// Если группа не помещается в часть, начинают новую. Её первой группой станет `opening`, если он не пуст.
    pub fn commit(self, group: Vec<D>, opening: impl FnOnce() -> Vec<D>) -> Result<Self, Error> {
        let mut layout = self.lay(&group)?;
        if layout.end == 0 {
            return Err(Error::Refused("в группе нет записей"));
        }
        if self.free() + layout.bytes.len() <= self.size {
            return self.put(layout);
        }
        let first = self.lay(&opening())?;
        if first.bytes.len() + layout.bytes.len() > self.size {
            return Err(Error::Refused("группа не помещается в новую часть"));
        }
        let mut journal = self.start_part()?;
        if first.end > 0 {
            journal = journal.put(first)?;
            layout = journal.lay(&group)?;
        }
        let mut journal = journal.put(layout)?;
        // Только после принятой группы: рядом с её фиксациями запись целой части задержала бы ответ.
        journal.disk.prepare(SPARE, journal.size);
        Ok(journal)
    }

    /// Поднять первый нужный файл до `part` и удалить части раньше него.
    ///
    /// Нужны ли ещё их записи, решает вызывающий. Снимок, который их заменяет, принимают до вызова.
    pub fn drop_before(mut self, part: u64) -> Result<Self, Error> {
        let index = self
            .parts
            .iter()
            .position(|(number, _)| *number == part)
            .ok_or(Error::Refused("такой части нет"))?;
        self.parts.drain(..index);
        self.accept(self.boundary.clone())?;
        self.clean()?;
        Ok(self)
    }

    /// Номер части, в которой стоит последняя запись.
    pub fn part(&self) -> u64 {
        self.boundary.end_file.get()
    }

    /// Место последней записи. Пока записей нет — `None`.
    pub fn last(&self) -> Option<Place> {
        self.last
    }

    /// Прочитать принятую запись ещё раз. Её часть ещё не удалена: за этим следит вызывающий.
    pub fn read(&self, place: &Place) -> Result<D, Error> {
        let bytes = self
            .disk
            .read_at(&part_name(place.part), place.at as u64, place.length)
            .map_err(|error| match error.kind() {
                ErrorKind::NotFound | ErrorKind::UnexpectedEof => {
                    Error::Lost("принятой записи нет")
                }
                _ => Error::Unread(error),
            })?;
        read::<Frame<D>>(&bytes)
            .ok()
            .filter(|frame| frame.hash == frame.expected_hash(&place.before))
            .map(|frame| frame.data)
            .ok_or(Error::Lost("запись по месту не читается"))
    }

    /// Записать байты снимка. Действует он после группы с записью «снимок».
    pub fn save_snapshot(mut self, height: u64, bytes: &[u8]) -> Result<Self, Error> {
        self.disk.create(TEMPORARY, bytes)?;
        self.disk.rename(TEMPORARY, &snapshot_name(height))?;
        self.disk.sync_dir()?;
        Ok(self)
    }

    /// Байты принятого снимка. Хеш сверяет вызывающий.
    pub fn snapshot(&self, height: u64) -> Result<Vec<u8>, Error> {
        self.disk
            .read(&snapshot_name(height))
            .map_err(|error| match error.kind() {
                ErrorKind::NotFound => Error::Lost("нет файла снимка"),
                _ => Error::Unread(error),
            })
    }

    /// Удалить все снимки, кроме снимка высоты `height`.
    pub fn keep_snapshot(mut self, height: u64) -> Result<Self, Error> {
        self.remove(|name| number_of(name, SNAPSHOTS).is_some_and(|other| other != height))?;
        Ok(self)
    }

    /// Байты группы с начала блока и до конца её последнего блока.
    fn lay(&self, group: &[D]) -> Result<Layout, Error> {
        let mut bytes = Vec::new();
        let (mut number, mut hash) = (self.boundary.last.get(), self.boundary.last_hash);
        let (mut start, mut before) = (0, hash);
        for data in group {
            number += 1;
            let mut frame = Frame {
                number: Num::new(number)?,
                data: data.clone(),
                hash,
            };
            frame.hash = frame.expected_hash(&hash);
            (before, hash) = (hash, frame.hash);
            bytes.resize(record_start(bytes.len()), 0);
            start = bytes.len();
            bytes.extend(write(&frame));
        }
        let end = bytes.len();
        bytes.resize(end.next_multiple_of(BLOCK), 0);
        Ok(Layout {
            bytes,
            start,
            before,
            end,
            last: Num::new(number)?,
            hash,
        })
    }

    /// Шаги 1–6 ADR 0003.
    fn put(mut self, layout: Layout) -> Result<Self, Error> {
        let start = self.free();
        let end = part_name(self.part());
        self.disk.write(&end, start as u64, &layout.bytes)?;
        self.disk.sync(&end)?;
        self.last = Some(Place {
            part: self.part(),
            at: start + layout.start,
            length: layout.end - layout.start,
            before: layout.before,
        });
        self.accept(Boundary {
            last: layout.last,
            last_hash: layout.hash,
            end_place: Num::new((start + layout.end) as u64)?,
            ..self.boundary.clone()
        })?;
        Ok(self)
    }

    /// Новая граница: шаги 3–6. Первый нужный файл берут из `parts`.
    fn accept(&mut self, mut boundary: Boundary) -> Result<(), Error> {
        let (first, before) = self.parts[0];
        boundary.first_file = Num::new(first)?;
        boundary.before_first = before;
        boundary.group = Num::new(boundary.group.get() + 1)?;
        boundary.hash = boundary.expected_hash();
        self.boundary = boundary;
        for name in COPIES {
            self.write_copy(name)?;
        }
        Ok(())
    }

    /// Пустая часть из заготовки. До первой границы в ней это хвост.
    fn start_part(mut self) -> Result<Self, Error> {
        let part = self.part() + 1;
        self.disk
            .prepared(SPARE, self.size)
            .map_err(|error| match error.kind() {
                ErrorKind::StorageFull => Error::Full(error),
                _ => Error::Disk(error),
            })?;
        self.disk.rename(SPARE, &part_name(part))?;
        self.disk.sync_dir()?;
        self.parts.push((part, self.boundary.last_hash));
        self.boundary.end_file = Num::new(part)?;
        self.boundary.end_place = Num::new(0)?;
        Ok(self)
    }
}

struct Layout {
    bytes: Vec<u8>,
    /// Начало последней записи и хеш записи перед ней.
    start: usize,
    before: Hash,
    /// Конец последней записи от начала группы.
    end: usize,
    last: Number,
    hash: Hash,
}
