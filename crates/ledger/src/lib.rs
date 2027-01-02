//! Правила учёта одной роли: docs/d2/a06-architecture.md#p0.

pub mod decision;
pub mod intake;
pub mod local;
pub mod message;
pub mod participant;
pub mod record;
pub mod state;

#[cfg(test)]
mod committee;
#[cfg(test)]
mod tests {
    #[test]
    fn empty() {}
}
