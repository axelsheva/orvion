//! Журнал узла: docs/d2/format.md#node-journal. Группы и блоки по 4 096 байт — дело хранилища.

use crate::block::{Block, Quorum, certified};
use crate::hash;
use crate::record::{Hash, Number, Positive, Version};
use crate::wire::{Input, Num, Refusal, Rule, Valid, Wire, code, read, record, write};

/// Наибольшая длина данных одной записи. Блок с сертификатом меньше: до 1 314 300 байт.
pub const DATA_MAX: u32 = 2_097_152;

code! {
    /// Коды 16–37 заняты журналом голосов.
    FrameKind { 1 Block "блок", 2 Snapshot "снимок", }
}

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

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FrameData {
    Block(Box<Valid<Decided>>),
    Snapshot(Snapshot),
}

/// Запись журнала узла. Верен ли `hash`, чтение не проверяет: нужен хеш прежней записи.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Frame {
    pub number: Positive,
    pub data: FrameData,
    pub hash: Hash,
}

impl Frame {
    /// Каким обязан быть `hash` после записи с хешем `before`. У первой записи это номер журнала.
    pub fn expected_hash(&self, before: &Hash) -> Hash {
        let mut bytes = before.to_vec();
        self.number.put(&mut bytes);
        self.data.kind().put(&mut bytes);
        self.data.put(&mut bytes);
        hash(0x40, &bytes)
    }
}

impl FrameData {
    fn kind(&self) -> FrameKind {
        match self {
            Self::Block(_) => FrameKind::Block,
            Self::Snapshot(_) => FrameKind::Snapshot,
        }
    }

    fn put(&self, out: &mut Vec<u8>) {
        match self {
            Self::Block(decided) => decided.put(out),
            Self::Snapshot(snapshot) => snapshot.put(out),
        }
    }
}

impl Wire for Frame {
    fn get(input: &mut Input<'_>) -> Result<Self, Refusal> {
        let length = u32::from_be_bytes(input.array()?);
        if !(1..=DATA_MAX).contains(&length) {
            return Err(Refusal::Limit);
        }
        let number = Wire::get(input)?;
        let kind = FrameKind::get(input)?;
        let data = input.take(length as usize)?;
        Ok(Self {
            number,
            data: match kind {
                FrameKind::Block => FrameData::Block(read(data)?),
                FrameKind::Snapshot => FrameData::Snapshot(read(data)?),
            },
            hash: Wire::get(input)?,
        })
    }

    fn put(&self, out: &mut Vec<u8>) {
        let mut data = Vec::new();
        self.data.put(&mut data);
        // Пределы блока и сертификата держат данные ниже `DATA_MAX`.
        out.extend_from_slice(&(data.len() as u32).to_be_bytes());
        self.number.put(out);
        self.data.kind().put(out);
        out.extend_from_slice(&data);
        self.hash.put(out);
    }

    #[cfg(test)]
    fn show(&self) -> crate::json::Json {
        let data = match &self.data {
            FrameData::Block(decided) => decided.show(),
            FrameData::Snapshot(snapshot) => snapshot.show(),
        };
        crate::json::Json::record([
            ("номер", self.number.show()),
            ("вид", self.data.kind().show()),
            ("данные", data),
            ("хеш", self.hash.show()),
        ])
    }
}
