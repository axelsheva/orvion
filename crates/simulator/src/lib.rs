// Связь из A06.2 без кода: иначе Cargo предупреждает о лишней зависимости.
use ledger as _;
use types as _;

pub mod sender;

#[cfg(test)]
mod tests {
    #[test]
    fn empty() {}
}
