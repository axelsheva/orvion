//! Модель диска: кэш ОС и носитель раздельно. Перебор сбоев идёт в любом месте, в том числе посреди починки.

use crate::{BLOCK, Disk, Error};
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet, VecDeque};
use std::hash::{BuildHasher, RandomState};
use std::io::{self, ErrorKind};
use std::rc::Rc;

/// Блоки хранят один раз: состояний много, а разных блоков мало.
#[derive(Default)]
struct Pool {
    ids: HashMap<Rc<[u8]>, u32>,
    blocks: Vec<Rc<[u8]>>,
}

thread_local! {
    static POOL: RefCell<Pool> = RefCell::default();
}

fn id(bytes: &[u8]) -> u32 {
    POOL.with_borrow_mut(|pool| {
        if let Some(id) = pool.ids.get(bytes) {
            return *id;
        }
        let block: Rc<[u8]> = bytes.into();
        let id = pool.blocks.len() as u32;
        pool.blocks.push(block.clone());
        pool.ids.insert(block, id);
        id
    })
}

fn block(id: u32) -> Rc<[u8]> {
    POOL.with_borrow(|pool| pool.blocks[id as usize].clone())
}

/// Чужие байты той же длины.
fn garbage(id_: u32) -> u32 {
    id(&vec![0xa5; block(id_).len()])
}

/// Начало новое, конец прежний.
fn mixed(new: u32, old: u32) -> u32 {
    let (new, old) = (block(new), block(old));
    if new.len() != old.len() {
        return garbage(id(&new));
    }
    let half = new.len() / 2;
    id(&[&new[..half], &old[half..]].concat())
}

#[derive(Clone, Default, PartialEq, Eq, Hash)]
struct Inode {
    cache: Vec<u32>,
    disk: Vec<u32>,
    /// Блоки, которые ОС ещё должна диску. После ошибки фиксации их здесь нет, хотя на диске старое.
    dirty: BTreeSet<usize>,
    /// Файл ещё пишет другой поток: его байты могут быть любыми.
    unready: bool,
}

impl Inode {
    /// Что может оказаться на диске, если незаписанные блоки дошли, не дошли или порвались.
    fn torn(&self) -> Vec<Vec<u32>> {
        let choices: Vec<(usize, Vec<Option<u32>>)> = (self.dirty.iter())
            .map(|&at| {
                let (new, old) = (self.cache[at], self.disk.get(at).copied());
                let mut choice = vec![Some(new), old, Some(garbage(new))];
                choice.extend(old.map(|old| Some(mixed(new, old))));
                let mut seen = HashSet::new();
                choice.retain(|value| seen.insert(*value));
                (at, choice)
            })
            .collect();
        let count = choices.len();
        let mut picks = vec![vec![]];
        if count <= 3 {
            for (_, choice) in &choices {
                picks = (picks.iter())
                    .flat_map(|pick| (0..choice.len()).map(move |i| [&pick[..], &[i]].concat()))
                    .collect();
            }
        } else {
            // Блоков много: все одинаково или один отличается от остальных.
            picks = (0..3).map(|all| vec![all; count]).collect();
            for (at, all, one) in (0..count).flat_map(|at| [(at, 0, 1), (at, 0, 2), (at, 1, 0)]) {
                let mut pick = vec![all; count];
                pick[at] = one;
                picks.push(pick);
            }
        }
        let mut out: Vec<Vec<u32>> = (picks.iter())
            .map(|pick| {
                let mut disk: Vec<Option<u32>> = self.disk.iter().copied().map(Some).collect();
                disk.resize(disk.len().max(self.cache.len()), None);
                for ((at, choice), i) in choices.iter().zip(pick) {
                    disk[*at] = choice[(*i).min(choice.len() - 1)];
                }
                // Недостающий блок обрывает файл.
                disk.into_iter().map_while(|block| block).collect()
            })
            .collect();
        out.sort_unstable();
        out.dedup();
        out
    }
}

/// Незаконченное действие с каталогом.
#[derive(Clone, PartialEq, Eq, Hash)]
enum Change {
    Add(String, usize),
    Remove(String),
    Rename(String, String),
}

type Names = BTreeMap<String, usize>;

fn apply(names: &mut Names, change: &Change) {
    match change {
        Change::Add(name, inode) => {
            names.insert(name.clone(), *inode);
        }
        Change::Remove(name) => {
            names.remove(name);
        }
        Change::Rename(from, to) => {
            if let Some(inode) = names.remove(from) {
                names.insert(to.clone(), inode);
            }
        }
    }
}

/// Что программа обещала про один журнал. Это память проверяющего, сбой её не трогает.
#[derive(Clone, Default, PartialEq, Eq, Hash)]
pub struct Log {
    /// Группы, на которые ушёл ответ.
    pub sent: Vec<Vec<u64>>,
    /// Группы вызова, который ещё не ответил.
    pub trying: Vec<Vec<u64>>,
    /// Столько первых групп разрешено удалить.
    pub dropped: usize,
}

#[derive(Clone, Default, PartialEq, Eq, Hash)]
pub struct State {
    inodes: Vec<Inode>,
    cache: Names,
    disk: Names,
    pending: Vec<Change>,
    logs: BTreeMap<&'static str, Log>,
    /// Номер запуска: он отличает новую группу от забытой.
    pub life: u64,
}

impl State {
    /// Нужные файлы по порядку имён, без следов прежней нумерации.
    pub fn compact(mut self) -> Self {
        let mut inodes = Vec::new();
        let mut moved = HashMap::new();
        for names in [&mut self.cache, &mut self.disk] {
            for inode in names.values_mut() {
                *inode = *moved.entry(*inode).or_insert_with(|| {
                    inodes.push(self.inodes[*inode].clone());
                    inodes.len() - 1
                });
            }
        }
        for change in &mut self.pending {
            if let Change::Add(_, inode) = change {
                *inode = *moved.entry(*inode).or_insert_with(|| {
                    inodes.push(self.inodes[*inode].clone());
                    inodes.len() - 1
                });
            }
        }
        self.inodes = inodes;
        self
    }

    /// На диске то же, что в кэше.
    pub fn is_synced(&self, name: &str) -> bool {
        let file = &self.inodes[self.cache[&format!("/{name}")]];
        file.cache == file.disk
    }

    /// Каталог на диске после любой части незаконченных действий.
    fn directories(&self) -> Vec<Names> {
        let count = self.pending.len().min(5);
        (0..1_usize << count)
            .map(|mask| {
                let mut names = self.disk.clone();
                for (i, change) in self.pending.iter().enumerate() {
                    if mask >> i.min(count - 1) & 1 == 1 {
                        apply(&mut names, change);
                    }
                }
                names
            })
            .collect()
    }

    /// Все диски, которые может оставить потеря питания.
    pub fn power(&self) -> Vec<Self> {
        let mut disks = vec![Vec::new()];
        for inode in &self.inodes {
            let torn = inode.torn();
            disks = (disks.iter())
                .flat_map(|disk| {
                    torn.iter()
                        .map(move |one| [&disk[..], std::slice::from_ref(one)].concat())
                })
                .collect();
        }
        let directories = self.directories();
        let mut out = Vec::new();
        for (disk, names) in disks
            .iter()
            .flat_map(|d| directories.iter().map(move |n| (d, n)))
        {
            let inodes = (disk.iter().zip(&self.inodes))
                .map(|(disk, file)| Inode {
                    cache: disk.clone(),
                    disk: disk.clone(),
                    dirty: BTreeSet::new(),
                    unready: file.unready,
                })
                .collect();
            out.push(Self {
                inodes,
                cache: names.clone(),
                disk: names.clone(),
                pending: Vec::new(),
                logs: self.logs.clone(),
                life: self.life,
            });
        }
        out
    }

    /// Порча одного блока, который уже лежит на диске, обрыв или пропажа одного файла.
    fn corrupt(&self) -> Vec<Self> {
        let mut out = Vec::new();
        for (name, inode) in &self.disk {
            if self.cache.get(name) == Some(inode) && self.inodes[*inode].dirty.is_empty() {
                let mut state = self.clone();
                let file = &mut state.inodes[*inode];
                file.disk.pop();
                file.cache = file.disk.clone();
                out.push(state.clone());
                state.cache.remove(name);
                state.disk.remove(name);
                out.push(state);
            }
        }
        for (i, inode) in self.inodes.iter().enumerate() {
            for at in 0..inode.disk.len() {
                if !inode.dirty.contains(&at) {
                    let mut state = self.clone();
                    let bad = garbage(inode.disk[at]);
                    state.inodes[i].cache[at] = bad;
                    state.inodes[i].disk[at] = bad;
                    out.push(state);
                }
            }
        }
        out
    }
}

/// Один прогон программы на модели.
#[derive(Default)]
pub struct Run {
    pub state: State,
    /// Состояния, в которых программу могли остановить.
    pub trace: Vec<State>,
    pub keep_trace: bool,
    pub step: usize,
    /// На каком действии вернуть ошибку и с каким исходом.
    pub fail: Option<(usize, usize)>,
    /// Ошибка создания файла — нехватка места.
    pub full: bool,
    /// Каталог, который вернул ошибку. Писать в него больше нельзя.
    failed: Option<&'static str>,
    /// Исхода с таким номером у действия нет.
    pub exhausted: bool,
    /// Файлы, на чтение которых диск отвечает ошибкой.
    pub unreadable: Vec<&'static str>,
    /// Через сколько чтений каталога диск ответит ошибкой.
    pub unlisted: Option<usize>,
}

impl Run {
    fn mark(&mut self) {
        if self.keep_trace {
            self.trace.push(self.state.clone());
        }
    }

    /// Начать действие. Возвращает номер исхода, если оно должно вернуть ошибку.
    fn begin(&mut self, dir: &'static str) -> Option<usize> {
        assert_ne!(
            self.failed,
            Some(dir),
            "после ошибки программа снова пишет в каталог"
        );
        self.mark();
        let step = self.step;
        self.step += 1;
        let (_, outcome) = self.fail.filter(|(at, _)| *at == step)?;
        self.failed = Some(dir);
        Some(outcome)
    }

    /// Взять исход с номером `outcome` или отметить, что они кончились.
    fn pick<T>(&mut self, mut outcomes: Vec<T>, outcome: usize) -> Option<T> {
        self.exhausted = outcome >= outcomes.len();
        (!self.exhausted).then(|| outcomes.swap_remove(outcome))
    }
}

/// Каталог на модели. Все каталоги одного прогона лежат на одном диске.
#[derive(Clone)]
pub struct Model {
    pub run: Rc<RefCell<Run>>,
    pub dir: &'static str,
}

fn broken<T>() -> io::Result<T> {
    Err(io::Error::other("ошибка диска по заказу"))
}

impl Model {
    pub fn new(state: State, dir: &'static str) -> Self {
        let run = Run {
            state,
            ..Run::default()
        };
        Self {
            run: Rc::new(RefCell::new(run)),
            dir,
        }
    }

    pub fn other(&self, dir: &'static str) -> Self {
        Self {
            run: self.run.clone(),
            dir,
        }
    }

    pub fn log<T>(&self, change: impl FnOnce(&mut Log) -> T) -> T {
        change(
            self.run
                .borrow_mut()
                .state
                .logs
                .entry(self.dir)
                .or_default(),
        )
    }

    fn path(&self, name: &str) -> String {
        format!("{}/{name}", self.dir)
    }

    fn inode(&self, name: &str) -> io::Result<usize> {
        let run = self.run.borrow();
        let inode = run.state.cache.get(&self.path(name)).copied();
        inode.ok_or_else(|| ErrorKind::NotFound.into())
    }

    fn change(&self, change: Change) {
        let state = &mut self.run.borrow_mut().state;
        apply(&mut state.cache, &change);
        state.pending.push(change);
    }

    /// Испортить байт файла на диске и в кэше.
    pub fn poke(&self, name: &str, at: usize, change: u8) {
        let inode = self.inode(name).unwrap();
        let file = &mut self.run.borrow_mut().state.inodes[inode];
        let mut bytes = block(file.cache[at / BLOCK]).to_vec();
        bytes[at % BLOCK] ^= change;
        file.cache[at / BLOCK] = id(&bytes);
        file.disk[at / BLOCK] = id(&bytes);
    }
}

impl Disk for Model {
    fn list(&self) -> io::Result<Vec<String>> {
        let prefix = self.path("");
        let mut run = self.run.borrow_mut();
        if run.unlisted == Some(0) {
            return broken();
        }
        run.unlisted = run.unlisted.map(|left| left - 1);
        let names = run
            .state
            .cache
            .keys()
            .filter_map(|name| name.strip_prefix(&prefix));
        Ok(names.map(String::from).collect())
    }

    fn read(&self, name: &str) -> io::Result<Vec<u8>> {
        let inode = self.inode(name)?;
        let run = self.run.borrow();
        if run.unreadable.contains(&name) {
            return broken();
        }
        // Заготовку другого потока читать нельзя: на настоящем диске она бывает не дописана.
        assert!(!run.state.inodes[inode].unready, "читают заготовку {name}");
        let blocks = run.state.inodes[inode].cache.iter();
        Ok(blocks.flat_map(|id| block(*id).to_vec()).collect())
    }

    fn create(&mut self, name: &str, bytes: &[u8]) -> io::Result<()> {
        assert!(self.inode(name).is_err(), "файл {name} уже есть");
        let blocks: Vec<u32> = bytes.chunks(BLOCK).map(id).collect();
        let all: BTreeSet<usize> = (0..blocks.len()).collect();
        let half = blocks.len().div_ceil(2);
        let file = |count: usize| Inode {
            cache: blocks[..count].to_vec(),
            disk: Vec::new(),
            dirty: (0..count).collect(),
            unready: false,
        };
        let mut run = self.run.borrow_mut();
        let failure = run.begin(self.dir);
        let inode = run.state.inodes.len();
        if let Some(outcome) = failure {
            // Не создан, пуст, записан не весь, записан, но не зафиксирован.
            let clean = Inode {
                dirty: BTreeSet::new(),
                ..file(blocks.len())
            };
            let outcomes = vec![None, Some(file(0)), Some(file(half)), Some(clean)];
            let full = run.full;
            if let Some(Some(file)) = run.pick(outcomes, outcome) {
                run.state.inodes.push(file);
                drop(run);
                self.change(Change::Add(self.path(name), inode));
            }
            return if full {
                Err(ErrorKind::StorageFull.into())
            } else {
                broken()
            };
        }
        run.state.inodes.push(file(0));
        drop(run);
        self.change(Change::Add(self.path(name), inode));
        for count in [half, blocks.len()] {
            let mut run = self.run.borrow_mut();
            run.mark();
            run.state.inodes[inode] = file(count);
        }
        let mut run = self.run.borrow_mut();
        run.mark();
        assert_eq!(run.state.inodes[inode].dirty, all);
        let done = &mut run.state.inodes[inode];
        done.disk = done.cache.clone();
        done.dirty.clear();
        Ok(())
    }

    fn write(&mut self, name: &str, at: u64, bytes: &[u8]) -> io::Result<()> {
        let inode = self.inode(name)?;
        let first = at as usize / BLOCK;
        assert_eq!(at as usize % BLOCK, 0, "запись не с начала блока");
        let blocks: Vec<u32> = bytes.chunks(BLOCK).map(id).collect();
        let mut run = self.run.borrow_mut();
        let failure = run.begin(self.dir);
        let count = match failure {
            Some(outcome) => run.pick((0..=blocks.len()).collect(), outcome).unwrap_or(0),
            None => blocks.len(),
        };
        for (i, new) in blocks[..count].iter().enumerate() {
            let file = &mut run.state.inodes[inode];
            let old = block(file.cache[first + i]).len();
            assert_eq!(old, block(*new).len(), "запись меняет длину файла");
            file.cache[first + i] = *new;
            file.dirty.insert(first + i);
            run.mark();
        }
        if failure.is_some() { broken() } else { Ok(()) }
    }

    fn sync(&mut self, name: &str) -> io::Result<()> {
        let inode = self.inode(name)?;
        let mut run = self.run.borrow_mut();
        let failure = run.begin(self.dir);
        let file = run.state.inodes[inode].clone();
        let disk = match failure {
            Some(outcome) => run.pick(file.torn(), outcome).unwrap_or_default(),
            None => {
                let mut disk = file.disk;
                disk.resize(disk.len().max(file.cache.len()), 0);
                for at in file.dirty {
                    disk[at] = file.cache[at];
                }
                disk
            }
        };
        let file = &mut run.state.inodes[inode];
        file.disk = disk;
        file.dirty.clear();
        if failure.is_some() { broken() } else { Ok(()) }
    }

    fn sync_dir(&mut self) -> io::Result<()> {
        let prefix = self.path("");
        let mut run = self.run.borrow_mut();
        let failure = run.begin(self.dir);
        let state = &mut run.state;
        let mine = |change: &Change| {
            let (Change::Add(name, _) | Change::Remove(name) | Change::Rename(name, _)) = change;
            name.starts_with(&prefix)
        };
        if let Some(outcome) = failure {
            let mut only = state.clone();
            only.pending.retain(mine);
            state.pending.retain(|change| !mine(change));
            let picked = run.pick(only.directories(), outcome);
            run.state.disk = picked.unwrap_or_default();
            return broken();
        }
        for change in state.pending.extract_if(.., |change| mine(change)) {
            apply(&mut state.disk, &change);
        }
        Ok(())
    }

    fn rename(&mut self, from: &str, to: &str) -> io::Result<()> {
        self.inode(from)?;
        let mut run = self.run.borrow_mut();
        if let Some(outcome) = run.begin(self.dir) {
            run.pick(vec![()], outcome);
            return broken();
        }
        drop(run);
        self.change(Change::Rename(self.path(from), self.path(to)));
        Ok(())
    }

    fn remove(&mut self, name: &str) -> io::Result<()> {
        self.inode(name)?;
        let mut run = self.run.borrow_mut();
        if let Some(outcome) = run.begin(self.dir) {
            run.pick(vec![()], outcome);
            return broken();
        }
        drop(run);
        self.change(Change::Remove(self.path(name)));
        Ok(())
    }

    /// Другой поток пишет файл рядом с любыми действиями журнала. Байты до конца не важны: их никто не читает.
    /// Поэтому до `prepared` файл пуст, а имя его на диске может быть и не быть.
    fn prepare(&mut self, name: &str, _size: usize) {
        assert!(self.inode(name).is_err(), "файл {name} уже есть");
        let mut run = self.run.borrow_mut();
        let inode = run.state.inodes.len();
        run.state.inodes.push(Inode {
            unready: true,
            ..Inode::default()
        });
        drop(run);
        self.change(Change::Add(self.path(name), inode));
    }

    fn prepared(&mut self, name: &str, size: usize) -> io::Result<()> {
        let inode = self.inode(name)?;
        let mut run = self.run.borrow_mut();
        if let Some(outcome) = run.begin(self.dir) {
            run.pick(vec![()], outcome);
            return if run.full {
                Err(ErrorKind::StorageFull.into())
            } else {
                broken()
            };
        }
        let blocks: Vec<u32> = vec![0; size].chunks(BLOCK).map(id).collect();
        let file = &mut run.state.inodes[inode];
        file.cache = blocks.clone();
        file.disk = blocks;
        file.unready = false;
        Ok(())
    }
}

/// Какие сбои перебирают, кроме остановки процесса и потери питания.
#[derive(Clone, Copy, Default)]
pub struct Extra {
    pub error: bool,
    pub corrupt: bool,
}

#[derive(Debug, Default)]
pub struct Count {
    pub starts: usize,
    pub lost: usize,
}

fn run(
    life: &impl Fn(&Model) -> Result<(), Error>,
    state: &State,
    fail: Option<(usize, usize)>,
) -> (Result<(), Error>, Run) {
    let model = Model::new(state.clone(), "");
    {
        let mut run = model.run.borrow_mut();
        run.fail = fail;
        run.keep_trace = fail.is_none();
        run.state.life += 1;
    }
    let result = life(&model);
    (result, model.run.take())
}

/// Прогнать `life` от `start` и после каждого из `faults` сбоев подряд. Потерю принятого ловит сама `life`.
pub fn explore(
    life: impl Fn(&Model) -> Result<(), Error>,
    start: State,
    faults: usize,
    extra: Extra,
) -> Count {
    let mut count = Count::default();
    let mut check =
        |state: &State, error: bool, corrupt: bool| {
            let (result, mut done) = run(&life, state, None);
            count.starts += 1;
            match result {
                Ok(()) => {}
                Err(Error::Lost(_)) if corrupt => count.lost += 1,
                // После ошибки фиксации кэш новый, а на диске обрывок. Так могут пропасть обе копии, и только они.
                // Журнал голосов после неё отнимает номер у ключа.
                Err(Error::Lost(
                    "обе копии границы не читаются" | "нет номера журнала у ключа",
                )) if error => count.lost += 1,
                Err(other) => panic!("запуск без сбоя не прошёл: {other:?}"),
            }
            done.mark();
            done
        };
    // Состояний миллионы, поэтому помнят их хеши.
    let hasher = RandomState::new();
    let mut seen = HashSet::new();
    // Состояние, сколько сбоев осталось, были ли ошибка и порча. Сначала те, у кого сбоев осталось больше.
    let mut todo = VecDeque::from([(start, faults, false, false)]);
    while let Some((state, left, error, corrupt)) = todo.pop_front() {
        let done = check(&state, error, corrupt);
        if left == 0 {
            continue;
        }
        let mut add = |state: State, error, corrupt| {
            let state = state.compact();
            if !seen.insert(hasher.hash_one((&state, error, corrupt))) {
                return;
            }
            if left == 1 {
                check(&state, error, corrupt);
            } else {
                todo.push_back((state, left - 1, error, corrupt));
            }
        };
        let trace: HashSet<State> = done.trace.into_iter().map(State::compact).collect();
        for state in trace {
            for state in state.power() {
                add(state, error, corrupt);
            }
            if extra.corrupt && !corrupt {
                for state in state.corrupt() {
                    add(state, error, true);
                }
            }
            add(state, error, corrupt);
        }
        for step in (0..done.step).filter(|_| extra.error) {
            for outcome in 0.. {
                let (result, done) = run(&life, &state, Some((step, outcome)));
                if done.exhausted {
                    break;
                }
                assert!(
                    matches!(result, Err(Error::Disk(_))),
                    "ошибка диска не дошла до вызывающего: {result:?}"
                );
                add(done.state, true, corrupt);
            }
        }
    }
    count
}
