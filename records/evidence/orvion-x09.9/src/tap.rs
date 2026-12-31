//! Модель диска пакета `store` с точками остановки. Точка — состояние диска сразу после действия.

use crate::model::{Model, State};
use crate::node::Bug;
use std::cell::RefCell;
use std::collections::BTreeSet;
use std::io;
use std::rc::Rc;
use store::Disk;

const BLOCK: usize = 4_096;
pub const JOURNAL: &str = "journal";
pub const KEYS: &str = "keys";
/// Заготовка следующей части.
pub const SPARE: &str = "part.tmp";

/// Что пишут в журнал: строки матрицы.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Kind {
    Proposal,
    Prevote,
    Precommit,
    Input,
    Data,
    Decided,
    NewPart,
}

/// Где остановились: столбцы матрицы.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Spot {
    /// Группы на диске ещё нет.
    Before,
    /// Записана первая половина группы.
    Half,
    /// Группа записана, фиксации не было.
    Written,
    /// Группа на диске, граница прежняя.
    Synced,
    /// Граница меняется: первая или вторая копия.
    Boundary,
    /// Граница пройдена, сообщение ещё не ушло.
    Accepted,
    /// Сообщение ушло.
    Sent,
    /// Починка при запуске: записей в ней нет.
    Repair,
}

#[derive(Clone)]
pub struct Point {
    pub disk: State,
    pub spot: Spot,
    /// Виды записей группы, у которой остановились.
    pub kinds: BTreeSet<Kind>,
    /// Узел ещё повторял входы.
    pub replay: bool,
    /// Рядом лежит заготовка этого запуска: `false` — её ещё пишут, `true` — она готова.
    pub spare: Option<bool>,
}

#[derive(Default)]
pub struct Shared {
    /// Точки пишут только у того, кого останавливают.
    pub trace: Option<Vec<Point>>,
    /// Виды записей, которые ещё не прошли границу.
    pub kinds: BTreeSet<Kind>,
    pub replay: bool,
    pub bug: Bug,
    spare: Option<bool>,
    /// Имя новой части ещё не зафиксировано: только для [`Bug::NoPartSync`].
    unsynced: bool,
    opened: bool,
}

#[derive(Clone)]
pub struct Tap {
    model: Model,
    pub shared: Rc<RefCell<Shared>>,
}

impl Tap {
    pub fn new(state: State) -> Self {
        Self {
            model: Model::new(state, JOURNAL),
            shared: Rc::default(),
        }
    }

    pub fn keys(&self) -> Self {
        Self {
            model: self.model.other(KEYS),
            shared: self.shared.clone(),
        }
    }

    pub fn state(&self) -> State {
        self.model.run.borrow().state.clone()
    }

    pub fn model(&self) -> &Model {
        &self.model
    }

    pub fn points(&self) -> usize {
        self.shared.borrow().trace.as_ref().map_or(0, Vec::len)
    }

    /// Журнал открыт: дальше идут группы, а не починка.
    pub fn set_open(&self, open: bool) {
        self.shared.borrow_mut().opened = open;
    }

    pub fn mark(&self, spot: Spot) {
        self.push(self.state(), spot);
    }

    fn push(&self, disk: State, spot: Spot) {
        let shared = &mut *self.shared.borrow_mut();
        let Some(trace) = &mut shared.trace else {
            return;
        };
        trace.push(Point {
            disk,
            spot: if shared.opened { spot } else { Spot::Repair },
            kinds: shared.kinds.clone(),
            replay: shared.replay,
            spare: shared.spare,
        });
    }

    fn is_traced(&self) -> bool {
        self.shared.borrow().trace.is_some()
    }
}

impl Disk for Tap {
    fn list(&self) -> io::Result<Vec<String>> {
        self.model.list()
    }

    fn read(&self, name: &str) -> io::Result<Vec<u8>> {
        self.model.read(name)
    }

    fn create(&mut self, name: &str, bytes: &[u8]) -> io::Result<()> {
        if !self.is_traced() {
            return self.model.create(name, bytes);
        }
        // Внутри создания файла точки отмечает сама модель: имени нет, файл пуст, записан наполовину и весь.
        self.model.run.borrow_mut().keep_trace = true;
        let result = self.model.create(name, bytes);
        let inner = {
            let mut run = self.model.run.borrow_mut();
            run.keep_trace = false;
            std::mem::take(&mut run.trace)
        };
        for state in inner {
            self.push(state, Spot::Before);
        }
        self.mark(Spot::Before);
        result
    }

    fn write(&mut self, name: &str, at: u64, bytes: &[u8]) -> io::Result<()> {
        let part = name.starts_with("part-");
        let half = (bytes.len() / BLOCK).div_ceil(2) * BLOCK;
        if part && self.is_traced() && half > 0 && half < bytes.len() {
            self.mark(Spot::Before);
            self.model.write(name, at, &bytes[..half])?;
            self.mark(Spot::Half);
            self.model.write(name, at + half as u64, &bytes[half..])?;
        } else {
            if part {
                self.mark(Spot::Before);
            }
            self.model.write(name, at, bytes)?;
        }
        self.mark(if part { Spot::Written } else { Spot::Boundary });
        Ok(())
    }

    fn sync(&mut self, name: &str) -> io::Result<()> {
        self.model.sync(name)?;
        let part = name.starts_with("part-");
        self.mark(if part { Spot::Synced } else { Spot::Boundary });
        Ok(())
    }

    fn sync_dir(&mut self) -> io::Result<()> {
        if std::mem::take(&mut self.shared.borrow_mut().unsynced) {
            return Ok(());
        }
        self.model.sync_dir()?;
        self.mark(Spot::Before);
        Ok(())
    }

    fn rename(&mut self, from: &str, to: &str) -> io::Result<()> {
        self.model.rename(from, to)?;
        if from == SPARE {
            let shared = &mut *self.shared.borrow_mut();
            shared.spare = None;
            shared.unsynced = shared.bug == Bug::NoPartSync;
        }
        self.mark(Spot::Before);
        Ok(())
    }

    fn remove(&mut self, name: &str) -> io::Result<()> {
        if name == SPARE && self.shared.borrow().bug == Bug::KeepSpare {
            return Ok(());
        }
        self.model.remove(name)?;
        self.mark(Spot::Before);
        Ok(())
    }

    /// Точки здесь нет: у следующей диск тот же.
    fn prepare(&mut self, name: &str, size: usize) {
        // Настоящий диск чужой файл не трогает, и об ошибке говорит `prepared`.
        let is_left = self
            .model
            .list()
            .is_ok_and(|names| names.iter().any(|n| n == name));
        self.shared.borrow_mut().spare = (!is_left).then_some(false);
        if !is_left {
            self.model.prepare(name, size);
        }
    }

    fn prepared(&mut self, name: &str, size: usize) -> io::Result<()> {
        if self.shared.borrow().spare.is_none() {
            return Err(io::ErrorKind::AlreadyExists.into());
        }
        // Первые две группы новой части — сводка с повторами и группа, которая не поместилась.
        self.shared.borrow_mut().kinds.insert(Kind::NewPart);
        self.mark(Spot::Before);
        self.model.prepared(name, size)?;
        self.shared.borrow_mut().spare = Some(true);
        self.mark(Spot::Before);
        Ok(())
    }
}
