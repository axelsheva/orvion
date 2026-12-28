//! Байты записей ядра P1: docs/d2/format.md. Чтение и запись — функции [`read`] и [`write`].
//!
//! Чтение проверяет только сами байты. Чего оно не проверяет: docs/d2/format.md#not-read.

pub mod block;
pub mod node;
pub mod record;
pub mod root;
mod wire;

#[cfg(test)]
mod json;
#[cfg(test)]
mod samples;

pub use wire::{List, Num, Refusal, Rule, Valid, Wire, read, write};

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
