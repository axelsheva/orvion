//! Операция, запрос и запись роли: docs/d2/format.md#operation, docs/d2/format.md#record.

use crate::moves::{self, PlanRecord};
use crate::registry::{Cancel, Checkpoint, Close, Freeze, Handover, ReadyRecord};
use crate::wire::{List, Num, Refusal, Rule, Valid, code, only, record, variant};
use types::{Label, MAX};

/// Сумма, комиссия, остаток, высота, эпоха, номер карты или записи.
pub type Number = Num<8, 0, MAX>;
/// То же, но больше 0.
pub type Positive = Num<8, 1, MAX>;
/// Номер записи в блоке или место источника, с нуля.
pub type Spot = Num<4, 0, 65_534>;
pub type Hash = [u8; 32];
/// Право на средства: хеш `02` от алгоритма и открытого ключа.
pub type Right = [u8; 32];
/// Открытый ключ ML-DSA-65.
pub type PublicKey = Box<[u8; 1952]>;
/// Подпись ML-DSA-65.
pub type Signature = Box<[u8; 3309]>;

only! {
    /// Версия 1.
    Version = b"\x00\x01", Version, true;
    /// ML-DSA-65. Код 0 занят условной подписью TEST из P0.
    Algorithm = b"\x01", Code, true;
    /// Право на средства. Код 2 занят служебным правом.
    Funds = b"\x01", Code, false;
}

code! {
    Kind { 1 Transfer "TRANSFER", }
    Priority { 1 Economy "Economy", 2 Standard "Standard", 3 Priority "Priority", }
    Mode { 1 Model "MODEL", }
    Method { 1 Submit "подача", 2 Status "статус", }
    Side { 1 Sender "отправитель", 2 Recipient "получатель", }
    /// Код отказа участника. Номера общие с [`Verdict`].
    Reason {
        1 Replay "REPLAY",
        2 Conflict "CONFLICT",
        3 Insufficient "INSUFFICIENT",
        4 Recipient "RECIPIENT",
        5 Limit "LIMIT",
    }
    Verdict {
        0 Prepared "PREPARED",
        1 Replay "REPLAY",
        2 Conflict "CONFLICT",
        3 Insufficient "INSUFFICIENT",
        4 Recipient "RECIPIENT",
        5 Limit "LIMIT",
    }
    DenyAnswer { 1 Expired "EXPIRED", 2 FeeLimit "FEE_LIMIT", }
    ReadAnswer { 1 Pending "PENDING", 2 Commit "COMMIT", 3 Abort "ABORT", 4 Unbound "не привязана", }
    /// Первое основание даёт COMMIT, остальные — ABORT.
    Basis {
        1 Complete "набор полон",
        2 SenderRefused "отказ отправителя",
        3 RecipientRefused "отказ получателя",
        4 Expired "срок",
    }
}

record! {
    /// Позиция: 33 байта. Порядок позиций — порядок их байтов.
    Position {
        "код" code: Funds,
        "право" right: Right,
    }
    /// X. Соответствие намерению чтение не проверяет.
    OpId {
        "позиция" position: Position,
        "связь" link: Hash,
    }
    RequestId {
        "позиция" position: Position,
        "случайная часть" nonce: [u8; 16],
    }
    Intent {
        "chain_id" chain_id: Label,
        "intent_v" intent_v: Version,
        "kind" kind: Kind,
        "source" source: Right,
        "recipient" recipient: Right,
        "amount" amount: Positive,
        "expiry" expiry: Positive,
        "replay_key" replay_key: [u8; 16],
        "fee_limit" fee_limit: Number,
        "priority" priority: Priority,
        "mode" mode: Mode,
        "protection_v" protection_v: Version,
    }
    RequestKey {
        "chain_id" chain_id: Label,
        "authority" authority: Right,
        "method" method: Method,
        "request_id" request_id: RequestId,
    }
    /// Разрешение или обращение клиента. Подпись чтение не проверяет.
    Permit {
        "алгоритм" algorithm: Algorithm,
        "ключ" key: PublicKey,
        "подпись" signature: Signature,
    }
    Binding {
        "op_id" op_id: OpId,
        "намерение" intent: Intent,
        "rules_v" rules_v: Version,
        "epoch" epoch: Number,
        "bound_map" bound_map: Number,
        "members" members: Valid<Members>,
        "decider" decider: Label,
        "fee" fee: Number,
        "fee_base" fee_base: Number,
    }
    Record {
        "store_v" store_v: Version,
        "owner" owner: Label,
        "seq" seq: Positive,
        "содержание" content: Content,
    }
    Bind {
        "запрос" request: RequestKey,
        "привязка" binding: Binding,
    }
    Link {
        "запрос" request: RequestKey,
        "op_id" op_id: OpId,
        "намерение" intent: Intent,
    }
    Deny {
        "запрос" request: RequestKey,
        "op_id" op_id: OpId,
        "намерение" intent: Intent,
        "height" height: Positive,
        "fee" fee: Number,
        "ответ" answer: DenyAnswer,
    }
    Read {
        "запрос" request: RequestKey,
        "op_id" op_id: OpId,
        "expiry" expiry: Positive,
        "position" position: Number,
        "height" height: Positive,
        "ответ" answer: ReadAnswer,
    }
    Prepare {
        "сторона" side: Side,
        "привязка" binding: Binding,
        "сумма" amount: Positive,
    }
    Refuse {
        "сторона" side: Side,
        "привязка" binding: Binding,
        "причина" reason: Reason,
        "остатки" balances: Balances,
    }
    Evidence {
        "op_id" op_id: OpId,
        "сторона" side: Side,
        "verdict" verdict: Verdict,
        "основание" ground: Ground,
        "height" height: Positive,
    }
    Height {
        "прежняя" before: Number,
        "новая" after: Positive,
        "epoch" epoch: Number,
    }
    Outcome {
        "op_id" op_id: OpId,
        "основание" basis: Basis,
        "height" height: Positive,
    }
    Apply {
        "op_id" op_id: OpId,
        "сторона" side: Side,
        "итог" outcome: Ground,
        "проводка" posting: Posting,
    }
    Balances {
        "free" free: Number,
        "reserved" reserved: Number,
        "order_reserved" order_reserved: Number,
        "pledged" pledged: Number,
        "accrued_fee" accrued_fee: Number,
        "pending_credit" pending_credit: Number,
    }
    /// Запись своего журнала.
    Own { "seq" seq: Positive, }
    /// Запись в блоке другого комитета.
    Foreign {
        "комитет" committee: Label,
        "блок" block: Hash,
        "место" place: Spot,
    }
    Debit {
        "released" released: Number,
        "accrued" accrued: Number,
        "burned" burned: Number,
    }
    Moved { "amount" amount: Positive, }
    Nothing {}
}

variant! {
    /// Вид записи. Коды 13–19 описаны в docs/d2/format-net.md#registry, коды 20–30 — в docs/d2/format-move.md#records.
    /// Коды 11 и 12 дают отказ.
    Content {
        1 Bind(Box<Bind>) "BIND",
        2 Link(Box<Link>) "LINK",
        3 Deny(Box<Deny>) "DENY",
        4 Read(Box<Read>) "READ",
        5 Prepare(Box<Prepare>) "PREPARE",
        6 Refuse(Box<Refuse>) "REFUSE",
        7 Evidence(Box<Evidence>) "EVIDENCE",
        8 Height(Height) "HEIGHT",
        9 Outcome(Box<Outcome>) "RESULT",
        10 Apply(Box<Apply>) "APPLY",
        13 Plan(Box<PlanRecord>) "PLAN",
        14 Close(Box<Close>) "CLOSE",
        15 Ready(Box<ReadyRecord>) "READY",
        16 Handover(Box<Handover>) "HANDOVER",
        17 Checkpoint(Box<Checkpoint>) "POINT",
        18 Freeze(Freeze) "FREEZE",
        19 Cancel(Cancel) "CANCEL",
        20 Map(Box<moves::Map>) "MAP",
        21 MoveCancel(moves::MoveCancel) "MOVE_CANCEL",
        22 Window(Box<moves::Window>) "WINDOW",
        23 NoPlan(Box<moves::NoPlan>) "NOPLAN",
        24 Copies(Box<moves::Copies>) "COPIES",
        25 Shut(Box<Valid<moves::Shut>>) "SHUT",
        26 Border(Box<moves::Border>) "BORDER",
        27 Moved(Box<moves::Moved>) "MOVED",
        28 Reopen(Box<moves::Reopen>) "REOPEN",
        29 WindowEnd(Box<moves::WindowEnd>) "WINDOW_END",
        30 Open(Box<Valid<moves::Open>>) "OPEN",
    }
    /// Ссылка на запись.
    Ground {
        1 Own(Own) "своя",
        2 Foreign(Foreign) "чужая",
    }
    Posting {
        1 Debit(Debit) "списание",
        2 Credit(Moved) "зачисление",
        3 Return(Moved) "возврат",
        4 Cancel(Moved) "отмена",
        5 Nothing(Nothing) "нет",
    }
}

/// Комитеты X: сначала отправителя, затем получателя. Один, если оба права у одного.
pub type Members = List<Label, 1, 2>;

impl Rule for Members {
    fn check(&self) -> Result<(), Refusal> {
        match self.as_slice() {
            [first, second] if first == second => Err(Refusal::Order),
            _ => Ok(()),
        }
    }
}
