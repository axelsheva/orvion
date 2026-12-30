//! Голоса, сертификаты, блок и подтверждение по X: docs/d2/format.md#votes, docs/d2/format.md#block.

use crate::moves::{CheckedEntry, CopiesEntry, MovingEntry};
use crate::record::{
    Algorithm, Hash, Intent, Number, OpId, Permit, Positive, Record, RequestKey, Signature, Spot,
    Version,
};
use crate::registry::ReadyEntry;
use crate::wire::{List, Num, Refusal, Rule, Valid, code, record, variant, write};
use types::Label;

pub type Round = Num<4, 0, { u32::MAX as u64 }>;
/// Место валидатора в составе эпохи, с нуля.
pub type Index = Num<2, 0, 99>;
/// Миллисекунды от 1 января 1970 года UTC, до конца 9999 года.
pub type Time = Num<8, 0, 253_402_300_799_999>;
/// Заголовок и тело вместе, байт.
pub const BLOCK_MAX: usize = 983_040;

code! {
    /// Вид голоса — это и байт назначения подписи.
    VoteKind { 0x81 Prevote "предголос", 0x82 Precommit "голос", }
    ProposalKind { 0x80 Proposal "предложение", }
    RoundKind { 1 Skip "пропуск", 2 Precommits "голоса", }
}

record! {
    /// Шесть полей, общих для голосов, сертификатов и заголовка.
    Place {
        "genesis_id" genesis_id: Hash,
        "chain_id" chain_id: Label,
        "комитет" committee: Label,
        "epoch" epoch: Number,
        "rules_v" rules_v: Version,
        "h" height: Positive,
    }
    /// Подписанные байты предголоса и голоса. Без ID блока голос пустой.
    VoteMessage {
        "вид" kind: VoteKind,
        "алгоритм" algorithm: Algorithm,
        "" place: Place,
        "r" round: Round,
        "за" target: Option<Hash>,
    }
    ProposalMessage {
        "вид" kind: ProposalKind,
        "алгоритм" algorithm: Algorithm,
        "" place: Place,
        "r" round: Round,
        "блок" block: Hash,
        "vr" valid_round: Option<Round>,
    }
    Vote {
        "сообщение" message: VoteMessage,
        "номер" index: Index,
        "подпись" signature: Signature,
    }
    Proposal {
        "сообщение" message: ProposalMessage,
        "номер" index: Index,
        "подпись" signature: Signature,
    }
    /// Кворум предголосов или сертификат высоты: их различает `kind`.
    Quorum {
        "версия" version: Version,
        "вид" kind: VoteKind,
        "алгоритм" algorithm: Algorithm,
        "" place: Place,
        "r" round: Round,
        "блок" block: Hash,
        "подписи" signatures: Valid<List<Signed, 1, 100>>,
    }
    Signed {
        "номер" index: Index,
        "подпись" signature: Signature,
    }
    RoundCertificate {
        "версия" version: Version,
        "тип" kind: RoundKind,
        "алгоритм" algorithm: Algorithm,
        "" place: Place,
        "r" round: Round,
        "подписи" votes: Valid<List<RoundVote, 1, 100>>,
    }
    RoundVote {
        "номер" index: Index,
        "вид" kind: VoteKind,
        "за" target: Option<Hash>,
        "подпись" signature: Signature,
    }
    Header {
        "версия" version: Version,
        "" place: Place,
        "прежний" parent: Hash,
        "время" time: Time,
        "корень" root: Hash,
        "хеш журнала" journal: Hash,
        "записей" records: Num<4, 1, 65_535>,
        "хеш тела" body: Hash,
    }
    /// Заголовок чужого блока и его сертификат высоты.
    Source {
        "заголовок" header: Header,
        "сертификат" certificate: Quorum,
    }
    Body {
        "версия" version: Version,
        "источники" sources: List<Valid<Source>, 0, 65_535>,
        "входы" entries: List<Entry, 0, 65_535>,
        "записи" records: List<Record, 1, 65_535>,
    }
    Block {
        "заголовок" header: Header,
        "тело" body: Body,
    }
    Submit {
        "запрос" request: RequestKey,
        "намерение" intent: Intent,
        "разрешение" permit: Permit,
        "обращение" appeal: Permit,
    }
    Status {
        "запрос" request: RequestKey,
        "op_id" op_id: OpId,
        "expiry" expiry: Positive,
        "обращение" appeal: Permit,
    }
    Confirm {
        "источник" source: Spot,
        "путь" path: RecordPath,
    }
    /// Путь до записи. Сходится ли он с заголовком, чтение не проверяет.
    RecordPath {
        "прежний хеш журнала" before: Hash,
        "место" place: Spot,
        "соседи" siblings: List<Hash, 0, 16>,
        "запись" record: Record,
    }
    /// Подтверждение по X.
    Confirmation {
        "версия" version: Version,
        "источник" source: Valid<Source>,
        "путь" path: RecordPath,
    }
}

variant! {
    /// Вход блока. Код 16 описан в docs/d2/format-net.md#registry, коды 17–19 — в docs/d2/format-move.md#inputs.
    Entry {
        1 Submit(Box<Submit>) "подача",
        2 Status(Box<Status>) "статус",
        3 Confirm(Box<Confirm>) "подтверждение",
        16 Ready(Box<ReadyEntry>) "готовность",
        17 Checked(Box<CheckedEntry>) "снимок сверен",
        18 Moving(Box<MovingEntry>) "готовность к переносу",
        19 Copies(Box<CopiesEntry>) "копии проверены",
    }
}

/// Номера строго растут: нет ни второго порядка, ни двух подписей одного валидатора.
fn ascending<T>(items: &[T], index: impl Fn(&T) -> Index) -> Result<(), Refusal> {
    if items.is_sorted_by(|a, b| index(a) < index(b)) {
        Ok(())
    } else {
        Err(Refusal::Order)
    }
}

impl Rule for List<Signed, 1, 100> {
    fn check(&self) -> Result<(), Refusal> {
        ascending(self.as_slice(), |s| s.index)
    }
}

impl Rule for List<RoundVote, 1, 100> {
    fn check(&self) -> Result<(), Refusal> {
        ascending(self.as_slice(), |v| v.index)
    }
}

/// В типе «голоса» предголосов нет.
impl Rule for RoundCertificate {
    fn check(&self) -> Result<(), Refusal> {
        let precommit = |v: &RoundVote| v.kind == VoteKind::Precommit;
        if self.kind == RoundKind::Skip || self.votes.as_slice().iter().all(precommit) {
            Ok(())
        } else {
            Err(Refusal::Link)
        }
    }
}

/// Блок подтверждает только сертификат высоты.
pub(crate) fn certified(certificate: &Quorum) -> Result<(), Refusal> {
    if certificate.kind == VoteKind::Precommit {
        Ok(())
    } else {
        Err(Refusal::Link)
    }
}

impl Rule for Source {
    fn check(&self) -> Result<(), Refusal> {
        certified(&self.certificate)
    }
}

impl Rule for Block {
    fn check(&self) -> Result<(), Refusal> {
        if write(self).len() <= BLOCK_MAX {
            Ok(())
        } else {
            Err(Refusal::Limit)
        }
    }
}
