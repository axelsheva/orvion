//! Байты записей ядра P1: docs/d2/format.md. Чтение и запись добавляет orvion-x09.6.

use aws_lc_rs::digest::{Context, SHA256};

/// SHA-256 от байта назначения и данных: docs/d2/format.md#purposes.
pub fn hash(purpose: u8, data: &[u8]) -> [u8; 32] {
    let mut context = Context::new(&SHA256);
    context.update(&[purpose]);
    context.update(data);
    let mut out = [0; 32];
    out.copy_from_slice(context.finish().as_ref());
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Стандартный пример SHA-256 для «abc»: назначение — первая буква.
    #[test]
    fn known_hash() {
        let hex: String = hash(b'a', b"bc")
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        assert_eq!(
            hex,
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }
}
