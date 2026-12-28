//! Журнал узла: docs/d2/format.md#node-journal. Группы и блоки по 4 096 байт — дело хранилища.

use crate::block::{Block, Quorum, certified};
use crate::hash;
use crate::record::{Hash, Number, Positive, Version};
use crate::wire::{Coded, Input, Num, Refusal, Rule, Valid, Wire, read, record, variant, write};

/// Наибольшая длина данных одной записи. Блок с сертификатом меньше: до 1 314 300 байт.
pub const DATA_MAX: u32 = 2_097_152;

record! {
    /// Принятый блок и его сертификат высоты.
    Decided {
        "блок" block: Valid<Block>,
        "сертификат" certificate: Quorum,
    }
    Snapshot {
        "версия" version: Version,
        "h" height: Positive,
        "хеш снимка" snapshot: Hash,
        "корень" root: Hash,
    }
    /// Граница журнала узла: 170 байт.
    Boundary {
        "версия" version: Version,
        "номер журнала" journal: Hash,
        "группа" group: Number,
        "последняя запись" last: Number,
        "хеш последней записи" last_hash: Hash,
        "файл конца" end_file: Positive,
        "место конца" end_place: Num<8, 0, 67_108_864>,
        "первый нужный файл" first_file: Positive,
        "хеш перед ним" before_first: Hash,
        "хеш границы" hash: Hash,
    }
}

impl Rule for Decided {
    fn check(&self) -> Result<(), Refusal> {
        certified(&self.certificate)
    }
}

impl Boundary {
    /// Каким обязан быть `hash`: хеш `41` от всех полей перед ним.
    pub fn expected_hash(&self) -> Hash {
        let bytes = write(self);
        hash(0x41, &bytes[..bytes.len() - 32])
    }
}

variant! {
    /// Данные записи журнала узла. Остальные коды заняты журналом голосов.
    NodeData {
        1 Block(Box<Valid<Decided>>) "блок",
        2 Snapshot(Snapshot) "снимок",
    }
}

/// Запись журнала: узла или голосов. Верен ли `hash`, чтение не проверяет: нужен хеш прежней записи.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Frame<D> {
    pub number: Positive,
    pub data: D,
    pub hash: Hash,
}

pub type NodeFrame = Frame<NodeData>;

impl<D: Coded> Frame<D> {
    /// Каким обязан быть `hash` после записи с хешем `before`. У первой записи это номер журнала.
    pub fn expected_hash(&self, before: &Hash) -> Hash {
        let mut bytes = before.to_vec();
        self.number.put(&mut bytes);
        self.data.put(&mut bytes);
        hash(0x40, &bytes)
    }
}

impl<D: Coded> Wire for Frame<D> {
    fn get(input: &mut Input<'_>) -> Result<Self, Refusal> {
        let length = u32::from_be_bytes(input.array()?);
        if !(1..=DATA_MAX).contains(&length) {
            return Err(Refusal::Limit);
        }
        let number = Wire::get(input)?;
        // Код стоит перед данными, поэтому чужой код называют раньше обрыва данных.
        if input.first().is_some_and(|code| !D::CODES.contains(&code)) {
            return Err(Refusal::Code);
        }
        Ok(Self {
            number,
            data: read(input.take(1 + length as usize)?)?,
            hash: Wire::get(input)?,
        })
    }

    fn put(&self, out: &mut Vec<u8>) {
        let data = write(&self.data);
        // Код в длину не входит. Пределы блока и сертификата держат данные ниже `DATA_MAX`.
        out.extend_from_slice(&(data.len() as u32 - 1).to_be_bytes());
        self.number.put(out);
        out.extend_from_slice(&data);
        self.hash.put(out);
    }

    #[cfg(test)]
    fn show(&self) -> crate::json::Json {
        let data = self.data.show();
        let [kind, data] = data.list() else {
            panic!("не вариант")
        };
        crate::json::Json::record([
            ("номер", self.number.show()),
            ("вид", kind.clone()),
            ("данные", data.clone()),
            ("хеш", self.hash.show()),
        ])
    }
}
