//! Цикл узла: узлы следят за реестром и одним комитетом и догоняют друг друга по сети.
//!
//! Правила состояний даёт `node`, сеанс — `net`, блок и журнал комитета — `chain`. Здесь их соединяют:
//! ответ пира проверяют, результат отдают узлу событием, его действия исполняют. Строка за строкой:
//! docs/d3/a07-network.md#checked-answers.

mod answers;
mod files;
mod machine;
#[cfg(test)]
mod tests;
#[cfg(test)]
#[path = "../tests/world/mod.rs"]
mod world;

pub use answers::Limit;
pub use machine::{Config, Machine, SourceAt};

/// После ошибки процесс завершают: что записано, покажет новый запуск.
#[derive(Debug)]
pub enum Error {
    Store(store::Error),
    Trust(node::Error),
    Io(std::io::Error),
    /// Каталог узла есть, а этого журнала в нём нет. Новый журнал основания стёр бы остановку.
    NoJournal(String),
    /// Файл genesis или ключ не годится.
    Setup(&'static str),
}

impl From<store::Error> for Error {
    fn from(error: store::Error) -> Self {
        Self::Store(error)
    }
}

impl From<node::Error> for Error {
    fn from(error: node::Error) -> Self {
        Self::Trust(error)
    }
}

impl From<std::io::Error> for Error {
    fn from(error: std::io::Error) -> Self {
        Self::Io(error)
    }
}
