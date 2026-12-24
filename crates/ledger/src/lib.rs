// Связь из A06.2 без кода: иначе Cargo предупреждает о лишней зависимости.
use types as _;

#[cfg(test)]
mod tests {
    #[test]
    fn empty() {}
}
