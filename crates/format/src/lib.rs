//! Байты записей ядра P1: docs/d2/format.md, сети и реестра: docs/d2/format-net.md, переноса: docs/d2/format-move.md. Чтение и запись — функции [`read`] и [`write`].
//! Снимок целиком проверяет [`snapshot`].
//!
//! Чтение проверяет только сами байты. Чего оно не проверяет: docs/d2/format.md#not-read.

pub mod block;
pub mod moves;
pub mod net;
pub mod node;
pub mod proof;
pub mod record;
pub mod registry;
pub mod root;
pub mod snapshot;
pub mod votes;
mod wire;

#[cfg(test)]
mod json;
#[cfg(test)]
mod move_samples;
#[cfg(test)]
mod net_samples;
#[cfg(test)]
mod proof_samples;
#[cfg(test)]
mod samples;
#[cfg(test)]
mod snapshot_samples;

pub use wire::{Coded, List, Num, Refusal, Rule, Valid};

use aws_lc_rs::digest::{Context, SHA256};
use wire::Wire;

/// Вид записи, который читают и пишут целиком. Полей без проверенного правила здесь нет:
/// у [`Valid`] правило выполнено, а сам [`Wire`] снаружи не виден.
pub trait Kind: Wire {
    /// Предел длины. Его сверяют до разбора полей.
    const MAX: usize = usize::MAX;
}

// Приветствие и подтверждение пары — единственные сообщения класса 0.
impl Kind for net::Hello {
    const MAX: usize = net::Class::Hello.limit();
}

impl Kind for net::Agree {
    const MAX: usize = net::Class::Hello.limit();
}

impl Kind for Valid<registry::Genesis> {
    const MAX: usize = registry::GENESIS_MAX;
}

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
    net::AddressMessage,
    net::SourceMessage,
    net::SliceQuestion,
    moves::CheckedMessage,
    moves::MovingMessage,
    moves::CopyMessage,
    Valid<moves::SnapshotHead>,
    Valid<moves::Element>,
}

/// Прочитать ровно одну запись. Её вид знает вызывающий.
pub fn read<T: Kind>(bytes: &[u8]) -> Result<T, Refusal> {
    if bytes.len() > T::MAX {
        return Err(Refusal::Limit);
    }
    wire::read(bytes)
}

pub fn write<T: Kind>(value: &T) -> Vec<u8> {
    wire::write(value)
}

/// SHA-256 от байта назначения и данных: docs/d2/format.md#purposes.
pub fn hash(purpose: u8, data: &[u8]) -> [u8; 32] {
    hash_of(purpose, &[data])
}

/// То же для данных из нескольких кусков: их не склеивают в новый буфер.
fn hash_of(purpose: u8, pieces: &[&[u8]]) -> [u8; 32] {
    let mut context = Context::new(&SHA256);
    context.update(&[purpose]);
    for piece in pieces {
        context.update(piece);
    }
    let mut out = [0; 32];
    out.copy_from_slice(context.finish().as_ref());
    out
}
