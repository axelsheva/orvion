//! Модель носителя: docs/d2/a11-data.md#durable. Журналы A, B и D и ячейка ведущего лежат в памяти.
//! Запись принята, когда граница её журнала указывает на неё. Всё выше границы — хвост.

#[cfg(test)]
mod tests;

use ledger::record::Record;
use ledger::state::{Ledger, Stop};

/// Тело выше границы. Оборванное тело — только признак: байтов у модели нет.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Body {
    Torn,
    Whole(Box<Record>),
}

/// Точки остановки роли 1–5: docs/d4/a19-verification.md#faults.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Point {
    Nothing,
    TornBody,
    WholeBody,
    Committed,
    Sent,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    /// Граница неизвестна: состояния нет, писать нельзя.
    Unknown,
    /// Сдвигать границу не на что: целого нового тела нет.
    NoBody,
    /// Свёртка остановила роль на принятом префиксе.
    Stop(Stop),
}

/// Один журнал. Граница — длина принятого префикса.
#[derive(Clone, Debug, Default)]
pub struct Journal {
    accepted: Vec<Record>,
    tail: Option<Body>,
    unknown: bool,
}

impl Journal {
    pub fn accepted(&self) -> Result<&[Record], Error> {
        self.known()?;
        Ok(&self.accepted)
    }

    /// Кладёт тело выше границы. Запись этим не принята.
    pub fn write(&mut self, body: Body) -> Result<(), Error> {
        self.known()?;
        self.tail = Some(body);
        Ok(())
    }

    /// Сдвигает границу на целое тело.
    pub fn commit(&mut self) -> Result<(), Error> {
        self.known()?;
        match self.tail.take() {
            Some(Body::Whole(record)) => {
                self.accepted.push(*record);
                Ok(())
            }
            tail => {
                self.tail = tail;
                Err(Error::NoBody)
            }
        }
    }

    /// Оставляет то, что успело произойти с записью до остановки в точке `point`.
    pub fn write_until(&mut self, record: Record, point: Point) -> Result<(), Error> {
        match point {
            Point::Nothing => Ok(()),
            Point::TornBody => self.write(Body::Torn),
            Point::WholeBody => self.write(Body::Whole(Box::new(record))),
            // Отправка носитель не меняет, поэтому точка 5 равна точке 4.
            Point::Committed | Point::Sent => {
                self.write(Body::Whole(Box::new(record)))?;
                self.commit()
            }
        }
    }

    pub fn lose_boundary(&mut self) {
        self.unknown = true;
    }

    fn known(&self) -> Result<(), Error> {
        if self.unknown {
            Err(Error::Unknown)
        } else {
            Ok(())
        }
    }

    /// Возврат: свёртка принятого префикса поверх начального состояния, хвост отброшен.
    pub fn recover(&mut self, initial: Ledger) -> Result<Ledger, Error> {
        self.known()?;
        let prefix = self.accepted.iter().cloned();
        match initial.recover(prefix) {
            Ok(ledger) => {
                self.tail = None;
                Ok(ledger)
            }
            // Дефект принятого префикса: писать и подтверждать больше нельзя, данные сохраняют.
            Err(stop) => {
                self.unknown = true;
                Err(Error::Stop(stop))
            }
        }
    }
}

/// Ячейка ведущего. Её заменяют целиком, поэтому хвоста у неё нет. `None` — граница неизвестна.
#[derive(Clone, Debug)]
pub struct LeaderCell<T>(Option<T>);

impl<T> LeaderCell<T> {
    pub fn read(&self) -> Result<&T, Error> {
        self.0.as_ref().ok_or(Error::Unknown)
    }

    pub fn replace(&mut self, value: T) -> Result<(), Error> {
        let cell = self.0.as_mut().ok_or(Error::Unknown)?;
        *cell = value;
        Ok(())
    }

    pub fn lose_boundary(&mut self) {
        self.0 = None;
    }
}

/// Всё, что переживает остановку.
#[derive(Clone, Debug)]
pub struct Medium<T> {
    pub a: Journal,
    pub b: Journal,
    pub d: Journal,
    pub leader: LeaderCell<T>,
}

impl<T> Medium<T> {
    pub fn new(leader: T) -> Self {
        Self {
            a: Journal::default(),
            b: Journal::default(),
            d: Journal::default(),
            leader: LeaderCell(Some(leader)),
        }
    }
}
