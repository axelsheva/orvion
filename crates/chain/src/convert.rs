//! Записи `format` в типах `ledger` и обратно: docs/adr/0009-ledger-identity.md#committee.

use format::Num;
use format::record as bytes;
use format::registry::MapRow;
use format::{List, Valid};
use ledger::local::Side;
use ledger::record as rules;
use ledger::state::Stop;
use std::sync::Arc;
use types::{Ids, Label, Outcome, Profile};

/// Профиль сумм P1. В байтах его нет: сеть одна.
pub(crate) const PROFILE: Profile = Profile::M3;

/// Права, X и ключи P1 — байты.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Bytes;

impl Ids for Bytes {
    type Right = bytes::Right;
    type Op = [u8; 65];
    type ReplayKey = [u8; 16];
    type RequestId = [u8; 49];
    type Homes = Arc<[Valid<MapRow>]>;

    fn home(rows: &Self::Homes, right: &bytes::Right) -> Label {
        let at = position_bytes(right);
        // Карта покрывает все позиции: это проверило чтение genesis.
        let row = rows.partition_point(|row| row.end <= at);
        rows[row].committee.clone()
    }
}

/// Позиция права: docs/d2/format.md#operation.
pub(crate) fn position_bytes(right: &bytes::Right) -> [u8; 33] {
    let mut out = [1; 33];
    out[1..].copy_from_slice(right);
    out
}

pub(crate) fn position(right: bytes::Right) -> bytes::Position {
    bytes::Position {
        code: bytes::Funds,
        right,
    }
}

pub(crate) fn op_in(op_id: &bytes::OpId) -> [u8; 65] {
    let mut out = [0; 65];
    out[..33].copy_from_slice(&position_bytes(&op_id.position.right));
    out[33..].copy_from_slice(&op_id.link);
    out
}

pub(crate) fn op_out(op_id: &[u8; 65]) -> bytes::OpId {
    bytes::OpId {
        position: position(part(&op_id[1..33])),
        link: part(&op_id[33..]),
    }
}

/// Кусок известной длины.
fn part<const N: usize>(from: &[u8]) -> [u8; N] {
    from.try_into().expect("длина куска")
}

/// Число `ledger` в байтах: пределы у них общие.
pub(crate) fn out<const LOW: u64, const HIGH: u64>(value: u64) -> Num<8, LOW, HIGH> {
    Num::new(value).expect("число ledger вне предела format")
}

pub(crate) fn number(value: u64) -> Result<types::Number, Stop> {
    Ok(types::Number::new(value)?)
}

pub(crate) fn height(value: u64) -> Result<types::Height, Stop> {
    Ok(types::Height(number(value)?))
}

pub(crate) fn amount(units: u64) -> Result<types::Amount, Stop> {
    Ok(types::Amount::new(PROFILE, units)?)
}

pub(crate) fn expiry(value: bytes::Positive) -> Result<types::Expiry, Stop> {
    Ok(types::Expiry::new(height(value.get())?)?)
}

/// Версия 1 — единственная и там, и там.
pub(crate) fn version() -> Result<types::Version, Stop> {
    Ok(types::Version::new(1)?)
}

pub(crate) fn intent_in(intent: &bytes::Intent) -> Result<types::Intent<Bytes>, Stop> {
    Ok(types::Intent::new(types::IntentFields {
        chain_id: intent.chain_id.clone(),
        intent_v: version()?,
        kind: match intent.kind {
            bytes::Kind::Transfer => types::Kind::Transfer,
        },
        source: intent.source,
        recipient: intent.recipient,
        amount: amount(intent.amount.get())?,
        expiry: expiry(intent.expiry)?,
        replay_key: intent.replay_key,
        fee_limit: amount(intent.fee_limit.get())?,
        priority: match intent.priority {
            bytes::Priority::Economy => types::Priority::Economy,
            bytes::Priority::Standard => types::Priority::Standard,
            bytes::Priority::Priority => types::Priority::Priority,
        },
        mode: match intent.mode {
            bytes::Mode::Model => types::Mode::Model,
        },
        protection_v: version()?,
    })?)
}

fn intent_out(intent: &types::Intent<Bytes>) -> bytes::Intent {
    let fields = intent.fields();
    bytes::Intent {
        chain_id: fields.chain_id.clone(),
        intent_v: bytes::Version,
        kind: match fields.kind {
            types::Kind::Transfer => bytes::Kind::Transfer,
        },
        source: fields.source,
        recipient: fields.recipient,
        amount: out(fields.amount.units()),
        expiry: out(fields.expiry.height().0.get()),
        replay_key: fields.replay_key,
        fee_limit: out(fields.fee_limit.units()),
        priority: match fields.priority {
            types::Priority::Economy => bytes::Priority::Economy,
            types::Priority::Standard => bytes::Priority::Standard,
            types::Priority::Priority => bytes::Priority::Priority,
        },
        mode: match fields.mode {
            types::Mode::Model => bytes::Mode::Model,
        },
        protection_v: bytes::Version,
    }
}

/// `request_id` в байтах: позиция и случайная часть.
pub(crate) fn request_in(id: &bytes::RequestId) -> [u8; 49] {
    let mut out = [0; 49];
    out[..33].copy_from_slice(&position_bytes(&id.position.right));
    out[33..].copy_from_slice(&id.nonce);
    out
}

fn key_out(key: &types::RequestKey<Bytes>) -> bytes::RequestKey {
    bytes::RequestKey {
        chain_id: key.chain_id.clone(),
        authority: key.authority,
        method: match key.method {
            types::Method::Submit => bytes::Method::Submit,
            types::Method::Status => bytes::Method::Status,
        },
        request_id: bytes::RequestId {
            position: position(part(&key.request_id[1..33])),
            nonce: part(&key.request_id[33..]),
        },
    }
}

pub(crate) fn binding_in(binding: &bytes::Binding) -> Result<rules::Binding<Bytes>, Stop> {
    Ok(rules::Binding {
        op_id: op_in(&binding.op_id),
        intent: intent_in(&binding.intent)?,
        rules_v: version()?,
        epoch: number(binding.epoch.get())?,
        bound_map: number(binding.bound_map.get())?,
        members: types::List::new(binding.members.as_slice().to_vec())?,
        decider: binding.decider.clone(),
        fee: amount(binding.fee.get())?,
        fee_base: amount(binding.fee_base.get())?,
    })
}

fn binding_out(binding: &rules::Binding<Bytes>) -> bytes::Binding {
    let members = List::new(binding.members.as_slice().to_vec()).and_then(Valid::new);
    bytes::Binding {
        op_id: op_out(&binding.op_id),
        intent: intent_out(&binding.intent),
        rules_v: bytes::Version,
        epoch: out(binding.epoch.get()),
        bound_map: out(binding.bound_map.get()),
        members: members.expect("участников один или двое, и они разные"),
        decider: binding.decider.clone(),
        fee: out(binding.fee.units()),
        fee_base: out(binding.fee_base.units()),
    }
}

/// Сторона — место комитета среди участников привязки.
pub(crate) fn side(members: &[Label], member: &Label) -> bytes::Side {
    if members.first() == Some(member) {
        bytes::Side::Sender
    } else {
        bytes::Side::Recipient
    }
}

pub(crate) fn verdict_in(verdict: bytes::Verdict) -> rules::Verdict {
    use types::Reason;
    rules::Verdict::Refused(match verdict {
        bytes::Verdict::Prepared => return rules::Verdict::Prepared,
        bytes::Verdict::Replay => Reason::Replay,
        bytes::Verdict::Conflict => Reason::Conflict,
        bytes::Verdict::Insufficient => Reason::Insufficient,
        bytes::Verdict::Recipient => Reason::Recipient,
        bytes::Verdict::Limit => Reason::Limit,
    })
}

fn verdict_out(verdict: rules::Verdict) -> bytes::Verdict {
    match verdict {
        rules::Verdict::Prepared => bytes::Verdict::Prepared,
        rules::Verdict::Refused(reason) => match reason_out(reason) {
            bytes::Reason::Replay => bytes::Verdict::Replay,
            bytes::Reason::Conflict => bytes::Verdict::Conflict,
            bytes::Reason::Insufficient => bytes::Verdict::Insufficient,
            bytes::Reason::Recipient => bytes::Verdict::Recipient,
            bytes::Reason::Limit => bytes::Verdict::Limit,
        },
    }
}

/// Причина отказа чужого участника.
pub(crate) fn reason_in(reason: bytes::Reason) -> rules::Verdict {
    verdict_in(match reason {
        bytes::Reason::Replay => bytes::Verdict::Replay,
        bytes::Reason::Conflict => bytes::Verdict::Conflict,
        bytes::Reason::Insufficient => bytes::Verdict::Insufficient,
        bytes::Reason::Recipient => bytes::Verdict::Recipient,
        bytes::Reason::Limit => bytes::Verdict::Limit,
    })
}

fn reason_out(reason: types::Reason) -> bytes::Reason {
    match reason {
        types::Reason::Replay => bytes::Reason::Replay,
        types::Reason::Conflict => bytes::Reason::Conflict,
        types::Reason::Insufficient => bytes::Reason::Insufficient,
        types::Reason::Recipient => bytes::Reason::Recipient,
        types::Reason::Limit => bytes::Reason::Limit,
    }
}

fn balances_out(balances: &rules::Balances) -> bytes::Balances {
    bytes::Balances {
        free: out(balances.free.units()),
        reserved: out(balances.reserved.units()),
        // Правил для заказа и залога в `ledger` ещё нет.
        order_reserved: out(0),
        pledged: out(0),
        accrued_fee: out(balances.accrued_fee.units()),
        pending_credit: out(balances.pending_credit.units()),
    }
}

fn posting_out(posting: rules::Posting) -> bytes::Posting {
    let moved = |amount: types::Amount| bytes::Moved {
        amount: out(amount.units()),
    };
    match posting {
        rules::Posting::Debit {
            released,
            accrued,
            burned,
        } => bytes::Posting::Debit(bytes::Debit {
            released: out(released.units()),
            accrued: out(accrued.units()),
            burned: out(burned.units()),
        }),
        rules::Posting::Credit(amount) => bytes::Posting::Credit(moved(amount)),
        rules::Posting::Return(amount) => bytes::Posting::Return(moved(amount)),
        rules::Posting::Cancel(amount) => bytes::Posting::Cancel(moved(amount)),
        rules::Posting::Nothing => bytes::Posting::Nothing(bytes::Nothing {}),
    }
}

/// Чего `ledger` не знает: ссылка записи на её основание и участники X.
pub(crate) struct Around<'a> {
    pub ground: Option<&'a bytes::Ground>,
    pub members: &'a [Label],
    /// Есть только у местной X: её участник один, и место в `members` стороны не даёт.
    pub side: Option<Side>,
}

/// Запись роли. `None` — не хватило ссылки: вызывающий ошибся.
pub(crate) fn content_out(
    me: &Label,
    content: &rules::Content<Bytes>,
    around: &Around<'_>,
) -> Option<bytes::Content> {
    let ground = || around.ground.cloned();
    let side = |members: &[Label], member: &Label| match around.side {
        Some(Side::Sender) => bytes::Side::Sender,
        Some(Side::Recipient) => bytes::Side::Recipient,
        None => side(members, member),
    };
    Some(match content {
        rules::Content::Bind { key, binding } => bytes::Content::Bind(Box::new(bytes::Bind {
            request: key_out(key),
            binding: binding_out(binding),
        })),
        rules::Content::Link { key, op_id, intent } => {
            bytes::Content::Link(Box::new(bytes::Link {
                request: key_out(key),
                op_id: op_out(op_id),
                intent: intent_out(intent),
            }))
        }
        rules::Content::Deny {
            key,
            op_id,
            intent,
            height,
            fee,
            denial,
        } => bytes::Content::Deny(Box::new(bytes::Deny {
            request: key_out(key),
            op_id: op_out(op_id),
            intent: intent_out(intent),
            height: out(height.0.get()),
            fee: out(fee.units()),
            answer: match denial {
                rules::Denial::Expired => bytes::DenyAnswer::Expired,
                rules::Denial::FeeLimit => bytes::DenyAnswer::FeeLimit,
            },
        })),
        rules::Content::Read {
            key,
            op_id,
            expiry,
            position,
            height,
            status,
        } => bytes::Content::Read(Box::new(bytes::Read {
            request: key_out(key),
            op_id: op_out(op_id),
            expiry: out(expiry.height().0.get()),
            position: out(position.get()),
            height: out(height.0.get()),
            answer: match status {
                rules::Status::Pending => bytes::ReadAnswer::Pending,
                rules::Status::Final(Outcome::Commit) => bytes::ReadAnswer::Commit,
                rules::Status::Final(Outcome::Abort) => bytes::ReadAnswer::Abort,
                rules::Status::NotBound => bytes::ReadAnswer::Unbound,
            },
        })),
        rules::Content::Evidence {
            op_id,
            participant,
            verdict,
            height,
        } => bytes::Content::Evidence(Box::new(bytes::Evidence {
            op_id: op_out(op_id),
            side: side(around.members, participant),
            verdict: verdict_out(*verdict),
            ground: ground()?,
            height: out(height.0.get()),
        })),
        rules::Content::Height {
            previous,
            new,
            epoch,
        } => bytes::Content::Height(bytes::Height {
            before: out(previous.0.get()),
            after: out(new.0.get()),
            epoch: out(epoch.get()),
        }),
        rules::Content::Result {
            op_id,
            basis,
            height,
        } => bytes::Content::Outcome(Box::new(bytes::Outcome {
            op_id: op_out(op_id),
            basis: match basis {
                rules::Basis::Complete => bytes::Basis::Complete,
                rules::Basis::Refusal(who) => match side(around.members, who) {
                    bytes::Side::Sender => bytes::Basis::SenderRefused,
                    bytes::Side::Recipient => bytes::Basis::RecipientRefused,
                },
                rules::Basis::Deadline => bytes::Basis::Expired,
            },
            height: out(height.0.get()),
        })),
        rules::Content::Prepare { binding, hold } => {
            let (side, amount) = match hold {
                rules::Hold::Reserve(amount) => (bytes::Side::Sender, amount),
                rules::Hold::Credit(amount) => (bytes::Side::Recipient, amount),
            };
            bytes::Content::Prepare(Box::new(bytes::Prepare {
                side,
                binding: binding_out(binding),
                amount: out(amount.units()),
            }))
        }
        rules::Content::Refuse {
            binding,
            reason,
            balances,
        } => bytes::Content::Refuse(Box::new(bytes::Refuse {
            side: side(binding.members.as_slice(), me),
            binding: binding_out(binding),
            reason: reason_out(*reason),
            balances: balances_out(balances),
        })),
        rules::Content::Apply { op_id, posting } => bytes::Content::Apply(Box::new(bytes::Apply {
            op_id: op_out(op_id),
            side: side(around.members, me),
            outcome: ground()?,
            posting: posting_out(*posting),
        })),
    })
}
