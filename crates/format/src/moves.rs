//! План и записи переноса, итоги окна, снимок и его части: docs/d2/format-move.md.

use crate::block::{Header, Index, Place, Signed, Time};
use crate::record::{
    Algorithm, Content, Ground, Hash, Nothing, Number, OpId, Position, Positive, Record,
    RequestKey, Right, Signature, Spot, Version,
};
use crate::registry::{Committee, Plan};
use crate::root::{Key, Roots, Value};
use crate::wire::{
    Input, List, Num, Refusal, Rule, Valid, Wire, code, link, order, record, variant, write,
};
use types::Label;

/// Данных в одной части снимка, байт. Короче бывает только последняя часть.
pub const PART: usize = 983_040;

/// Край диапазона позиций.
type Edge = [u8; 33];
/// Номер части, с нуля.
type PartNumber = Num<4, 0, 16_383>;

code! {
    MoveKind { 2 Move "перенос", }
    /// Код 2 занят переносом контракта.
    Action { 1 Split "деление", 3 Join "объединение", }
    Resource { 1 Bytes "байты", 2 Units "единицы", }
    /// Контрактов в P1 нет.
    Contract { 0 Absent "нет", }
    CheckedKind { 0x89 Checked "снимок сверен", }
    MovingKind { 0x8a Moving "готовность к переносу", }
    CopyKind { 0x8b Copy "копия проверена", }
}

record! {
    /// План вида 2: `before` отдаёт диапазон, `committee` получает.
    MovePlan {
        "вид" kind: MoveKind,
        "комитет" committee: Label,
        "номер" number: Positive,
        "действие" action: Action,
        "прежний" before: Label,
        "начало" start: Edge,
        "конец" end: Edge,
        "карта" map: Number,
        "h" height: Positive,
        "состав" members: Option<Committee>,
    }
    /// Запись MAP. Действующая карта целиком — `MapValue` реестра.
    Map {
        "номер" number: Positive,
        "карта" map: Positive,
        "граница" border: Ground,
        "G" scale: Positive,
        "снимок" snapshot: Hash,
    }
    MoveCancel { "номер" number: Positive, }
    Window {
        "комитет" committee: Label,
        "h" height: Positive,
        "итоги" totals: Valid<Totals>,
        "источник" source: Ground,
    }
    NoPlan {
        "комитет" committee: Label,
        "окно" window: Number,
        "причина" reason: Why,
    }
    Copies {
        "номер" number: Positive,
        "снимок" snapshot: Hash,
        "переход" moved: Ground,
    }
    Shut {
        "номер" number: Positive,
        "план" plan: Ground,
        "начало" start: Edge,
        "конец" end: Edge,
    }
    Border {
        "номер" number: Positive,
        "закрытие" shut: Ground,
        "G" scale: Positive,
        "снимок" snapshot: Hash,
    }
    Moved {
        "номер" number: Positive,
        "карта" map: Positive,
        "запись карты" map_record: Ground,
        "граница" border: Ground,
        "G" scale: Positive,
    }
    Reopen {
        "номер" number: Positive,
        "отмена" cancel: Ground,
    }
    WindowEnd { "итоги" totals: Valid<Totals>, }
    Open {
        "номер" number: Positive,
        "карта" map: Positive,
        "запись карты" map_record: Ground,
        "начало" start: Edge,
        "конец" end: Edge,
        "сдвиг" shift: Shift,
        "снимок" snapshot: Hash,
    }
    Totals {
        "окно" window: Number,
        "ресурс" resource: Resource,
        "занято" used: Number,
        "доступно" available: Positive,
        "вклады" shares: Valid<List<Share, 0, 1_024>>,
        "контракт" contract: Contract,
        "группа" group: Option<Group>,
        "делить" cut: Option<Valid<Cut>>,
    }
    Share {
        "начало" start: Edge,
        "вклад" share: Number,
    }
    /// Группа с наибольшим весом записи.
    Group {
        "позиция" position: Position,
        "вес" weight: Number,
    }
    /// Диапазон для деления.
    Cut {
        "начало" start: Edge,
        "конец" end: Edge,
        "вклад" share: Positive,
    }
    HotKey {
        "позиция" position: Position,
        "вес" weight: Positive,
        "занято" used: Positive,
    }
    Range {
        "начало" start: Edge,
        "конец" end: Edge,
    }

    /// Место подписи переноса: как у голоса, но без высоты.
    Home {
        "genesis_id" genesis_id: Hash,
        "chain_id" chain_id: Label,
        "комитет" committee: Label,
        "epoch" epoch: Number,
        "rules_v" rules_v: Version,
    }
    /// Подписанные байты «снимок сверен».
    CheckedMessage {
        "вид" kind: CheckedKind,
        "алгоритм" algorithm: Algorithm,
        "" home: Home,
        "план" plan: Positive,
        "h" height: Positive,
        "снимок" snapshot: Hash,
    }
    /// Подписанные байты «готовность к переносу».
    MovingMessage {
        "вид" kind: MovingKind,
        "алгоритм" algorithm: Algorithm,
        "" home: Home,
        "план" plan: Positive,
        "h" height: Positive,
        "блок" block: Hash,
        "снимок" snapshot: Hash,
    }
    /// Подписанные байты «копия проверена».
    CopyMessage {
        "вид" kind: CopyKind,
        "алгоритм" algorithm: Algorithm,
        "" home: Home,
        "план" plan: Positive,
        "снимок" snapshot: Hash,
    }
    CheckedEntry {
        "комитет" committee: Label,
        "epoch" epoch: Number,
        "номер" number: Positive,
        "h" height: Positive,
        "снимок" snapshot: Hash,
        "алгоритм" algorithm: Algorithm,
        "подписи" signatures: Valid<List<Signed, 1, 100>>,
    }
    MovingEntry {
        "комитет" committee: Label,
        "epoch" epoch: Number,
        "номер" number: Positive,
        "h" height: Positive,
        "блок" block: Hash,
        "снимок" snapshot: Hash,
        "алгоритм" algorithm: Algorithm,
        "подписи" signatures: Valid<List<Signed, 1, 100>>,
    }
    CopiesEntry {
        "номер" number: Positive,
        "снимок" snapshot: Hash,
        "алгоритм" algorithm: Algorithm,
        "подписи" signatures: Valid<List<CopySigned, 2, 16>>,
    }
    /// Подпись оператора ключом комитета, в составе которого он есть.
    CopySigned {
        "комитет" committee: Label,
        "epoch" epoch: Number,
        "номер" index: Index,
        "подпись" signature: Signature,
    }
    IndexedChecked {
        "сообщение" message: CheckedMessage,
        "номер" index: Index,
        "подпись" signature: Signature,
    }
    IndexedMoving {
        "сообщение" message: MovingMessage,
        "номер" index: Index,
        "подпись" signature: Signature,
    }
    IndexedCopy {
        "сообщение" message: CopyMessage,
        "номер" index: Index,
        "подпись" signature: Signature,
    }
    /// Отчёт валидатора о нагрузке за окно.
    Load {
        "комитет" committee: Label,
        "epoch" epoch: Number,
        "окно" window: Number,
        "очередь" queue: Number,
        "p95" p95: Number,
        "CPU" cpu: Num<2, 0, 1_000>,
        "память" memory: Number,
        "трафик" traffic: Number,
    }

    /// Голова снимка: состояние после всех записей блока `place`.
    SnapshotHead {
        "версия" version: Version,
        "" place: Place,
        "through" through: Positive,
        "карта" map: Number,
        "область" scope: Scope,
        "корни" roots: Roots,
        "элементов" elements: Positive,
        "байт" bytes: Num<8, 1, 16_106_127_360>,
        "части" parts: List<Hash, 1, 16_384>,
    }
    SnapshotHash { "снимок" snapshot: Hash, }
    SnapshotPlace {
        "комитет" committee: Label,
        "h" height: Positive,
        "область" scope: Scope,
    }
    PartRequest {
        "снимок" snapshot: Hash,
        "номер" number: PartNumber,
    }
    Part {
        "номер" number: PartNumber,
        "данные" data: PartData,
    }

    RangeKey { "начало" start: Edge, }
    RangeEnd {
        "конец" end: Edge,
        "сдвиг" shift: Shift,
    }
    OperationKey { "op_id" op_id: OpId, }
    OperationRecords {
        "получатель" recipient: Right,
        "записи" records: Valid<List<OperationRecord, 1, 8>>,
    }
    OperationRecord {
        "h" height: Positive,
        "место" place: Spot,
        "запись" record: Valid<OfOperation>,
    }
    AskedKey { "запрос" request: RequestKey, }
    AskedRecord {
        "h" height: Positive,
        "место" place: Spot,
        "запись" record: Valid<OfRequest>,
    }
    ServiceKey { "seq" seq: Positive, }
    ServiceRecord {
        "h" height: Positive,
        "место" place: Spot,
        "время" time: Time,
        "запись" record: Valid<OfService>,
    }
}

variant! {
    /// Почему плана нет.
    Why {
        1 HotKey(Valid<HotKey>) "горячий ключ",
        2 NoRange(Nothing) "нет диапазона",
        3 Delayed(Nothing) "отложено",
        4 Over(Nothing) "причины больше нет",
    }
    /// Число со знаком. Ноль пишут только с плюсом.
    Shift {
        1 Plus(Number) "плюс",
        2 Minus(Positive) "минус",
    }
    Scope {
        1 Committee(Nothing) "комитет",
        2 Range(Valid<Range>) "диапазон",
    }
    AskSnapshot {
        1 Hash(SnapshotHash) "по хешу",
        2 Place(SnapshotPlace) "по месту",
    }
    SnapshotAnswer {
        1 Head(Box<Valid<SnapshotHead>>) "голова",
        2 Absent(Nothing) "нет",
    }
    PartAnswer {
        1 Part(Part) "часть",
        2 Absent(Nothing) "нет",
    }
    /// Ответ на ключ запроса. BIND уже лежит в «операции», поэтому здесь только её X.
    Asked {
        1 Bound(OperationKey) "привязка",
        2 Record(Box<AskedRecord>) "запись",
    }
}

/// Запись PLAN. Вид, первый байт, задаёт остальные поля.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PlanRecord {
    Change(Plan),
    Move(Valid<MovePlan>),
}

impl Wire for PlanRecord {
    fn get(input: &mut Input<'_>) -> Result<Self, Refusal> {
        // Чужой код отвергнет чтение вида 1.
        if input.first() == Some(MoveKind::Move as u8) {
            Wire::get(input).map(Self::Move)
        } else {
            Wire::get(input).map(Self::Change)
        }
    }

    fn put(&self, out: &mut Vec<u8>) {
        match self {
            Self::Change(plan) => plan.put(out),
            Self::Move(plan) => plan.put(out),
        }
    }

    #[cfg(test)]
    fn show(&self) -> crate::json::Json {
        match self {
            Self::Change(plan) => plan.show(),
            Self::Move(plan) => plan.show(),
        }
    }
}

impl Rule for MovePlan {
    fn check(&self) -> Result<(), Refusal> {
        link(self.start < self.end && self.committee != self.before)
    }
}

macro_rules! ranges {
    ($($name:ident)*) => {$(
        impl Rule for $name {
            fn check(&self) -> Result<(), Refusal> {
                link(self.start < self.end)
            }
        }
    )*};
}

ranges! { Shut Open Cut Range }

impl Rule for List<Share, 0, 1_024> {
    fn check(&self) -> Result<(), Refusal> {
        order(self.as_slice().is_sorted_by(|a, b| a.start < b.start))
    }
}

impl Rule for Totals {
    fn check(&self) -> Result<(), Refusal> {
        // Слагаемые не больше `MAX`, поэтому 1 024 штуки в u64 помещаются.
        let shares: u64 = self.shares.as_slice().iter().map(|s| s.share.get()).sum();
        let used = self.used.get();
        link(
            used <= self.available.get()
                && shares <= used
                && self.group.as_ref().is_none_or(|g| g.weight.get() <= used)
                && self.cut.as_ref().is_none_or(|c| c.share.get() <= shares),
        )
    }
}

impl Rule for HotKey {
    fn check(&self) -> Result<(), Refusal> {
        link(self.weight <= self.used)
    }
}

/// Пары комитета и номера растут по байтам, метка — вместе с длиной.
impl Rule for List<CopySigned, 2, 16> {
    fn check(&self) -> Result<(), Refusal> {
        let key = |s: &CopySigned| (write(&s.committee), s.index);
        order(self.as_slice().is_sorted_by(|a, b| key(a) < key(b)))
    }
}

impl Rule for SnapshotHead {
    fn check(&self) -> Result<(), Refusal> {
        link(self.parts.as_slice().len() as u64 == self.bytes.get().div_ceil(PART as u64))
    }
}

/// Записи `owner` растут по `seq`, владельцы — по байтам метки вместе с длиной.
impl Rule for List<OperationRecord, 1, 8> {
    fn check(&self) -> Result<(), Refusal> {
        let key = |r: &OperationRecord| (write(&r.record.record.owner), r.record.record.seq);
        order(self.as_slice().is_sorted_by(|a, b| key(a) < key(b)))
    }
}

/// Запись роли одного из названных видов.
macro_rules! record_of {
    ($($name:ident: $($case:ident)|+;)*) => {
        record! { $($name { "" record: Record, })* }
        $(impl Rule for $name {
            fn check(&self) -> Result<(), Refusal> {
                link(matches!(self.record.content, $(Content::$case(_))|+))
            }
        })*
    };
}

record_of! {
    OfOperation: Bind | Prepare | Refuse | Evidence | Outcome | Apply;
    OfRequest: Link | Deny | Read;
    OfService: Plan | Ready | Freeze | Map | MoveCancel | Copies | Window | NoPlan | Shut
        | Border | Moved | Reopen | Open;
}

/// Байты части с длиной впереди. Длину сверяют раньше, чем читают данные.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PartData(Vec<u8>);

impl PartData {
    pub fn new(bytes: Vec<u8>) -> Result<Self, Refusal> {
        Self::holds(bytes.len()).map(|()| Self(bytes))
    }

    pub fn as_slice(&self) -> &[u8] {
        &self.0
    }

    fn holds(length: usize) -> Result<(), Refusal> {
        if (1..=PART).contains(&length) {
            Ok(())
        } else {
            Err(Refusal::Limit)
        }
    }
}

impl Wire for PartData {
    fn get(input: &mut Input<'_>) -> Result<Self, Refusal> {
        let length = u32::from_be_bytes(input.array()?) as usize;
        Self::holds(length)?;
        Ok(Self(input.take(length)?.to_vec()))
    }

    fn put(&self, out: &mut Vec<u8>) {
        // Длина не больше `PART`, поэтому помещается в u32.
        out.extend_from_slice(&(self.0.len() as u32).to_be_bytes());
        out.extend_from_slice(&self.0);
    }

    #[cfg(test)]
    fn show(&self) -> crate::json::Json {
        crate::json::Json::bytes(&self.0)
    }
}

/// Элемент снимка: ключ и сразу за ним значение. Связь ключа с записью внутри чтение не проверяет.
macro_rules! elements {
    ($($code:literal $case:ident($key:ty, $value:ty) $label:literal,)*) => {
        #[derive(Clone, Debug, PartialEq, Eq)]
        pub enum Element {
            /// Ключ корня и его значение.
            Root(Key, Value),
            $($case($key, $value),)*
        }

        impl Element {
            /// Прочитать только ключ: по его байтам стоят элементы снимка.
            pub(crate) fn pass_key(input: &mut Input<'_>) -> Result<(), Refusal> {
                match input.first() {
                    $(Some($code) => {
                        input.take(1)?;
                        <$key>::get(input).map(drop)
                    })*
                    _ => Key::get(input).map(drop),
                }
            }
        }

        impl Wire for Element {
            fn get(input: &mut Input<'_>) -> Result<Self, Refusal> {
                match input.first() {
                    $(Some($code) => {
                        input.take(1)?;
                        Ok(Self::$case(Wire::get(input)?, Wire::get(input)?))
                    })*
                    // Чужой код отвергнет чтение ключа корня.
                    _ => {
                        let key = Key::get(input)?;
                        let value = Value::get(&key, input)?;
                        Ok(Self::Root(key, value))
                    }
                }
            }

            fn put(&self, out: &mut Vec<u8>) {
                match self {
                    Self::Root(key, value) => {
                        key.put(out);
                        value.put(out);
                    }
                    $(Self::$case(key, value) => {
                        out.push($code);
                        key.put(out);
                        value.put(out);
                    })*
                }
            }

            #[cfg(test)]
            fn show(&self) -> crate::json::Json {
                use crate::json::Json;
                match self {
                    Self::Root(key, value) => Json::List(vec![key.show(), value.show()]),
                    $(Self::$case(key, value) => Json::List(vec![
                        Json::List(vec![Json::Text($label.into()), key.show()]),
                        value.show(),
                    ]),)*
                }
            }
        }
    };
}

elements! {
    32 Range(RangeKey, RangeEnd) "диапазон",
    33 Operation(OperationKey, OperationRecords) "операция",
    34 Request(AskedKey, Asked) "запрос",
    35 Service(ServiceKey, Box<ServiceRecord>) "служебная",
}

impl Rule for Element {
    fn check(&self) -> Result<(), Refusal> {
        match self {
            Self::Root(key, value) => link(value.fits(key)),
            Self::Range(key, value) => link(key.start < value.end),
            _ => Ok(()),
        }
    }
}

/// Место подписи: сеть и правила — из заголовка блока с этим входом.
fn home(header: &Header, committee: &Label, epoch: Number) -> Home {
    let place = &header.place;
    Home {
        genesis_id: place.genesis_id,
        chain_id: place.chain_id.clone(),
        committee: committee.clone(),
        epoch,
        rules_v: place.rules_v,
    }
}

impl CheckedEntry {
    /// Что подписал каждый участник набора.
    pub fn message(&self, header: &Header) -> CheckedMessage {
        CheckedMessage {
            kind: CheckedKind::Checked,
            algorithm: self.algorithm,
            home: home(header, &self.committee, self.epoch),
            plan: self.number,
            height: self.height,
            snapshot: self.snapshot,
        }
    }
}

impl MovingEntry {
    /// Что подписал каждый участник набора.
    pub fn message(&self, header: &Header) -> MovingMessage {
        MovingMessage {
            kind: MovingKind::Moving,
            algorithm: self.algorithm,
            home: home(header, &self.committee, self.epoch),
            plan: self.number,
            height: self.height,
            block: self.block,
            snapshot: self.snapshot,
        }
    }
}

impl CopiesEntry {
    /// Что подписал оператор `signed`.
    pub fn message(&self, header: &Header, signed: &CopySigned) -> CopyMessage {
        CopyMessage {
            kind: CopyKind::Copy,
            algorithm: self.algorithm,
            home: home(header, &signed.committee, signed.epoch),
            plan: self.number,
            snapshot: self.snapshot,
        }
    }
}
