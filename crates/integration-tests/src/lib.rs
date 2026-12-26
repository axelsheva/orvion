/// Классы набора ORV-02: docs/d4/a19-verification.md#set-verdict.
pub mod classes;
/// Замеры P0: docs/d4/a19-verification.md#measure.
pub mod measure;
/// Наблюдатель: docs/d4/a19-verification.md#after-event.
pub mod observer;
/// Последовательный эталон: docs/d3/a10-ledger.md#reference.
pub mod reference;
/// Команды программы `p0`: docs/d4/a19-verification.md#commands.
pub mod runs;
/// Вторая программа чтения для ДП-07. Её меняет только автор, который не читал `types` (orvion-kls.6).
pub mod second_reader;
/// Минимальная трасса: docs/d4/a19-verification.md#shrink.
pub mod shrink;
/// Вердикт прогона: docs/d4/a19-verification.md#run.
pub mod verdict;

#[cfg(test)]
mod compare;
#[cfg(test)]
mod examples;
#[cfg(test)]
mod pairs;
