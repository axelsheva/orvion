use std::fmt::Debug;
use std::hash::Hash;

use crate::value::{Label, OpId};

/// Чем обозначены право, X и ключи запроса: docs/adr/0009-ledger-identity.md#committee.
/// Сам набор ничего не хранит, его сравнения нужны только выводам `derive`.
pub trait Ids: Clone + Copy + Debug + Eq + Hash {
    /// Право на средства. Им же называют полномочие запроса и разрешение.
    type Right: Clone + Debug + Ord + Hash;
    /// X.
    type Op: Clone + Debug + Ord + Hash;
    type ReplayKey: Clone + Debug + Ord + Hash;
    type RequestId: Clone + Debug + Eq + Hash;
    /// Карта «право → комитет».
    type Homes: Clone + Debug + Eq;

    /// Комитет, который ведёт право.
    fn home(homes: &Self::Homes, right: &Self::Right) -> Label;
}

/// Метки P0: у каждого права своя роль, поэтому комитет права — само право.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Marks;

impl Ids for Marks {
    type Right = Label;
    type Op = OpId;
    type ReplayKey = Label;
    type RequestId = Label;
    type Homes = ();

    fn home((): &(), right: &Label) -> Label {
        right.clone()
    }
}
