//! Состав, genesis, записи и ключи реестра: docs/d2/format-net.md#committee, docs/d2/format-net.md#registry.

use crate::block::{Header, Place, Signed, Time};
use crate::hash;
use crate::record::{Algorithm, Ground, Hash, Number, Positive, PublicKey, Right, Version};
use crate::votes::{ReadyKind, ReadyMessage};
use crate::wire::{List, Refusal, Rule, Valid, Wire, code, link, order, record, write};
use std::collections::BTreeSet;
use types::{Label, MAX};

/// Наибольший файл genesis, байт.
pub const GENESIS_MAX: usize = 16_777_216;

code! {
    /// В записи PLAN сейчас читают только смену состава.
    ChangeKind { 1 Change "смена состава", }
    PlanKind { 1 Change "смена состава", 2 Move "перенос", }
    PlanState { 1 Planned "план", 2 Ready "готовность", 3 Passed "передан", 4 Cancelled "отменён", }
}

record! {
    Validator {
        "оператор" operator: Label,
        "алгоритм" algorithm: Algorithm,
        "ключ голоса" vote_key: PublicKey,
        "ключи узлов" node_keys: List<PublicKey, 1, 4>,
        "вес" weight: Positive,
    }
    /// Строка карты: начало входит, конец не входит.
    MapRow {
        "начало" start: [u8; 33],
        "конец" end: [u8; 33],
        "комитет" committee: Label,
    }
    NamedCommittee {
        "комитет" committee: Label,
        "состав" members: Committee,
    }
    Grant {
        "право" right: Right,
        "сумма" amount: Positive,
    }
    GenesisPlan {
        "вид" kind: PlanKind,
        "комитет" committee: Label,
        "номер" number: Positive,
        "состав" members: Committee,
    }
    Genesis {
        "версия" version: Version,
        "chain_id" chain_id: Label,
        "время" time: Time,
        "rules_v" rules_v: Version,
        "реестр" registry: Label,
        "комитеты" committees: Valid<List<NamedCommittee, 2, 64>>,
        "карта" map: MapRows,
        "остатки" grants: Valid<List<Grant, 0, 65_535>>,
        "планы" plans: Valid<List<GenesisPlan, 0, 1_024>>,
    }
    Plan {
        "вид" kind: ChangeKind,
        "комитет" committee: Label,
        "epoch" epoch: Positive,
        "номер" number: Positive,
        "состав" members: Committee,
    }
    Close {
        "план" plan: Ground,
        "номер" number: Positive,
        "снимок" snapshot: Hash,
    }
    ReadyRecord {
        "комитет" committee: Label,
        "epoch" epoch: Positive,
        "номер" number: Positive,
        "h" height: Positive,
        "блок" block: Hash,
        "снимок" snapshot: Hash,
    }
    /// Вход блока «готовность»: поля READY и подписи нового состава.
    ReadyEntry {
        "" ready: ReadyRecord,
        "алгоритм" algorithm: Algorithm,
        "подписи" signatures: Valid<List<Signed, 1, 100>>,
    }
    Handover {
        "комитет" committee: Label,
        "план" plan: Ground,
        "закрытие" closing: Ground,
        "готовность" ready: Ground,
        "h" height: Positive,
        "снимок" snapshot: Hash,
    }
    /// Контрольная точка. Эпоха, высота и корень стоят в заголовке её блока.
    Checkpoint {
        "номер" number: Positive,
        "прежняя" before: Hash,
        "карта" map: Number,
        "состав" members: Committee,
        "rules_v" rules_v: Version,
        "wire_v" wire_v: Version,
        "protection_v" protection_v: Version,
    }
    Freeze {
        "номер" number: Positive,
        "снимок" snapshot: Hash,
    }
    Cancel {
        "номер" number: Positive,
        "заморозка" freeze: Positive,
    }
    /// Ключ корня «комитет» или «план». Он же — тело запроса головы.
    OfCommittee { "комитет" committee: Label, }
    SnapshotMark {
        "h" height: Positive,
        "хеш" hash: Hash,
    }
    CommitteeValue {
        "epoch" epoch: Number,
        "состав" members: Committee,
        "начало" start: Hash,
        "время" time: Time,
        "первая" first: Positive,
        "снимок" snapshot: Option<SnapshotMark>,
    }
    PlanValue {
        "вид" kind: PlanKind,
        "номер" number: Positive,
        "состояние" state: PlanState,
        "высота" height: Positive,
    }
    RegistryValue {
        "точка" checkpoint: Number,
        "высота" height: Number,
        "rules_v" rules_v: Version,
        "заморозка" freeze: Option<Positive>,
    }
    MapValue {
        "номер" number: Number,
        "строки" rows: MapRows,
    }
}

/// Состав эпохи. Место в списке, с нуля, — номер валидатора в голосах.
pub type Committee = Valid<List<Validator, 4, 16>>;
pub type MapRows = Valid<List<Valid<MapRow>, 1, 1_024>>;

/// Сумма не больше предела чисел. Слагаемые не больше `MAX`, поэтому 65 535 штук в u64 помещаются.
fn sum(items: impl Iterator<Item = Positive>) -> Result<(), Refusal> {
    if items.map(Positive::get).sum::<u64>() <= MAX {
        Ok(())
    } else {
        Err(Refusal::Limit)
    }
}

fn unique<T: Ord>(mut items: impl Iterator<Item = T>) -> bool {
    let mut seen = BTreeSet::new();
    items.all(|item| seen.insert(item))
}

impl Rule for List<Validator, 4, 16> {
    fn check(&self) -> Result<(), Refusal> {
        let all = || self.as_slice().iter();
        order(unique(all().map(|v| &v.vote_key)))?;
        order(unique(all().flat_map(|v| v.node_keys.as_slice())))?;
        sum(all().map(|v| v.weight))
    }
}

impl Rule for MapRow {
    fn check(&self) -> Result<(), Refusal> {
        link(self.start < self.end)
    }
}

/// Строки покрывают все позиции без пробелов и перекрытий.
impl Rule for List<Valid<MapRow>, 1, 1_024> {
    fn check(&self) -> Result<(), Refusal> {
        let rows = self.as_slice();
        order(
            rows.first().is_some_and(|row| row.start == [0; 33])
                && rows.last().is_some_and(|row| row.end == [0xff; 33])
                && rows.windows(2).all(|pair| pair[0].end == pair[1].start),
        )
    }
}

impl Rule for List<NamedCommittee, 2, 64> {
    fn check(&self) -> Result<(), Refusal> {
        // Метки сравнивают вместе с длиной.
        let name = |c: &NamedCommittee| write(&c.committee);
        order(self.as_slice().is_sorted_by(|a, b| name(a) < name(b)))
    }
}

impl Rule for List<Grant, 0, 65_535> {
    fn check(&self) -> Result<(), Refusal> {
        order(self.as_slice().is_sorted_by(|a, b| a.right < b.right))?;
        sum(self.as_slice().iter().map(|grant| grant.amount))
    }
}

impl Rule for List<GenesisPlan, 0, 1_024> {
    fn check(&self) -> Result<(), Refusal> {
        let key = |plan: &GenesisPlan| {
            let mut bytes = write(&plan.kind);
            plan.committee.put(&mut bytes);
            plan.number.put(&mut bytes);
            bytes
        };
        order(self.as_slice().is_sorted_by(|a, b| key(a) < key(b)))
    }
}

impl Rule for Genesis {
    fn check(&self) -> Result<(), Refusal> {
        let committees = self.committees.as_slice().iter();
        let mut known: BTreeSet<_> = committees.map(|c| &c.committee).collect();
        link(known.contains(&self.registry))?;
        let mut rows = self.map.as_slice().iter();
        link(rows.all(|row| row.committee != self.registry && known.contains(&row.committee)))?;
        // План переноса вводит новую метку, и делает это один раз.
        let plans = || self.plans.as_slice().iter();
        let mut moves = plans().filter(|plan| plan.kind == PlanKind::Move);
        link(moves.all(|plan| known.insert(&plan.committee)))?;
        link(plans().all(|plan| known.contains(&plan.committee)))?;
        if write(self).len() <= GENESIS_MAX {
            Ok(())
        } else {
            Err(Refusal::Limit)
        }
    }
}

impl ReadyEntry {
    /// Что подписал каждый участник набора. Сеть и правила берут из заголовка блока с этим входом.
    pub fn message(&self, header: &Header) -> ReadyMessage {
        ReadyMessage {
            kind: ReadyKind::Ready,
            algorithm: self.algorithm,
            place: Place {
                committee: self.ready.committee.clone(),
                epoch: self.ready.epoch.into(),
                height: self.ready.height,
                ..header.place.clone()
            },
            plan: self.ready.number,
            block: self.ready.block,
            snapshot: self.ready.snapshot,
        }
    }
}

pub fn genesis_id(genesis: &Valid<Genesis>) -> Hash {
    hash(0x01, &write(genesis))
}

pub fn node_id(key: &PublicKey) -> Hash {
    let mut bytes = write(&Algorithm);
    key.put(&mut bytes);
    hash(0x04, &bytes)
}
