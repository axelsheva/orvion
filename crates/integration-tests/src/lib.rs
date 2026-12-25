// Связь из A06.2 без кода: иначе Cargo предупреждает о лишней зависимости.
use ledger as _;
use simulator as _;
use types as _;

/// Последовательный эталон: docs/d3/a10-ledger.md#reference.
pub mod reference;
/// Вторая программа чтения для ДП-07. Её меняет только автор, который не читал `types` (orvion-kls.6).
pub mod second_reader;

#[cfg(test)]
mod compare;
#[cfg(test)]
mod pairs;
