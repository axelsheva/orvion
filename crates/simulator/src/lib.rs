// Связь из A06.2 без кода: иначе Cargo предупреждает о лишней зависимости.
use ledger as _;
use types as _;

pub mod input;
pub mod model;
pub mod random;

#[cfg(test)]
mod tests {
    #[test]
    fn empty() {}
}
