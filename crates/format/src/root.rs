//! Ключ, корни комитета и доказательство ключа: docs/d2/format.md#root.

use crate::record::{Hash, Nothing, Number, OpId, Position, Version};
use crate::wire::{Input, List, Refusal, Rule, Valid, Wire, code, record, variant};

code! {
    BalanceName {
        1 Free "free",
        2 Reserved "reserved",
        3 OrderReserved "order_reserved",
        4 Pledged "pledged",
        5 AccruedFee "accrued_fee",
    }
}

record! {
    BalanceKey {
        "позиция" position: Position,
        "имя" name: BalanceName,
    }
    SpentKey {
        "позиция" position: Position,
        "replay_key" replay_key: [u8; 16],
    }
    /// Диапазон позиций: начало входит, конец не входит.
    Row {
        "начало" start: [u8; 33],
        "конец" end: [u8; 33],
        "корень" root: Hash,
    }
    Roots {
        "строки" rows: Valid<List<Valid<Row>, 0, 1_024>>,
        "служебное дерево" service: Hash,
    }
    OtherLeaf {
        "путь" path: Hash,
        "хеш значения" value: Hash,
    }
    /// Начало доказательства: от вида ключа зависит, как читать его конец.
    ProofHead {
        "версия" version: Version,
        "ключ" key: Key,
        "корни" roots: Roots,
        "соседи" siblings: List<Hash, 0, 256>,
    }
}

variant! {
    /// Ключ корня. Коды 16–19 заняты ключами реестра.
    Key {
        1 Balance(BalanceKey) "остаток",
        2 Burned(Nothing) "сжигание",
        3 Spent(SpentKey) "израсходован",
    }
    SumEnd {
        1 Value(Number) "значение",
        2 Empty(Nothing) "пусто",
        3 Other(OtherLeaf) "чужой лист",
    }
    SpentEnd {
        1 Value(OpId) "значение",
        2 Empty(Nothing) "пусто",
        3 Other(OtherLeaf) "чужой лист",
    }
}

impl Rule for Row {
    fn check(&self) -> Result<(), Refusal> {
        if self.start < self.end {
            Ok(())
        } else {
            Err(Refusal::Link)
        }
    }
}

impl Rule for List<Valid<Row>, 0, 1_024> {
    fn check(&self) -> Result<(), Refusal> {
        if self.as_slice().is_sorted_by(|a, b| a.end <= b.start) {
            Ok(())
        } else {
            Err(Refusal::Order)
        }
    }
}

/// Конец доказательства: значение, пусто или чужой лист.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum End {
    Sum(SumEnd),
    Spent(SpentEnd),
}

/// Доказательство ключа. Сходится ли оно с корнем, чтение не проверяет.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeyProof {
    head: ProofHead,
    end: End,
}

impl KeyProof {
    pub fn new(head: ProofHead, end: End) -> Result<Self, Refusal> {
        match (&head.key, &end) {
            (Key::Balance(_) | Key::Burned(_), End::Sum(_)) | (Key::Spent(_), End::Spent(_)) => {
                Ok(Self { head, end })
            }
            _ => Err(Refusal::Link),
        }
    }

    pub fn head(&self) -> &ProofHead {
        &self.head
    }

    pub fn end(&self) -> &End {
        &self.end
    }
}

impl Wire for KeyProof {
    fn get(input: &mut Input<'_>) -> Result<Self, Refusal> {
        let head = ProofHead::get(input)?;
        let end = match head.key {
            Key::Balance(_) | Key::Burned(_) => End::Sum(Wire::get(input)?),
            Key::Spent(_) => End::Spent(Wire::get(input)?),
        };
        Ok(Self { head, end })
    }

    fn put(&self, out: &mut Vec<u8>) {
        self.head.put(out);
        match &self.end {
            End::Sum(end) => end.put(out),
            End::Spent(end) => end.put(out),
        }
    }

    #[cfg(test)]
    fn show(&self) -> crate::json::Json {
        let end = match &self.end {
            End::Sum(end) => end.show(),
            End::Spent(end) => end.show(),
        };
        crate::json::Json::record([("", self.head.show()), ("конец", end)])
    }
}
