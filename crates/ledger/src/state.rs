//! Состояние роли из принятого префикса её журнала: docs/d2/a11-data.md#a11-2.
//! Свёртка не выбирает переход и не проверяет правила A10. Она останавливает роль на записи,
//! которая не продолжает префикс или противоречит состоянию.
//! Исключение — местная X: её записи после привязки сверяют с цепочкой из [`crate::local`].

#[cfg(test)]
mod tests;

use std::collections::{BTreeMap, VecDeque};

use types::{
    Action, Amount, AmountError, Answer, FormError, Height, Ids, IntentFields, Label, Marks,
    Number, Outcome, Profile, Reason, RequestKey, Seq,
};

use crate::local::{self, Due, Side, is_local};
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
pub struct Saved<I: Ids = Marks> {
    pub action: Action<I>,
    pub reply: Reply,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Phase {
    Prepared(Hold),
    Refused(Reason),
    Applied(Outcome),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Operation<I: Ids = Marks> {
    /// Нет только у ABORT без подготовки.
    pub binding: Option<Binding<I>>,
    pub phase: Phase,
}

/// Состояние `replay_key`. Свободного ключа в таблице нет.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Key<I: Ids = Marks> {
    Busy(I::Op),
    Spent(I::Op),
}

/// Одно право участника.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Account {
    pub balances: Balances,
    /// docs/d3/a10-ledger.md#no-credit. За прогон не меняется.
    pub accepts_credit: bool,
    /// Право есть в состоянии: оно из опыта или получило зачисление.
    /// Подготовка и отказ права не создают: docs/adr/0009-ledger-identity.md#committee.
    pub exists: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Participant<I: Ids = Marks> {
    /// Ноль профиля этого журнала.
    zero: Amount,
    // shortcut: карта не меняется. Смену карты исполнит задача, которая переносит диапазоны.
    homes: I::Homes,
    pub accounts: BTreeMap<I::Right, Account>,
    /// Ключ — право-отправитель и `replay_key`.
    pub keys: BTreeMap<(I::Right, I::ReplayKey), Key<I>>,
    pub operations: BTreeMap<I::Op, Operation<I>>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Decider<I: Ids = Marks> {
    pub height: Height,
    pub bindings: BTreeMap<I::Op, Binding<I>>,
    /// Ключ — X и комитет участника. Значение — ответ и высота принятия.
    pub evidence: BTreeMap<(I::Op, Label), (Verdict, Height)>,
    /// Основание итога и высота решения.
    pub results: BTreeMap<I::Op, (Basis, Height)>,
    // shortcut: поиск перебором, у `RequestKey` нет порядка. Заменить, когда обращений станут тысячи.
    requests: Vec<(RequestKey<I>, Saved<I>)>,
}

impl<I: Ids> Decider<I> {
    pub fn saved(&self, key: &RequestKey<I>) -> Option<&Saved<I>> {
        self.requests
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, saved)| saved)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Role<I: Ids = Marks> {
    /// A или B.
    Participant(Participant<I>),
    /// D.
    Decider(Decider<I>),
    /// Комитет P1: права участника и роль D в одном журнале.
    Committee(Participant<I>, Decider<I>),
}

/// Один журнал: владелец, позиция принятого префикса и состояние из него.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ledger<I: Ids = Marks> {
    owner: Label,
    position: Number,
    role: Role<I>,
    /// Какие записи местной X обязаны идти следующими. Вне её цепочки пусто.
    due: VecDeque<Due<I>>,
}

impl Ledger {
    /// Начальное состояние участника P0: одно право, равное метке владельца.
    pub fn participant(owner: Label, free: Amount, accepts_credit: bool) -> Result<Self, Stop> {
        let rights = [(owner.clone(), free, accepts_credit)];
        let participant = Participant::start(&owner, (), free.profile(), rights)?;
        let position = Number::new(0)?;
        Ok(Self {
            owner,
            position,
            role: Role::Participant(participant),
            due: VecDeque::new(),
        })
    }

    /// Начальное состояние D из P0.
    pub fn decider(owner: Label, height: Height) -> Result<Self, Stop> {
        let position = Number::new(0)?;
        Ok(Self {
            owner,
            position,
            role: Role::Decider(Decider::start(height)),
            due: VecDeque::new(),
        })
    }
}

impl<I: Ids> Participant<I> {
    /// Начальные права: свободный остаток и отметка о зачислениях. Остальные остатки нулевые.
    fn start(
        owner: &Label,
        homes: I::Homes,
        profile: Profile,
        rights: impl IntoIterator<Item = (I::Right, Amount, bool)>,
    ) -> Result<Self, Stop> {
        let mut participant = Self {
            zero: Amount::new(profile, 0)?,
            homes,
            accounts: BTreeMap::new(),
            keys: BTreeMap::new(),
            operations: BTreeMap::new(),
        };
        for (right, free, accepts_credit) in rights {
            if free.profile() != profile {
                return Err(AmountError::Profile.into());
            }
            if I::home(&participant.homes, &right) != *owner {
                return Err(Stop::Contradiction);
            }
            let account = Account {
                balances: Balances {
                    free,
                    ..participant.balances(&right)
                },
                accepts_credit,
                exists: true,
            };
            once(&mut participant.accounts, right, account)?;
        }
        Ok(participant)
    }

    /// Право этого журнала в X: отправителя или получателя, чей комитет по карте — `me`.
    pub(crate) fn own<'a>(&self, me: &Label, intent: &'a IntentFields<I>) -> Option<&'a I::Right> {
        [&intent.source, &intent.recipient]
            .into_iter()
            .find(|right| I::home(&self.homes, right) == *me)
    }

    /// Местную X ведёт один комитет во всех ролях: оба права живут в этом журнале, и D — он же.
    fn leads(&self, me: &Label, binding: &Binding<I>) -> Result<(), Stop> {
        let intent = binding.intent.fields();
        let homes = [&intent.source, &intent.recipient].map(|right| I::home(&self.homes, right));
        let named = [&binding.decider, &binding.members.as_slice()[0]];
        if homes.iter().chain(named).all(|name| name == me) {
            Ok(())
        } else {
            Err(Stop::Contradiction)
        }
    }

    /// Остатки права. У права без записей все нулевые.
    pub fn balances(&self, right: &I::Right) -> Balances {
        self.accounts
            .get(right)
            .map_or_else(|| self.zeros(), |account| account.balances)
    }

    fn zeros(&self) -> Balances {
        let zero = self.zero;
        Balances {
            free: zero,
            reserved: zero,
            pending_credit: zero,
            accrued_fee: zero,
            burned: zero,
        }
    }

    pub fn accepts_credit(&self, right: &I::Right) -> bool {
        self.accounts
            .get(right)
            .is_none_or(|account| account.accepts_credit)
    }

    /// Запись о праве. Новая несёт только ожидаемое зачисление: самого права ещё нет.
    fn account(&mut self, right: &I::Right) -> &mut Account {
        let balances = self.balances(right);
        self.accounts.entry(right.clone()).or_insert(Account {
            balances,
            accepts_credit: true,
            exists: false,
        })
    }
}

impl<I: Ids> Decider<I> {
    fn start(height: Height) -> Self {
        Self {
            height,
            bindings: BTreeMap::new(),
            evidence: BTreeMap::new(),
            results: BTreeMap::new(),
            requests: Vec::new(),
        }
    }
}

impl<I: Ids> Ledger<I> {
    /// Начальное состояние комитета: позиция принятого префикса, высота D, карта и его права.
    /// Право чужого комитета — противоречие.
    pub fn committee(
        owner: Label,
        position: Number,
        height: Height,
        profile: Profile,
        homes: I::Homes,
        rights: impl IntoIterator<Item = (I::Right, Amount, bool)>,
    ) -> Result<Self, Stop> {
        let participant = Participant::start(&owner, homes, profile, rights)?;
        Ok(Self {
            owner,
            position,
            role: Role::Committee(participant, Decider::start(height)),
            due: VecDeque::new(),
        })
    }

    pub fn owner(&self) -> &Label {
        &self.owner
    }

    /// Номер последней принятой записи, до первой 0.
    pub fn position(&self) -> Number {
        self.position
    }

    pub fn role(&self) -> &Role<I> {
        &self.role
    }

    /// Следующая запись цепочки местной X и её сторона. Другую [`Self::accept`] не примет.
    pub fn due(&self) -> Option<&Due<I>> {
        self.due.front()
    }

    /// Права участника, если этот журнал их ведёт.
    pub(crate) fn rights(&self) -> Result<&Participant<I>, Stop> {
        match &self.role {
            Role::Participant(participant) | Role::Committee(participant, _) => Ok(participant),
            Role::Decider(_) => Err(Stop::Role),
        }
    }

    /// Запись со следующим номером. Состояние и ответ даёт только [`Self::accept`].
    pub fn propose(&self, content: Content<I>) -> Result<Record<I>, Stop> {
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
    pub fn recover(self, prefix: impl IntoIterator<Item = Record<I>>) -> Result<Self, Stop> {
        prefix
            .into_iter()
            .try_fold(self, |ledger, record| Ok(ledger.accept(record)?.0))
    }

    /// Один принятый переход. `self` забирается: после остановки прежнего состояния тоже нет.
    pub fn accept(mut self, record: Record<I>) -> Result<(Self, Option<Reply>), Stop> {
        if record.owner != self.owner {
            return Err(Stop::Owner);
        }
        if record.seq != self.next()? {
            return Err(Stop::Seq);
        }
        if record.prev != self.position {
            return Err(Stop::Prev);
        }
        let due = self.due.pop_front();
        if let Some((_, expected)) = &due
            && *expected != record.content
        {
            return Err(Stop::Contradiction);
        }
        let reply = match &mut self.role {
            Role::Participant(participant) => participant.apply(&self.owner, record.content)?,
            Role::Decider(decider) => decider.apply(record.content)?,
            // Позиция общая, а часть состояния выбирает вид записи.
            Role::Committee(participant, decider) => match record.content {
                content @ (Content::Prepare { .. }
                | Content::Refuse { .. }
                | Content::Apply { .. }) => match (due, &content) {
                    (Some((Side::Recipient, _)), _) => participant.receive(content)?,
                    // Без своей привязки местной X нет.
                    (None, Content::Prepare { binding, .. } | Content::Refuse { binding, .. })
                        if is_local(binding) =>
                    {
                        return Err(Stop::Contradiction);
                    }
                    _ => participant.apply(&self.owner, content)?,
                },
                Content::Bind { key, binding } => {
                    if is_local(&binding) {
                        participant.leads(&self.owner, &binding)?;
                        self.due = local::chain(&self.owner, participant, decider, &binding)?;
                    }
                    decider.apply(Content::Bind { key, binding })?
                }
                content => decider.apply(content)?,
            },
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

impl<I: Ids> Participant<I> {
    fn apply(&mut self, me: &Label, content: Content<I>) -> Result<Option<Reply>, Stop> {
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
                let intent = binding.intent.fields();
                let right = match hold {
                    Hold::Reserve(_) => &intent.source,
                    Hold::Credit(_) => &intent.recipient,
                }
                .clone();
                if I::home(&self.homes, &right) != *me {
                    return Err(Stop::Contradiction);
                }
                let mut balances = self.balances(&right);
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
                self.account(&right).balances = balances;
                self.record(binding, Phase::Prepared(hold))?;
                Ok(Some(answer(Answer::Prepared)))
            }
            Content::Refuse {
                binding,
                reason,
                balances,
            } => {
                let right = self.own(me, binding.intent.fields());
                if balances != self.balances(right.ok_or(Stop::Contradiction)?) {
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

    /// Запись получателя местной X. Её уже сверили с цепочкой, а `operations` ведёт отправитель:
    /// итог у сторон один.
    fn receive(&mut self, content: Content<I>) -> Result<Option<Reply>, Stop> {
        let (right, sum, is_final) = match content {
            Content::Prepare {
                binding,
                hold: Hold::Credit(sum),
            } => (binding.intent.fields().recipient.clone(), sum, false),
            Content::Refuse { reason, .. } => return Ok(Some(answer(Answer::Refused(reason)))),
            Content::Apply {
                op_id,
                posting: Posting::Credit(sum),
            } => {
                let operation = self.operations.get(&op_id);
                let binding = operation.and_then(|operation| operation.binding.as_ref());
                let intent = binding.ok_or(Stop::Contradiction)?.intent.fields();
                (intent.recipient.clone(), sum, true)
            }
            Content::Apply { posting, .. } => {
                return Ok(Some(answer(Answer::Applied(posting.outcome()))));
            }
            _ => return Err(Stop::Contradiction),
        };
        let account = self.account(&right);
        let balances = &mut account.balances;
        if !is_final {
            balances.pending_credit = balances.pending_credit.checked_add(sum)?;
            return Ok(Some(answer(Answer::Prepared)));
        }
        balances.pending_credit = balances.pending_credit.checked_sub(sum)?;
        balances.free = balances.free.checked_add(sum)?;
        account.exists = true;
        Ok(Some(answer(Answer::Applied(Outcome::Commit))))
    }

    /// Первая запись участника по X: подготовка или отказ.
    fn record(&mut self, binding: Binding<I>, phase: Phase) -> Result<(), Stop> {
        let op_id = binding.op_id.clone();
        let operation = Operation {
            binding: Some(binding),
            phase,
        };
        once(&mut self.operations, op_id, operation)
    }

    fn post(&mut self, op_id: I::Op, posting: Posting) -> Result<(), Stop> {
        let operation = self.operations.get(&op_id);
        let binding = operation.and_then(|o| o.binding.clone());
        let phase = operation.map(|o| o.phase.clone());
        // Право этой стороны X: списание и возврат — у отправителя, зачисление и отмена — у получателя.
        let right = binding.as_ref().map(|binding| {
            let intent = binding.intent.fields();
            match posting {
                Posting::Debit { .. } | Posting::Return(_) => intent.source.clone(),
                Posting::Credit(_) | Posting::Cancel(_) | Posting::Nothing => {
                    intent.recipient.clone()
                }
            }
        });
        // Без привязки права нет, и подходит только `Nothing`: эти нули никуда не пишут.
        let mut balances = right
            .as_ref()
            .map_or_else(|| self.zeros(), |right| self.balances(right));
        // Проводка обязана снимать ровно то, что связала эта X, иначе она взяла бы чужой резерв.
        match (posting, phase.as_ref()) {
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
        if let Some(right) = right.filter(|_| posting != Posting::Nothing) {
            let account = self.account(&right);
            account.balances = balances;
            account.exists |= matches!(posting, Posting::Credit(_));
        }
        let phase = Phase::Applied(posting.outcome());
        self.operations.insert(op_id, Operation { binding, phase });
        Ok(())
    }
}

/// Область `replay_key` — право-отправитель из намерения.
fn replay_key<I: Ids>(binding: &Binding<I>) -> (I::Right, I::ReplayKey) {
    let intent = binding.intent.fields();
    (intent.source.clone(), intent.replay_key.clone())
}

impl<I: Ids> Decider<I> {
    fn apply(&mut self, content: Content<I>) -> Result<Option<Reply>, Stop> {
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
                // У местной X учётом служит сама подготовка или отказ.
                if self.bindings.get(&op_id).is_some_and(is_local) {
                    return Err(Stop::Contradiction);
                }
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
        key: RequestKey<I>,
        action: Action<I>,
        reply: Reply,
    ) -> Result<Option<Reply>, Stop> {
        if self.saved(&key).is_some() {
            return Err(Stop::Contradiction);
        }
        self.requests.push((key, Saved { action, reply }));
        Ok(Some(reply))
    }
}
