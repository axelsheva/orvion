//! Байты сеанса узлов: куски, приветствие, конверт и методы, docs/d2/format-net.md.

use crate::block::{
    Block, Confirmation, Index, Proposal, Quorum, Round, RoundCertificate, Source, Status, Submit,
    Time, Vote, certified,
};
use crate::moves::{
    AskSnapshot, IndexedChecked, IndexedCopy, IndexedMoving, Load, PartAnswer, PartRequest,
    SnapshotAnswer,
};
use crate::node::Decided;
use crate::record::{
    Algorithm, Content, Hash, Nothing, Number, OpId, Permit, Position, Positive, PublicKey,
    Signature, Version,
};
use crate::registry::OfCommittee;
use crate::root::{End, Key, KeyProof, Roots, Tail};
use crate::votes::{Polka, ReadyMessage};
use crate::wire::{
    Input, List, Num, Refusal, Rule, Valid, Wire, code, link, order, record, variant, write,
};
use types::Label;

/// Данных в одном куске, байт. С заголовком кусок помещается в запись TLS.
pub const PIECE: usize = 16_376;

code! {
    /// Класс доставки: приветствие и К1–К6.
    Class {
        0 Hello "приветствие",
        1 Consensus "К1",
        2 Settlement "К2",
        3 Client "К3",
        4 History "К4",
        5 Bulk "К5",
        6 Address "К6",
    }
    Spot { 1 Start "начало", 2 Next "продолжение", }
    HelloKind { 1 Hello "приветствие", }
    AgreeKind { 2 Agree "подтверждение", }
    AddressKind { 0x86 Address "адрес", }
    SourceKind { 0x87 Source "источник", }
    SliceKind { 0x88 Slice "чтение", }
    /// Отказ клиенту.
    Rejection {
        1 IdempotencyConflict "IDEMPOTENCY_CONFLICT",
        2 Form "отказ формы",
        3 Permission "отказ разрешения",
    }
    /// Куда просят переслать: спросивший — «к узлу», ретранслятор у второго — «от узла».
    RelaySide { 1 To "к узлу", 2 From "от узла", }
    RelayAnswer { 1 Agreed "согласие", 2 Refused "отказ", }
}

impl Class {
    /// Наибольшее сообщение вместе с конвертом, байт.
    pub const fn limit(self) -> usize {
        match self {
            Self::Hello | Self::Address => 65_536,
            Self::Client => 262_144,
            Self::Consensus | Self::Settlement | Self::History | Self::Bulk => 1_048_576,
        }
    }

    fn holds(self, length: usize) -> Result<(), Refusal> {
        if (1..=self.limit()).contains(&length) {
            Ok(())
        } else {
            Err(Refusal::Limit)
        }
    }
}

type Version16 = Num<2, 0, 65_535>;
type SizeLimit = Num<4, 1, { u32::MAX as u64 }>;
type Port = Num<2, 1, 65_535>;

record! {
    /// Пара версий. Чужую тоже читают, чтобы назвать причину отказа.
    Pair {
        "wire_v" wire_v: Version16,
        "protection_v" protection_v: Version16,
    }
    /// Наибольшее сообщение каждого класса, которое узел принимает.
    Limits {
        "К1" consensus: SizeLimit,
        "К2" settlement: SizeLimit,
        "К3" client: SizeLimit,
        "К4" history: SizeLimit,
        "К5" bulk: SizeLimit,
        "К6" address: SizeLimit,
    }
    Hello {
        "вид" kind: HelloKind,
        "genesis_id" genesis_id: Hash,
        "chain_id" chain_id: Label,
        "пары" pairs: Pairs,
        "пределы" limits: Limits,
    }
    /// Подтверждение пары. Есть ли `chosen` в обоих списках, чтение не проверяет.
    Agree {
        "вид" kind: AgreeKind,
        "выбрана" chosen: Pair,
        "свои" sent: Pairs,
        "чужие" received: Pairs,
    }
    /// Сертификат высоты.
    Decision { "" quorum: Quorum, }
    ProposedBlock {
        "предложение" proposal: Proposal,
        "блок" block: Valid<Block>,
    }
    BlockWanted { "блок" block: Hash, }
    Request {
        "комитет" committee: Label,
        "epoch" epoch: Number,
        "h" height: Positive,
        "r" round: Round,
        "что" what: Wanted,
    }
    /// Готовность валидатора нового состава.
    IndexedReady {
        "сообщение" message: ReadyMessage,
        "номер" index: Index,
        "подпись" signature: Signature,
    }
    TwoProposals {
        "первое" first: Proposal,
        "второе" second: Proposal,
    }
    TwoVotes {
        "первое" first: Vote,
        "второе" second: Vote,
    }
    /// `map` — номер карты, по которой отправитель выбрал получателя.
    Preparation {
        "карта" map: Number,
        "подтверждение" proof: Valid<BindProof>,
    }
    Testimony {
        "карта" map: Number,
        "подтверждение" proof: Valid<TestimonyProof>,
    }
    OutcomeMessage {
        "карта" map: Number,
        "итог" outcome: Valid<OutcomeProof>,
        "привязка" binding: Valid<BindProof>,
    }
    Application {
        "карта" map: Number,
        "подтверждение" proof: Valid<ApplyProof>,
    }
    Operation { "op_id" op_id: OpId, }
    /// Доказательство ключа «карта» со значением.
    MapProof { "" proof: KeyProof, }
    StaleMap {
        "источник" source: Valid<Source>,
        "доказательство" proof: Valid<MapProof>,
    }
    SubmitMessage {
        "карта" map: Number,
        "" submit: Submit,
    }
    StatusMessage {
        "карта" map: Number,
        "" status: Status,
    }
    /// Подписанные байты чтения среза.
    SliceQuestion {
        "вид" kind: SliceKind,
        "алгоритм" algorithm: Algorithm,
        "genesis_id" genesis_id: Hash,
        "кому" node: Hash,
        "позиция" position: Position,
        "срез" slice: SliceChoice,
    }
    ReadSlice {
        "карта" map: Number,
        "чтение" question: SliceQuestion,
        "разрешение" permit: Permit,
    }
    Branch {
        "соседи" siblings: List<Hash, 0, 256>,
        "конец" end: Tail<Number>,
    }
    Slice {
        "источник" source: Valid<Source>,
        "позиция" position: Position,
        "корни" roots: Roots,
        "остатки" balances: Branches,
    }
    HistoryRequest {
        "комитет" committee: Label,
        "h" height: Positive,
    }
    /// Последняя высота, которая есть у отвечающего.
    LastHeight { "голова" head: Number, }
    HeadSource { "источник" source: Valid<Source>, }
    /// Вопрос источнику с одноразовым числом.
    AskSource {
        "число" nonce: Hash,
        "вопрос" question: SourceQuestion,
    }
    CheckpointNumber { "номер" number: Number, }
    NamedCheckpoint {
        "номер" number: Number,
        "блок" block: Hash,
    }
    /// Сеть стоит: последняя точка и время, когда оператор это подтвердил.
    Halted {
        "номер" number: Number,
        "блок" block: Hash,
        "время" time: Time,
    }
    TimeNow { "время" time: Time, }
    LastCheckpoint { "последняя" last: Number, }
    /// Подписанные байты ответа источника. Подходит ли ответ вопросу, чтение не проверяет.
    SourceMessage {
        "вид" kind: SourceKind,
        "алгоритм" algorithm: Algorithm,
        "genesis_id" genesis_id: Hash,
        "число" nonce: Hash,
        "вопрос" question: SourceQuestion,
        "ответ" answer: SourceAnswer,
    }
    SignedAnswer {
        "сообщение" message: SourceMessage,
        "подпись" signature: Signature,
    }
    CheckpointRequest { "номер" number: Positive, }
    CheckpointFound { "подтверждение" proof: Valid<CheckpointProof>, }
    KeyRequest {
        "комитет" committee: Label,
        "h" height: Positive,
        "ключ" key: Key,
    }
    KeyFound {
        "источник" source: Valid<Source>,
        "доказательство" proof: KeyProof,
    }
    /// Кусок внутреннего сеанса.
    Relayed {
        "пересылка" relay: Positive,
        "данные" data: Data,
    }
    Ipv4 {
        "ip" ip: [u8; 4],
        "порт" port: Port,
    }
    Ipv6 {
        "ip" ip: [u8; 16],
        "порт" port: Port,
    }
    ViaNode { "узел" node: Hash, }
    /// Подписанные байты адреса узла.
    AddressMessage {
        "вид" kind: AddressKind,
        "алгоритм" algorithm: Algorithm,
        "genesis_id" genesis_id: Hash,
        "ключ" key: PublicKey,
        "адреса" addresses: Valid<List<Address, 1, 8>>,
        "номер" number: Positive,
        "срок" expiry: Time,
    }
    SignedAddress {
        "сообщение" message: AddressMessage,
        "подпись" signature: Signature,
    }
    RelayRequest {
        "сторона" side: RelaySide,
        "узел" node: Hash,
        "пересылка" relay: Positive,
    }
}

variant! {
    Wanted { 1 Body(BlockWanted) "тело", 2 Prevotes(Nothing) "предголоса", }
    /// Два разных сообщения одного валидатора на одном месте.
    Offence {
        1 Proposals(Box<Valid<TwoProposals>>) "предложения",
        2 Votes(Box<Valid<TwoVotes>>) "голоса",
    }
    Pending { 1 Operation(Operation) "X", 2 Slice(Nothing) "срез", }
    SliceChoice { 1 New(Nothing) "новый", 2 OneSide(Nothing) "одна сторона", }
    History { 1 Block(Box<Valid<Decided>>) "блок", 2 Absent(LastHeight) "нет", }
    Head {
        1 Start(Nothing) "начало",
        2 Head(Box<HeadSource>) "голова",
        3 Unfollowed(Nothing) "не слежу",
    }
    SourceQuestion {
        1 Latest(Nothing) "последняя точка",
        2 Checkpoint(CheckpointNumber) "точка",
        3 Time(Nothing) "время",
        4 Halted(Nothing) "сеть стоит",
    }
    SourceAnswer {
        1 Checkpoint(NamedCheckpoint) "точка",
        2 Halted(Halted) "сеть стоит",
        3 Time(TimeNow) "время",
        4 Missing(LastCheckpoint) "нет такой точки",
    }
    CheckpointAnswer { 1 Found(Box<CheckpointFound>) "точка", 2 Absent(Nothing) "нет", }
    KeyAnswer { 1 Found(Box<KeyFound>) "ключ", 2 Absent(LastHeight) "нет", }
    Address { 1 V4(Ipv4) "IPv4", 2 V6(Ipv6) "IPv6", 3 Relay(ViaNode) "ретранслятор", }
}

/// Подтверждение, запись которого — одного из названных видов.
macro_rules! proof_of {
    ($($name:ident: $($case:ident)|+;)*) => {
        record! { $($name { "" confirmation: Confirmation, })* }
        $(impl Rule for $name {
            fn check(&self) -> Result<(), Refusal> {
                let content = &self.confirmation.path.record.content;
                link(matches!(content, $(Content::$case(_))|+))
            }
        })*
    };
}

proof_of! {
    BindProof: Bind;
    TestimonyProof: Prepare | Refuse;
    OutcomeProof: Outcome;
    ApplyProof: Apply;
    AnswerProof: Bind | Link | Deny | Read;
    CheckpointProof: Checkpoint;
    MoveProof: Plan | Border | Map | Moved | MoveCancel | WindowEnd;
}

pub type Pairs = Valid<List<Pair, 1, 64>>;

impl Rule for List<Pair, 1, 64> {
    fn check(&self) -> Result<(), Refusal> {
        let key = |pair: &Pair| (pair.wire_v, pair.protection_v);
        order(self.as_slice().is_sorted_by(|a, b| key(a) < key(b)))
    }
}

impl Rule for List<Address, 1, 8> {
    fn check(&self) -> Result<(), Refusal> {
        let all = self.as_slice();
        order((1..all.len()).all(|at| !all[..at].contains(&all[at])))
    }
}

impl Rule for Decision {
    fn check(&self) -> Result<(), Refusal> {
        certified(&self.quorum)
    }
}

impl Rule for MapProof {
    fn check(&self) -> Result<(), Refusal> {
        link(matches!(self.proof.end(), End::Map(Tail::Value(_))))
    }
}

/// Первым стоит сообщение с меньшими байтами, поэтому у пары один вид.
impl Rule for TwoProposals {
    fn check(&self) -> Result<(), Refusal> {
        let (a, b) = (&self.first, &self.second);
        let place = |p: &Proposal| (p.index, p.message.place.clone(), p.message.round);
        link(place(a) == place(b) && write(&a.message) < write(&b.message))
    }
}

impl Rule for TwoVotes {
    fn check(&self) -> Result<(), Refusal> {
        let (a, b) = (&self.first, &self.second);
        let place = |v: &Vote| {
            (
                v.index,
                v.message.kind,
                v.message.place.clone(),
                v.message.round,
            )
        };
        link(place(a) == place(b) && write(&a.message) < write(&b.message))
    }
}

/// Итог и привязка — об одной X.
impl Rule for OutcomeMessage {
    fn check(&self) -> Result<(), Refusal> {
        let content = |proof: &Confirmation| proof.path.record.content.clone();
        let outcome = content(&self.outcome.confirmation);
        let binding = content(&self.binding.confirmation);
        link(
            matches!((outcome, binding), (Content::Outcome(a), Content::Bind(b)) if a.op_id == b.binding.op_id),
        )
    }
}

/// Пять остатков позиции по порядку кодов имени. Числа элементов в байтах нет.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Branches(pub [Branch; 5]);

impl Wire for Branches {
    fn get(input: &mut Input<'_>) -> Result<Self, Refusal> {
        let mut next = || Branch::get(input);
        Ok(Self([next()?, next()?, next()?, next()?, next()?]))
    }

    fn put(&self, out: &mut Vec<u8>) {
        self.0.iter().for_each(|branch| branch.put(out));
    }

    #[cfg(test)]
    fn show(&self) -> crate::json::Json {
        crate::json::Json::List(self.0.iter().map(Wire::show).collect())
    }
}

/// Байты с длиной впереди, хотя бы один. Верхний предел даёт класс сообщения.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Data(Vec<u8>);

impl Data {
    pub fn new(bytes: Vec<u8>) -> Result<Self, Refusal> {
        if (1..=Class::Bulk.limit()).contains(&bytes.len()) {
            Ok(Self(bytes))
        } else {
            Err(Refusal::Limit)
        }
    }

    pub fn as_slice(&self) -> &[u8] {
        &self.0
    }
}

impl Wire for Data {
    fn get(input: &mut Input<'_>) -> Result<Self, Refusal> {
        let length = u32::from_be_bytes(input.array()?);
        if length == 0 {
            return Err(Refusal::Limit);
        }
        Ok(Self(input.take(length as usize)?.to_vec()))
    }

    fn put(&self, out: &mut Vec<u8>) {
        // Длина не больше предела класса, поэтому помещается в u32.
        out.extend_from_slice(&(self.0.len() as u32).to_be_bytes());
        out.extend_from_slice(&self.0);
    }

    #[cfg(test)]
    fn show(&self) -> crate::json::Json {
        crate::json::Json::bytes(&self.0)
    }
}

/// Колонка «Ответ» таблицы методов.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Reply {
    Must,
    Never,
    May,
}

/// Таблица методов: код, тело, имя, классы, можно ли назвать `номер` вопроса.
macro_rules! methods {
    ($($code:literal $case:ident($kind:ty) $label:literal, $classes:pat, $reply:ident;)*) => {
        #[derive(Clone, Debug, PartialEq, Eq)]
        pub enum Method {
            $($case($kind),)*
        }

        impl Method {
            pub fn code(&self) -> u8 {
                match self {
                    $(Self::$case(_) => $code,)*
                }
            }

            /// Подходит ли метод классу и какой ответ у него.
            fn row(code: u8, class: Class) -> Option<(bool, Reply)> {
                match code {
                    $($code => Some((matches!(class, $classes), Reply::$reply)),)*
                    _ => None,
                }
            }

            fn get(code: u8, input: &mut Input<'_>) -> Result<Self, Refusal> {
                match code {
                    $($code => Wire::get(input).map(Self::$case),)*
                    _ => Err(Refusal::Code),
                }
            }

            fn put(&self, out: &mut Vec<u8>) {
                match self {
                    $(Self::$case(body) => body.put(out),)*
                }
            }

            #[cfg(test)]
            fn show(&self) -> (&'static str, crate::json::Json) {
                match self {
                    $(Self::$case(body) => ($label, body.show()),)*
                }
            }
        }
    };
}

use Class::{
    Address as K6, Bulk as K5, Client as K3, Consensus as K1, History as K4, Settlement as K2,
};

methods! {
    1 Overload(Nothing) "перегрузка", K2 | K3 | K4 | K5, Must;
    10 Proposal(Box<ProposedBlock>) "предложение", K1, Never;
    11 Vote(Box<Vote>) "голос", K1, Never;
    12 Prevotes(Box<Valid<Polka>>) "кворум предголосов", K1, May;
    13 RoundCertificate(Box<Valid<RoundCertificate>>) "сертификат раунда", K1, Never;
    14 Decision(Box<Valid<Decision>>) "сертификат высоты", K1, Never;
    15 Request(Request) "запрос недостающего", K1, Never;
    16 Block(Box<Valid<Block>>) "тело блока", K1, Must;
    17 Ready(Box<IndexedReady>) "готовность", K1, Never;
    18 Offence(Offence) "нарушение", K1, Never;
    19 Checked(Box<IndexedChecked>) "снимок сверен", K1, Never;
    20 Moving(Box<IndexedMoving>) "готовность к переносу", K1, Never;
    21 Copy(Box<IndexedCopy>) "копия проверена", K1, Never;
    30 Prepare(Box<Preparation>) "подготовка", K2, Never;
    31 Testify(Box<Testimony>) "свидетельство", K2, May;
    32 AskOutcome(Box<Testimony>) "запрос итога", K2, Never;
    33 Outcome(Box<Valid<OutcomeMessage>>) "итог", K2, May;
    34 Applied(Box<Application>) "применение", K2, May;
    35 Pending(Pending) "PENDING", K2 | K3, Must;
    36 StaleMap(Box<StaleMap>) "STALE_MAP", K2 | K3, Must;
    50 Submit(Box<SubmitMessage>) "подача", K3, Never;
    51 Status(Box<StatusMessage>) "статус", K3, Never;
    52 ReadSlice(Box<ReadSlice>) "чтение среза", K3, Never;
    53 Answer(Box<Valid<AnswerProof>>) "ответ записью", K3, Must;
    54 Slice(Box<Slice>) "срез", K3, Must;
    55 Reject(Rejection) "отказ", K3, Must;
    70 AskHistory(HistoryRequest) "запрос истории", K4, Never;
    71 History(History) "история", K4, Must;
    72 AskHead(OfCommittee) "запрос головы", K4, Never;
    73 Head(Head) "голова", K4, Must;
    74 AskSource(AskSource) "вопрос источнику", K4, Never;
    75 SourceAnswer(Box<SignedAnswer>) "ответ источника", K4, Must;
    76 AskCheckpoint(CheckpointRequest) "запрос точки назад", K4, Never;
    77 Checkpoint(CheckpointAnswer) "точка", K4, Must;
    78 AskKey(KeyRequest) "запрос ключа", K4, Never;
    79 Key(KeyAnswer) "ключ", K4, Must;
    80 Move(Box<Valid<MoveProof>>) "запись переноса", K4, Never;
    81 Load(Box<Load>) "отчёт о нагрузке", K4, Never;
    90 AskSnapshot(AskSnapshot) "запрос снимка", K5, Never;
    91 Snapshot(SnapshotAnswer) "снимок", K5, Must;
    92 AskPart(PartRequest) "запрос части", K5, Never;
    93 Part(PartAnswer) "часть", K5, Must;
    94 Relayed(Relayed) "пересылаемые данные", K5, Never;
    110 Address(Box<SignedAddress>) "запись адреса", K6, Never;
    111 AskRelay(RelayRequest) "запрос пересылки", K6, Never;
    112 RelayAnswer(RelayAnswer) "ответ о пересылке", K6, Must;
}

impl Method {
    /// Коды ответов на этот метод: docs/d2/format-net.md#replies. «Перегрузки» здесь нет: она подходит любому
    /// вопросу, у которого есть ответ.
    pub fn answers(&self) -> &'static [u8] {
        match self {
            Self::Request(Request {
                what: Wanted::Body(_),
                ..
            }) => &[16],
            Self::Request(Request {
                what: Wanted::Prevotes(_),
                ..
            }) => &[12],
            Self::Prepare(_) => &[31, 34, 36],
            Self::Testify(_) => &[33, 36],
            Self::AskOutcome(_) => &[33, 35, 36],
            Self::Outcome(_) => &[34, 36],
            Self::Applied(_) => &[36],
            Self::Submit(_) | Self::Status(_) => &[35, 36, 53, 55],
            Self::ReadSlice(_) => &[35, 36, 54, 55],
            Self::AskHistory(_) => &[71],
            Self::AskHead(_) => &[73],
            Self::AskSource(_) => &[75],
            Self::AskCheckpoint(_) => &[77],
            Self::AskKey(_) => &[79],
            Self::AskSnapshot(_) => &[91],
            Self::AskPart(_) => &[93],
            Self::AskRelay(_) => &[112],
            Self::Overload(_)
            | Self::Proposal(_)
            | Self::Vote(_)
            | Self::Prevotes(_)
            | Self::RoundCertificate(_)
            | Self::Decision(_)
            | Self::Block(_)
            | Self::Ready(_)
            | Self::Offence(_)
            | Self::Checked(_)
            | Self::Moving(_)
            | Self::Copy(_)
            | Self::Pending(_)
            | Self::StaleMap(_)
            | Self::Answer(_)
            | Self::Slice(_)
            | Self::Reject(_)
            | Self::History(_)
            | Self::Head(_)
            | Self::SourceAnswer(_)
            | Self::Checkpoint(_)
            | Self::Key(_)
            | Self::Move(_)
            | Self::Load(_)
            | Self::Snapshot(_)
            | Self::Part(_)
            | Self::Relayed(_)
            | Self::Address(_)
            | Self::RelayAnswer(_) => &[],
        }
    }
}

/// Поля конверта. Код метода стоит между меткой сети и номером, поэтому это не [`Wire`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Envelope {
    pub chain_id: Label,
    /// Номер в своём направлении сеанса.
    pub number: Positive,
    /// Номер вопроса.
    pub reply_to: Option<Positive>,
}

/// Сообщение с конвертом. Класс, связь с вопросом и длина уже проверены.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Message {
    class: Class,
    envelope: Envelope,
    method: Method,
}

impl Message {
    pub fn new(class: Class, envelope: Envelope, method: Method) -> Result<Self, Refusal> {
        Self::fits(class, method.code(), envelope.reply_to.is_some())?;
        let message = Self {
            class,
            envelope,
            method,
        };
        class.holds(message.write().len())?;
        Ok(message)
    }

    /// То же сообщение с другим номером. Длина прежняя: номер всегда занимает восемь байт.
    pub fn numbered(mut self, number: Positive) -> Self {
        self.envelope.number = number;
        self
    }

    /// Метод стоит в своём классе, а `ответ на` есть там, где он нужен.
    fn fits(class: Class, code: u8, is_reply: bool) -> Result<(), Refusal> {
        let (is_allowed, reply) = Method::row(code, class).ok_or(Refusal::Code)?;
        link(is_allowed && (reply == Reply::May || is_reply == (reply == Reply::Must)))
    }

    /// Прочитать сообщение, которое собрано из кусков класса `class`.
    pub fn read(class: Class, bytes: &[u8]) -> Result<Self, Refusal> {
        if bytes.len() > class.limit() {
            return Err(Refusal::Limit);
        }
        let mut input = Input::new(bytes);
        Version::get(&mut input)?;
        let chain_id = Wire::get(&mut input)?;
        let [code] = input.array()?;
        if Method::row(code, class).is_none() {
            return Err(Refusal::Code);
        }
        let (number, reply_to) = (Wire::get(&mut input)?, Option::<Positive>::get(&mut input)?);
        Self::fits(class, code, reply_to.is_some())?;
        let method = Method::get(code, &mut input)?;
        if !input.rest().is_empty() {
            return Err(Refusal::Extra);
        }
        let envelope = Envelope {
            chain_id,
            number,
            reply_to,
        };
        Ok(Self {
            class,
            envelope,
            method,
        })
    }

    pub fn write(&self) -> Vec<u8> {
        let mut out = write(&Version);
        self.envelope.chain_id.put(&mut out);
        out.push(self.method.code());
        self.envelope.number.put(&mut out);
        self.envelope.reply_to.put(&mut out);
        self.method.put(&mut out);
        out
    }

    pub fn class(&self) -> Class {
        self.class
    }

    pub fn envelope(&self) -> &Envelope {
        &self.envelope
    }

    pub fn method(&self) -> &Method {
        &self.method
    }

    #[cfg(test)]
    pub fn show(&self) -> crate::json::Json {
        let (name, body) = self.method.show();
        crate::json::Json::record([
            ("wire_v", Version.show()),
            ("chain_id", self.envelope.chain_id.show()),
            ("метод", crate::json::Json::Text(name.into())),
            ("номер", self.envelope.number.show()),
            ("ответ на", self.envelope.reply_to.show()),
            ("тело", body),
        ])
    }
}

/// Разрезать сообщение на куски. У сообщения один набор кусков.
pub fn pieces(class: Class, message: &[u8]) -> Result<impl Iterator<Item = Vec<u8>>, Refusal> {
    class.holds(message.len())?;
    let total = message.len() as u32;
    Ok(message.chunks(PIECE).enumerate().map(move |(at, data)| {
        let mut out = vec![class as u8];
        if at == 0 {
            Spot::Start.put(&mut out);
            out.extend_from_slice(&total.to_be_bytes());
        } else {
            Spot::Next.put(&mut out);
        }
        out.extend_from_slice(&(data.len() as u16).to_be_bytes());
        out.extend_from_slice(data);
        out
    }))
}

struct Unfinished {
    order: u64,
    total: usize,
    data: Vec<u8>,
}

/// Сборщик кусков одного направления сеанса.
#[derive(Default)]
pub struct Joiner {
    open: [Option<Unfinished>; 7],
    /// Сколько сообщений начато.
    begun: u64,
    /// Каким по счёту начали сообщение, которое готово последним.
    order: u64,
}

impl Joiner {
    /// Взять из начала `stream` целые куски, пока сообщение не готово. `None` — нужно ещё байтов.
    /// Неполный кусок остаётся в `stream`: он не длиннее 16 384 байт. После отказа сеанс закрывают.
    pub fn next(&mut self, stream: &mut &[u8]) -> Result<Option<(Class, Vec<u8>)>, Refusal> {
        loop {
            let mut input = Input::new(stream);
            let ready = match self.piece(&mut input) {
                Err(Refusal::Cut) => return Ok(None),
                other => other?,
            };
            *stream = input.rest();
            if ready.is_some() {
                return Ok(ready);
            }
        }
    }

    /// Каким по счёту в потоке начали сообщение, которое [`Joiner::next`] отдал последним. Первое — 1.
    pub fn order(&self) -> u64 {
        self.order
    }

    /// То же у незаконченных сообщений.
    pub fn unfinished(&self) -> impl Iterator<Item = u64> {
        self.open.iter().flatten().map(|message| message.order)
    }

    /// Поток закончился. `rest` — то, что осталось после [`Joiner::next`].
    pub fn finish(&self, rest: &[u8]) -> Result<(), Refusal> {
        if rest.is_empty() && self.open.iter().all(Option::is_none) {
            Ok(())
        } else {
            Err(Refusal::Cut)
        }
    }

    /// Незаконченных сообщений других классов нет.
    pub fn is_only(&self, class: Class) -> bool {
        let mut others = self.open.iter().enumerate();
        others.all(|(at, message)| message.is_none() || at == class as usize)
    }

    /// Сколько байт занято под незаконченные сообщения.
    #[cfg(test)]
    pub fn memory(&self) -> usize {
        self.open.iter().flatten().map(|m| m.data.capacity()).sum()
    }

    /// Состояние меняет только целый кусок, поэтому обрыв можно прочитать ещё раз.
    fn piece(&mut self, input: &mut Input<'_>) -> Result<Option<(Class, Vec<u8>)>, Refusal> {
        let class = Class::get(input)?;
        let spot = Spot::get(input)?;
        let open = &mut self.open[class as usize];
        order((spot == Spot::Start) == open.is_none())?;
        let (total, had) = match open {
            Some(message) => (message.total, message.data.len()),
            None => {
                let total = u32::from_be_bytes(input.array()?) as usize;
                class.holds(total)?;
                (total, 0)
            }
        };
        let length: Num<2, 1, { PIECE as u64 }> = Wire::get(input)?;
        let length = length.get() as usize;
        link(length == PIECE.min(total - had))?;
        let data = input.take(length)?;
        let message = open.get_or_insert_with(|| {
            self.begun += 1;
            Unfinished {
                order: self.begun,
                total,
                data: Vec::new(),
            }
        });
        message.data.extend_from_slice(data);
        Ok(if message.data.len() == total {
            open.take().map(|message| {
                self.order = message.order;
                (class, message.data)
            })
        } else {
            None
        })
    }
}
