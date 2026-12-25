/// Наблюдатель: docs/d4/a19-verification.md#after-event.
pub mod observer;
/// Последовательный эталон: docs/d3/a10-ledger.md#reference.
pub mod reference;
/// Вторая программа чтения для ДП-07. Её меняет только автор, который не читал `types` (orvion-kls.6).
pub mod second_reader;

#[cfg(test)]
mod compare;
#[cfg(test)]
mod pairs;
