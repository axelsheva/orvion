//! Байты записей ядра P1: docs/d2/format.md. Чтение и запись — функции [`read`] и [`write`].
//!
//! Чтение проверяет только сами байты. Чего оно не проверяет: docs/d2/format.md#not-read.

pub mod block;
pub mod node;
pub mod proof;
pub mod record;
pub mod root;
pub mod votes;
mod wire;

#[cfg(test)]
mod json;
#[cfg(test)]
mod proof_samples;
#[cfg(test)]
mod samples;

pub use wire::{Coded, List, Num, Refusal, Rule, Valid};

use aws_lc_rs::digest::{Context, SHA256};
use wire::Wire;

/// Вид записи, который читают и пишут целиком. Полей без проверенного правила здесь нет:
/// у [`Valid`] правило выполнено, а сам [`Wire`] снаружи не виден.
pub trait Kind: Wire {}

macro_rules! kinds {
    ($($kind:ty,)*) => { $(impl Kind for $kind {})* };
}

kinds! {
    record::Intent,
    record::OpId,
    record::RequestId,
    record::RequestKey,
    record::Binding,
    record::Permit,
    record::Record,
    // Подписанные байты: их пишут отдельно от подписи.
    block::ProposalMessage,
    block::VoteMessage,
    block::Proposal,
    block::Vote,
    block::Quorum,
    Valid<block::RoundCertificate>,
    block::Header,
    block::Body,
    Valid<block::Block>,
    block::Confirmation,
    root::Key,
    root::Roots,
    root::KeyProof,
    node::NodeFrame,
    node::Boundary,
    votes::ReadyMessage,
    votes::VoteFrame,
}

/// Прочитать ровно одну запись. Её вид знает вызывающий.
pub fn read<T: Kind>(bytes: &[u8]) -> Result<T, Refusal> {
    wire::read(bytes)
}

pub fn write<T: Kind>(value: &T) -> Vec<u8> {
    wire::write(value)
}

/// SHA-256 от байта назначения и данных: docs/d2/format.md#purposes.
pub fn hash(purpose: u8, data: &[u8]) -> [u8; 32] {
    let mut context = Context::new(&SHA256);
    context.update(&[purpose]);
    context.update(data);
    let mut out = [0; 32];
    out.copy_from_slice(context.finish().as_ref());
    out
}
