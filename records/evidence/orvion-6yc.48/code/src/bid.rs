//! Раздел «Закрытая ставка» у B: байты вызова, проверки A13 #checks и #bid, записи ответа.
//! Доказательство проверяет `verify`, которую передаёт вызывающий. Wasm здесь нет: программу заменяет код ниже.
use crate::ledger::{Program, X};
use crate::node::{Kind, Raw};
use sha2::{Digest, Sha256};
use sha3::Shake256;
use sha3::digest::{ExtendableOutput, Update, XofReader};
use std::collections::BTreeMap;

/// Назначение и версия обязательства, одна для обоих отношений. В таблице назначений D2 байт свободен.
pub const LABEL: u8 = 0x0c;
/// Назначение хеша места, тоже свободный байт.
const PLACE: u8 = 0x0d;
/// ADR 0006 #candidates.
pub const MAX_PROOF: usize = 65_536;
/// A13 #meter.
pub const VERIFY: u32 = 200_000;
/// Число опыта вместо расхода программы: Wasm не исполняют.
pub const RUN: u32 = 6_000;

/// Место: контракт и раздел этой сети. Имя раздела дополнено нулями до 16 байт, как в позиции.
pub fn place(genesis: &Raw, contract: &Raw, section: &[u8; 16]) -> Raw {
    let mut h = Sha256::new();
    for part in [&[PLACE][..], genesis, contract, section] {
        Digest::update(&mut h, part);
    }
    h.finalize().into()
}

/// 73 байта под хешем: метка, место, цена старшим байтом вперёд, добавка.
pub fn preimage(place: &Raw, price: u64, salt: &Raw) -> [u8; 73] {
    let mut out = [0; 73];
    out[0] = LABEL;
    out[1..33].copy_from_slice(place);
    out[33..41].copy_from_slice(&price.to_be_bytes());
    out[41..].copy_from_slice(salt);
    out
}

pub fn commitment(place: &Raw, price: u64, salt: &Raw) -> Raw {
    let mut h = Shake256::default();
    h.update(&preimage(place, price, salt));
    let mut out = [0; 32];
    h.finalize_xof().read(&mut out);
    out
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Relation {
    Bid,
    Reveal,
}

/// Открытая часть утверждения. Её собирает узел.
#[derive(Clone, Debug, PartialEq)]
pub struct Statement {
    pub relation: Relation,
    pub commitment: Raw,
    pub place: Raw,
    /// Наибольшая цена у ставки, цена у раскрытия.
    pub value: u64,
}

impl Statement {
    /// Вторая запись условий обычным кодом: с ней сверяют отношения библиотеки.
    pub fn holds(&self, price: u64, salt: &Raw) -> bool {
        let range = match self.relation {
            Relation::Bid => 1 <= price && price <= self.value,
            Relation::Reveal => price == self.value,
        };
        range && commitment(&self.place, price, salt) == self.commitment
    }
}

/// Тело CALL. Ключи не пишем: обе функции читают `cond` и пишут `bid/обязательство`.
#[derive(Clone, Debug, PartialEq)]
pub struct Call {
    pub contract: Raw,
    pub section: [u8; 16],
    pub program: Raw,
    pub source: Option<Raw>,
    pub function: String,
    pub limit: u32,
    pub commitment: Raw,
    pub value: u64,
    pub proof: Vec<u8>,
}

impl Call {
    pub fn bytes(&self) -> Vec<u8> {
        let source = self.source.map_or(vec![0], |s| [&[1][..], &s].concat());
        let name = self.function.as_bytes();
        [
            &self.contract[..],
            &self.section,
            &self.program,
            &source,
            &[u8::try_from(name.len()).expect("имя функции до 255 байт")],
            name,
            &self.limit.to_be_bytes(),
            &self.commitment,
            &self.value.to_be_bytes(),
            &self.proof,
        ]
        .concat()
    }

    /// Доказательство стоит последним и занимает остаток тела.
    pub fn read(mut body: &[u8]) -> Option<Self> {
        fn take<const N: usize>(from: &mut &[u8]) -> Option<[u8; N]> {
            let (head, rest) = from.split_first_chunk()?;
            *from = rest;
            Some(*head)
        }
        let from = &mut body;
        let (contract, section, program) = (take(from)?, take(from)?, take(from)?);
        let source = match take::<1>(from)?[0] {
            0 => None,
            1 => Some(take(from)?),
            _ => return None,
        };
        let length = take::<1>(from)?[0];
        let (name, rest) = from.split_at_checked(length.into())?;
        *from = rest;
        Some(Self {
            contract,
            section,
            program,
            source,
            function: String::from_utf8(name.to_vec()).ok()?,
            limit: u32::from_be_bytes(take(from)?),
            commitment: take(from)?,
            value: u64::from_be_bytes(take(from)?),
            proof: from.to_vec(),
        })
    }

    pub fn of(x: &X) -> Option<Self> {
        match &x.op.kind {
            Kind::Call { body } => Self::read(body),
            _ => None,
        }
    }
}

/// Контекст доказательства функции: `связь` той же X с пустым доказательством функции.
pub fn context(x: &X) -> Raw {
    let mut x = x.clone();
    let mut call = Call::of(&x).expect("вызов");
    call.proof.clear();
    x.op.kind = Kind::Call { body: call.bytes() };
    x.id()
}

/// Условия аукциона. Опыт ставит их руками: «Создать» требует открытого источника.
#[derive(Clone, Debug, PartialEq)]
pub struct Cond {
    pub most: u64,
    pub h1: u64,
    pub h2: u64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Bid {
    pub height: u64,
    pub price: Option<u64>,
}

/// Причины из D2 format-call #codes.
pub const CONFLICT: u8 = 2;
pub const VERSION: u8 = 6;
pub const RESOURCE: u8 = 8;
pub const PROGRAM: u8 = 9;
pub const PROOF_INVALID: u8 = 10;

#[derive(Clone, Debug, PartialEq)]
pub enum Record {
    Ready { key: Raw, bid: Bid, spent: u32 },
    Refused { reason: u8, code: u8, spent: u32 },
}

impl Record {
    pub fn bytes(&self) -> Vec<u8> {
        match self {
            Self::Ready { key, bid, spent } => {
                let price = bid.price.map_or(vec![], |p| p.to_be_bytes().to_vec());
                let height = bid.height.to_be_bytes();
                [&[1][..], key, &height, &price, &spent.to_be_bytes()].concat()
            }
            Self::Refused {
                reason,
                code,
                spent,
            } => [&[2, *reason, *code][..], &spent.to_be_bytes()].concat(),
        }
    }
}

pub struct Section {
    pub genesis: Raw,
    pub contract: Raw,
    pub name: [u8; 16],
    pub program: Raw,
    pub cond: Option<Cond>,
    pub bids: BTreeMap<Raw, Bid>,
    /// Ответы по X. Готовый и не применённый держит свой ключ.
    pub records: BTreeMap<Raw, (Program, Record)>,
    open: BTreeMap<Raw, Raw>,
}

/// `None` — проверка недоступна.
pub type Verify<'a> = &'a dyn Fn(&Statement, &Raw, &[u8]) -> Option<bool>;

impl Section {
    pub fn new(genesis: Raw, contract: Raw, name: [u8; 16], program: Raw, cond: Cond) -> Self {
        Self {
            genesis,
            contract,
            name,
            program,
            cond: Some(cond),
            bids: BTreeMap::new(),
            records: BTreeMap::new(),
            open: BTreeMap::new(),
        }
    }

    /// Ответ B на запрос подготовки. `None` — узел не знает ответа и не голосует.
    pub fn prepare(&mut self, height: u64, x: &X, verify: Verify) -> Option<(Program, Record)> {
        let id = x.id();
        if let Some(answer) = self.records.get(&id) {
            return Some(answer.clone());
        }
        let answer = self.answer(height, x, verify)?;
        if let Record::Ready { key, .. } = &answer.1 {
            self.open.insert(id, *key);
        }
        self.records.insert(id, answer.clone());
        Some(answer)
    }

    fn answer(&self, height: u64, x: &X, verify: Verify) -> Option<(Program, Record)> {
        let refused = |program, reason, code, spent| {
            let record = Record::Refused {
                reason,
                code,
                spent,
            };
            Some((program, record))
        };
        // Строка 1. Тело, которое не читается, до B не доходит: его отклоняет форма у D.
        let call = Call::of(x)?;
        let relation = match call.function.as_str() {
            "bid" => Relation::Bid,
            "reveal" => Relation::Reveal,
            _ => return refused(Program::Refuses, VERSION, 0, 0),
        };
        let here = (call.contract, call.section, call.program);
        let known = here == (self.contract, self.name, self.program);
        if !known || call.source.is_some() || call.proof.is_empty() {
            return refused(Program::Refuses, VERSION, 0, 0);
        }
        // Строка 2.
        if self.open.values().any(|key| *key == call.commitment) {
            return refused(Program::Refuses, CONFLICT, 0, 0);
        }
        // Строка 3.
        if call.limit < VERIFY + RUN {
            return refused(Program::Refuses, RESOURCE, 0, call.limit);
        }
        // Строка 4. Место узел считает сам по полям X.
        let statement = Statement {
            relation,
            commitment: call.commitment,
            place: place(&self.genesis, &call.contract, &call.section),
            value: call.value,
        };
        if !verify(&statement, &context(x), &call.proof)? {
            return refused(Program::Fails, PROOF_INVALID, 0, VERIFY);
        }
        // Строка 7: открытая часть функции.
        match self.run(height, relation, &call) {
            Ok(bid) => {
                let (key, spent) = (call.commitment, VERIFY + RUN);
                Some((Program::Writes, Record::Ready { key, bid, spent }))
            }
            Err(code) => refused(Program::Fails, PROGRAM, code, VERIFY + RUN),
        }
    }

    /// Порядок ошибок A13 #bid: у «Поставить» 3, 5, 1, 2, у «Раскрыть» 3, 1, 4, 6.
    fn run(&self, height: u64, relation: Relation, call: &Call) -> Result<Bid, u8> {
        let cond = self.cond.as_ref().ok_or(3)?;
        let bid = self.bids.get(&call.commitment);
        match relation {
            Relation::Bid if call.value != cond.most => Err(5),
            Relation::Bid if height > cond.h1 => Err(1),
            Relation::Bid if bid.is_some() => Err(2),
            Relation::Bid => Ok(Bid {
                height,
                price: None,
            }),
            Relation::Reveal if height <= cond.h1 || height > cond.h2 => Err(1),
            Relation::Reveal => match bid.ok_or(4)? {
                Bid { price: Some(_), .. } => Err(6),
                Bid { height, .. } => Ok(Bid {
                    height: *height,
                    price: Some(call.value),
                }),
            },
        }
    }

    /// Итог D. Записи вводит только COMMIT готового ответа.
    pub fn finish(&mut self, x: &X, commit: bool) {
        let id = x.id();
        self.open.remove(&id);
        if let (true, Some((_, Record::Ready { key, bid, .. }))) = (commit, self.records.get(&id)) {
            self.bids.insert(*key, bid.clone());
        }
    }
}
