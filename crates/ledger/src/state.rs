//! Состояние роли из принятого префикса её журнала: docs/d2/a11-data.md#a11-2.
//! Свёртка не выбирает переход и не проверяет правила A10. Она останавливает роль на записи,
//! которая не продолжает префикс или противоречит состоянию.

#[cfg(test)]
mod tests;

use std::collections::BTreeMap;

use types::{
    Action, Amount, AmountError, Answer, FormError, Height, Label, Number, OpId, Outcome, Reason,
    RequestKey, Seq,
};

use crate::record::{
    Balances, Basis, Binding, Content, Denial, Hold, Posting, Record, Status, Verdict,
};

/// Роль остановлена: состояния и ответа нет.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stop {
    /// Запись чужого журнала.
    Owner,
    /// Номер не следующий.
    Seq,
    /// Предшественник неверен.
    Prev,
    /// Вид записи не этой роли.
    Role,
    /// Не значение модели: строка журнала не читается (в том числе из-за неизвестного вида)
    /// или номер вышел за предел.
    Form(FormError),
    /// Содержание противоречит префиксу.
    Contradiction,
    Amount(AmountError),
}

impl From<AmountError> for Stop {
    fn from(error: AmountError) -> Self {
        Self::Amount(error)
    }
}

impl From<FormError> for Stop {
    fn from(error: FormError) -> Self {
        Self::Form(error)
    }
}

/// Ответ, который даёт принятая запись. `read` есть только у чтения статуса.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Reply {
    pub answer: Answer,
    /// Позиция прочитанного префикса D и высота на ней.
    pub read: Option<(Number, Height)>,
}

/// Сохранённый ответ D на ключ обращения и содержание, с которым сравнивают повтор.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Saved {
    pub action: Action,
    pub reply: Reply,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Phase {
    Prepared(Hold),
    Refused(Reason),
    Applied(Outcome),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Operation {
    /// Нет только у ABORT без подготовки.
    pub binding: Option<Binding>,
    pub phase: Phase,
}

/// Состояние `replay_key`. Свободного ключа в таблице нет.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Key {
    Busy(OpId),
    Spent(OpId),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Participant {
    /// docs/d3/a10-ledger.md#no-credit. За прогон не меняется.
    pub accepts_credit: bool,
    pub balances: Balances,
    /// Ключ — право-отправитель и `replay_key`.
    pub keys: BTreeMap<(Label, Label), Key>,
    pub operations: BTreeMap<OpId, Operation>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Decider {
    pub height: Height,
    pub bindings: BTreeMap<OpId, Binding>,
    /// Ключ — X и участник. Значение — ответ и высота принятия.
    pub evidence: BTreeMap<(OpId, Label), (Verdict, Height)>,
    /// Основание итога и высота решения.
    pub results: BTreeMap<OpId, (Basis, Height)>,
    // shortcut: поиск перебором, у `RequestKey` нет порядка. Заменить, когда обращений станут тысячи.
    requests: Vec<(RequestKey, Saved)>,
}

impl Decider {
    pub fn saved(&self, key: &RequestKey) -> Option<&Saved> {
        self.requests
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, saved)| saved)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Role {
    /// A или B.
    Participant(Participant),
    /// D.
    Decider(Decider),
}

/// Одна роль: владелец, позиция принятого префикса и состояние из него.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ledger {
    owner: Label,
    position: Number,
    role: Role,
}

impl Ledger {
    /// Начальное состояние участника: все остатки, кроме свободного, равны нулю.
    pub fn participant(owner: Label, free: Amount, accepts_credit: bool) -> Result<Self, Stop> {
        let zero = Amount::new(free.profile(), 0)?;
        let balances = Balances {
            free,
            reserved: zero,
            pending_credit: zero,
            accrued_fee: zero,
            burned: zero,
        };
        let participant = Participant {
            accepts_credit,
            balances,
            keys: BTreeMap::new(),
            operations: BTreeMap::new(),
        };
        Self::start(owner, Role::Participant(participant))
    }

    /// Начальное состояние D.
    pub fn decider(owner: Label, height: Height) -> Result<Self, Stop> {
        let decider = Decider {
            height,
            bindings: BTreeMap::new(),
            evidence: BTreeMap::new(),
            results: BTreeMap::new(),
            requests: Vec::new(),
        };
        Self::start(owner, Role::Decider(decider))
    }

    fn start(owner: Label, role: Role) -> Result<Self, Stop> {
        let position = Number::new(0)?;
        Ok(Self {
            owner,
            position,
            role,
        })
    }

    pub fn owner(&self) -> &Label {
        &self.owner
    }

    /// Номер последней принятой записи, до первой 0.
    pub fn position(&self) -> Number {
        self.position
    }

    pub fn role(&self) -> &Role {
        &self.role
    }

    /// Запись со следующим номером. Состояние и ответ даёт только [`Self::accept`].
    pub fn propose(&self, content: Content) -> Result<Record, Stop> {
        Ok(Record {
            owner: self.owner.clone(),
            seq: self.next()?,
            prev: self.position,
            content,
        })
    }

    fn next(&self) -> Result<Seq, Stop> {
        Ok(Seq::new(Number::new(self.position.get() + 1)?)?)
    }

    /// Свёртка принятого префикса поверх этого состояния.
    pub fn recover(self, prefix: impl IntoIterator<Item = Record>) -> Result<Self, Stop> {
        prefix
            .into_iter()
            .try_fold(self, |ledger, record| Ok(ledger.accept(record)?.0))
    }

    /// Один принятый переход. `self` забирается: после остановки прежнего состояния тоже нет.
    pub fn accept(mut self, record: Record) -> Result<(Self, Option<Reply>), Stop> {
        if record.owner != self.owner {
            return Err(Stop::Owner);
        }
        if record.seq != self.next()? {
            return Err(Stop::Seq);
        }
        if record.prev != self.position {
            return Err(Stop::Prev);
        }
        let reply = match &mut self.role {
            Role::Participant(participant) => participant.apply(record.content)?,
            Role::Decider(decider) => decider.apply(record.content)?,
        };
        self.position = record.seq.number();
        Ok((self, reply))
    }
}

/// Одноразовый факт второй записью не переписывают.
fn once<K: Ord, V>(map: &mut BTreeMap<K, V>, key: K, value: V) -> Result<(), Stop> {
    match map.insert(key, value) {
        None => Ok(()),
        Some(_) => Err(Stop::Contradiction),
    }
}

fn answer(answer: Answer) -> Reply {
    Reply { answer, read: None }
}

impl Participant {
    fn apply(&mut self, content: Content) -> Result<Option<Reply>, Stop> {
        match content {
            Content::Prepare { binding, hold } => {
                let amount = binding.intent.fields().amount;
                let due = match hold {
                    Hold::Reserve(_) => Hold::Reserve(amount.checked_add(binding.fee)?),
                    Hold::Credit(_) => Hold::Credit(amount),
                };
                if hold != due {
                    return Err(Stop::Contradiction);
                }
                let balances = &mut self.balances;
                match hold {
                    Hold::Reserve(amount) => {
                        balances.free = balances.free.checked_sub(amount)?;
                        balances.reserved = balances.reserved.checked_add(amount)?;
                        let busy = Key::Busy(binding.op_id.clone());
                        once(&mut self.keys, replay_key(&binding), busy)?;
                    }
                    Hold::Credit(amount) => {
                        balances.pending_credit = balances.pending_credit.checked_add(amount)?;
                    }
                }
                self.record(binding, Phase::Prepared(hold))?;
                Ok(Some(answer(Answer::Prepared)))
            }
            Content::Refuse {
                binding,
                reason,
                balances,
            } => {
                if balances != self.balances {
                    return Err(Stop::Contradiction);
                }
                self.record(binding, Phase::Refused(reason))?;
                Ok(Some(answer(Answer::Refused(reason))))
            }
            Content::Apply { op_id, posting } => {
                self.post(op_id, posting)?;
                Ok(Some(answer(Answer::Applied(posting.outcome()))))
            }
            Content::Bind { .. }
            | Content::Link { .. }
            | Content::Deny { .. }
            | Content::Read { .. }
            | Content::Evidence { .. }
            | Content::Height { .. }
            | Content::Result { .. } => Err(Stop::Role),
        }
    }

    /// Первая запись участника по X: подготовка или отказ.
    fn record(&mut self, binding: Binding, phase: Phase) -> Result<(), Stop> {
        let op_id = binding.op_id.clone();
        let operation = Operation {
            binding: Some(binding),
            phase,
        };
        once(&mut self.operations, op_id, operation)
    }

    fn post(&mut self, op_id: OpId, posting: Posting) -> Result<(), Stop> {
        let operation = self.operations.get(&op_id);
        let binding = operation.and_then(|o| o.binding.clone());
        let balances = &mut self.balances;
        // Проводка обязана снимать ровно то, что связала эта X, иначе она взяла бы чужой резерв.
        match (posting, operation.map(|o| &o.phase)) {
            (
                Posting::Debit {
                    released,
                    accrued,
                    burned,
                },
                Some(&Phase::Prepared(Hold::Reserve(held))),
            ) if released == held => {
                let binding = binding.as_ref().ok_or(Stop::Contradiction)?;
                // Доли комиссии выбирает переход, здесь проверяют только их сумму.
                if accrued.checked_add(burned)? != binding.fee {
                    return Err(Stop::Contradiction);
                }
                balances.reserved = balances.reserved.checked_sub(released)?;
                balances.accrued_fee = balances.accrued_fee.checked_add(accrued)?;
                balances.burned = balances.burned.checked_add(burned)?;
                let key = replay_key(binding);
                self.keys.insert(key, Key::Spent(op_id.clone()));
            }
            (Posting::Return(amount), Some(&Phase::Prepared(Hold::Reserve(held))))
                if amount == held =>
            {
                balances.reserved = balances.reserved.checked_sub(amount)?;
                balances.free = balances.free.checked_add(amount)?;
                self.keys
                    .remove(&replay_key(binding.as_ref().ok_or(Stop::Contradiction)?));
            }
            (Posting::Credit(amount), Some(&Phase::Prepared(Hold::Credit(held))))
                if amount == held =>
            {
                balances.pending_credit = balances.pending_credit.checked_sub(amount)?;
                balances.free = balances.free.checked_add(amount)?;
            }
            (Posting::Cancel(amount), Some(&Phase::Prepared(Hold::Credit(held))))
                if amount == held =>
            {
                balances.pending_credit = balances.pending_credit.checked_sub(amount)?;
            }
            (Posting::Nothing, None | Some(Phase::Refused(_))) => {}
            _ => return Err(Stop::Contradiction),
        }
        let phase = Phase::Applied(posting.outcome());
        self.operations.insert(op_id, Operation { binding, phase });
        Ok(())
    }
}

/// Область `replay_key` — право-отправитель из намерения.
fn replay_key(binding: &Binding) -> (Label, Label) {
    let intent = binding.intent.fields();
    (intent.source.clone(), intent.replay_key.clone())
}

impl Decider {
    fn apply(&mut self, content: Content) -> Result<Option<Reply>, Stop> {
        match content {
            Content::Bind { key, binding } => {
                let action = Action::Submit(binding.intent.clone());
                once(&mut self.bindings, binding.op_id.clone(), binding)?;
                self.save(key, action, answer(Answer::Accepted))
            }
            Content::Link { key, op_id, intent } => {
                if !self.bindings.contains_key(&op_id) {
                    return Err(Stop::Contradiction);
                }
                self.save(key, Action::Submit(intent), answer(Answer::Accepted))
            }
            Content::Deny {
                key,
                intent,
                denial,
                ..
            } => {
                let denied = match denial {
                    Denial::Expired => Answer::Expired,
                    Denial::FeeLimit => Answer::FeeLimit,
                };
                self.save(key, Action::Submit(intent), answer(denied))
            }
            Content::Read {
                key,
                op_id,
                expiry,
                position,
                height,
                status,
            } => {
                let reply = Reply {
                    answer: match status {
                        Status::Pending => Answer::Pending,
                        Status::Final(outcome) => Answer::Final(outcome),
                        Status::NotBound => Answer::NotBound,
                    },
                    read: Some((position, height)),
                };
                self.save(key, Action::Status { op_id, expiry }, reply)
            }
            Content::Evidence {
                op_id,
                participant,
                verdict,
                height,
            } => {
                once(&mut self.evidence, (op_id, participant), (verdict, height))?;
                Ok(None)
            }
            Content::Height { previous, new, .. } => {
                if previous != self.height || new <= previous {
                    return Err(Stop::Contradiction);
                }
                self.height = new;
                Ok(None)
            }
            Content::Result {
                op_id,
                basis,
                height,
            } => {
                once(&mut self.results, op_id, (basis, height))?;
                Ok(None)
            }
            Content::Prepare { .. } | Content::Refuse { .. } | Content::Apply { .. } => {
                Err(Stop::Role)
            }
        }
    }

    fn save(
        &mut self,
        key: RequestKey,
        action: Action,
        reply: Reply,
    ) -> Result<Option<Reply>, Stop> {
        if self.saved(&key).is_some() {
            return Err(Stop::Contradiction);
        }
        self.requests.push((key, Saved { action, reply }));
        Ok(Some(reply))
    }
}
