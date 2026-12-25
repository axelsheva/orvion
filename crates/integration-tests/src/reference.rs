//! Независимый последовательный эталон: docs/d3/a10-ledger.md#reference. Состав корня: docs/d2/records.md#root.
//! Суммы он считает сам: намерение берёт из входа, комиссию и базу из привязки, но только из пар входа.
//! Числа подготовки и проводок не читает.

use std::collections::{BTreeMap, BTreeSet};

use ledger::record::{Balances, Basis, Binding, Content, Posting, Record};
use types::{Amount, Intent, Label, MAX, OpId, Reason};

/// Вход эталона. Остальные остатки в начале нулевые.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Start {
    pub free: BTreeMap<Label, Amount>,
    /// Намерения по X такие, какими их подали: из них деньги, стороны и `replay_key`.
    pub intents: BTreeMap<OpId, Intent>,
    /// Пары «комиссия, база», которые вход предлагает для X: строка `op` и строки `request`
    /// с той же суммой. Другая сумма — другое намерение: docs/d4/a19-verification.md#request-rule.
    pub fees: BTreeMap<OpId, Vec<(Amount, Amount)>>,
    /// Права, которые не принимают зачисления.
    pub no_credit: BTreeSet<Label>,
}

/// Расход ключей платежа: `(source, replay_key)` и X с COMMIT.
pub type Spent = BTreeMap<(Label, Label), OpId>;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Expected {
    pub balances: BTreeMap<Label, Balances>,
    pub spent: Spent,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Error {
    /// Итог без открытой привязки: привязки нет или итог X уже проведён.
    Unbound(OpId),
    /// Запись называет X, намерения которой нет во входе.
    NoIntent(OpId),
    /// Комиссии и базы записи нет среди пар входа или комиссия выше `fee_limit`.
    Fee(OpId),
    /// У X одно право на обеих сторонах: docs/d3/a10-ledger.md#same-right.
    SameRight(OpId),
    /// Отказ по X, о которой участник уже писал: docs/d3/a10-ledger.md#participant.
    Repeat(OpId),
    /// У отправителя не хватает денег.
    Funds(OpId),
    /// Зачисление превышает предел получателя.
    Limit(OpId),
    /// Условие записанного отказа не выполнялось. `due` — причина, которую даёт позиция.
    Refusal { op_id: OpId, due: Option<Reason> },
    /// На проверку отказа дали другую запись.
    NotRefusal,
}

/// Ключ пары корня. В P0 `owner` и `account` — метка участника.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Key {
    Balance {
        owner: Label,
        account: Label,
        name: &'static str,
    },
    Burned {
        owner: Label,
    },
    Spent {
        owner: Label,
        source: Label,
        replay_key: Label,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Value {
    Units(u64),
    Op(OpId),
}

/// Набор пар «ключ, значение»: порядок на сравнение не влияет.
pub type Root = BTreeMap<Key, Value>;

impl Expected {
    /// Сумма остатков всех участников. Она бывает больше MAX, поэтому тип шире суммы.
    pub fn total(&self) -> u64 {
        self.balances
            .values()
            .map(|b| b.free.units() + b.reserved.units() + b.accrued_fee.units())
            .sum()
    }

    fn new(start: &Start) -> Self {
        let balances = start
            .free
            .iter()
            .map(|(who, &free)| (who.clone(), Balances { free, ..zero(free) }))
            .collect();
        Self {
            balances,
            spent: Spent::new(),
        }
    }

    /// Право без записей имеет нулевой остаток: docs/d3/a10-ledger.md#limits.
    fn of(&mut self, who: &Label, like: Amount) -> &mut Balances {
        self.balances
            .entry(who.clone())
            .or_insert_with(|| zero(like))
    }

    /// Связать долю участника в X: у отправителя m + f из свободного, у получателя ожидаемое зачисление m.
    fn hold(&mut self, who: &Label, binding: &Binding) -> Result<(), Error> {
        let intent = binding.intent.fields();
        let m = intent.amount;
        let balances = self.of(who, m);
        if *who == intent.source {
            let funds = |_| Error::Funds(binding.op_id.clone());
            let total = m.checked_add(binding.fee).map_err(funds)?;
            balances.free = balances.free.checked_sub(total).map_err(funds)?;
            balances.reserved = balances.reserved.checked_add(total).map_err(funds)?;
        } else {
            let limit = |_| Error::Limit(binding.op_id.clone());
            if occupied(balances) + m.units() > MAX {
                return Err(Error::Limit(binding.op_id.clone()));
            }
            balances.pending_credit = balances.pending_credit.checked_add(m).map_err(limit)?;
        }
        Ok(())
    }

    /// Применить итог X к связанной доле участника.
    fn close(&mut self, who: &Label, binding: &Binding, commit: bool) -> Result<(), Error> {
        let intent = binding.intent.fields();
        let m = intent.amount;
        let fee = binding.fee;
        // Сюда попадает только доля после `hold`, поэтому ошибка значит неверную комиссию привязки.
        let broken = |_| Error::Funds(binding.op_id.clone());
        let balances = self.of(who, m);
        if *who == intent.source {
            let total = m.checked_add(fee).map_err(broken)?;
            balances.reserved = balances.reserved.checked_sub(total).map_err(broken)?;
            if !commit {
                balances.free = balances.free.checked_add(total).map_err(broken)?;
                return Ok(());
            }
            // docs/d3/a10-ledger.md#fee: сжигают половину базы с округлением вниз.
            let burned = Amount::new(m.profile(), binding.fee_base.units() / 2)
                .expect("половина суммы не больше MAX");
            let accrued = fee.checked_sub(burned).map_err(broken)?;
            balances.accrued_fee = balances.accrued_fee.checked_add(accrued).map_err(broken)?;
            balances.burned = balances.burned.checked_add(burned).map_err(broken)?;
            let key = (who.clone(), intent.replay_key.clone());
            self.spent.insert(key, binding.op_id.clone());
        } else {
            balances.pending_credit = balances.pending_credit.checked_sub(m).map_err(broken)?;
            if commit {
                balances.free = balances.free.checked_add(m).map_err(broken)?;
            }
        }
        Ok(())
    }
}

/// Привязка записи, сверенная со входом: ошибка роли в намерении или комиссии не должна попасть в ожидаемое.
fn own(start: &Start, binding: &Binding) -> Result<Binding, Error> {
    let intent = start
        .intents
        .get(&binding.op_id)
        .ok_or_else(|| Error::NoIntent(binding.op_id.clone()))?;
    let fields = intent.fields();
    if fields.source == fields.recipient {
        return Err(Error::SameRight(binding.op_id.clone()));
    }
    let pair = (binding.fee, binding.fee_base);
    let offered = start
        .fees
        .get(&binding.op_id)
        .is_some_and(|pairs| pairs.contains(&pair));
    let within = binding
        .fee
        .compare(fields.fee_limit)
        .is_ok_and(|order| order.is_le());
    if !offered || !within {
        return Err(Error::Fee(binding.op_id.clone()));
    }
    Ok(Binding {
        intent: intent.clone(),
        ..binding.clone()
    })
}

fn zero(like: Amount) -> Balances {
    let none = Amount::new(like.profile(), 0).expect("ноль не больше MAX");
    Balances {
        free: none,
        reserved: none,
        pending_credit: none,
        accrued_fee: none,
        burned: none,
    }
}

/// Всё, что занимает предел получателя: docs/d3/a10-ledger.md#limits.
fn occupied(b: &Balances) -> u64 {
    [b.free, b.reserved, b.accrued_fee, b.pending_credit]
        .map(Amount::units)
        .iter()
        .sum()
}

/// Ожидаемое после префикса журнала D: итоги по порядку, COMMIT проводит перевод целиком.
/// Записи других видов, кроме привязки и итога, эталон здесь не читает.
pub fn expected(start: &Start, d: &[Record]) -> Result<Expected, Error> {
    let mut state = Expected::new(start);
    let mut open = BTreeMap::new();
    for record in d {
        match &record.content {
            Content::Bind { binding, .. } => {
                open.insert(&binding.op_id, own(start, binding)?);
            }
            Content::Result { op_id, basis, .. } => {
                let binding = open
                    .remove(op_id)
                    .ok_or_else(|| Error::Unbound(op_id.clone()))?;
                if *basis == Basis::Complete {
                    let intent = binding.intent.fields();
                    let sides = [&intent.source, &intent.recipient];
                    // Сначала обе проверки, потом обе проводки: перевод проходит целиком.
                    for who in sides {
                        state.hold(who, &binding)?;
                    }
                    for who in sides {
                        state.close(who, &binding, true)?;
                    }
                }
            }
            _ => {}
        }
    }
    Ok(state)
}

/// Проверка записи REFUSE на позиции участника: `before` — его журнал перед этой записью.
/// Причина должна быть первой нарушенной строкой docs/d3/a10-ledger.md#limits.
pub fn check_refusal(start: &Start, before: &[Record], refusal: &Record) -> Result<(), Error> {
    let Content::Refuse {
        binding, reason, ..
    } = &refusal.content
    else {
        return Err(Error::NotRefusal);
    };
    let binding = own(start, binding)?;
    let recorded = before.iter().any(|record| match &record.content {
        Content::Prepare { binding: b, .. } | Content::Refuse { binding: b, .. } => {
            b.op_id == binding.op_id
        }
        Content::Apply { op_id, .. } => *op_id == binding.op_id,
        _ => false,
    });
    if recorded {
        return Err(Error::Repeat(binding.op_id));
    }
    let who = &refusal.owner;
    let mut state = Expected::new(start);
    // Подготовленные и ещё не применённые X.
    let mut held = BTreeMap::new();
    for record in before {
        match &record.content {
            Content::Prepare { binding, .. } => {
                let own = own(start, binding)?;
                state.hold(who, &own)?;
                held.insert(&binding.op_id, own);
            }
            Content::Apply { op_id, posting } => {
                // Без подготовки проводки нет: docs/d3/a10-ledger.md#participant.
                if let Some(binding) = held.remove(op_id) {
                    let commit = matches!(posting, Posting::Debit { .. } | Posting::Credit(_));
                    state.close(who, &binding, commit)?;
                }
            }
            _ => {}
        }
    }

    let intent = binding.intent.fields();
    let m = intent.amount.units();
    let balances = *state.of(who, intent.amount);
    let due = if *who == intent.source {
        let key = (who.clone(), intent.replay_key.clone());
        // Своих записей по X здесь нет, поэтому расход и связанное принадлежат другим X.
        let taken = state.spent.contains_key(&key)
            || held.values().any(|other| {
                let other = other.intent.fields();
                other.source == *who && other.replay_key == intent.replay_key
            });
        let need = m + binding.fee.units();
        let free = balances.free.units();
        if taken {
            Some(Reason::Replay)
        } else if need <= free {
            None
        } else if need <= free + balances.reserved.units() {
            Some(Reason::Conflict)
        } else {
            Some(Reason::Insufficient)
        }
    } else if start.no_credit.contains(who) {
        Some(Reason::Recipient)
    } else if occupied(&balances) + m > MAX {
        Some(Reason::Limit)
    } else {
        None
    };
    if due == Some(*reason) {
        Ok(())
    } else {
        Err(Error::Refusal {
            op_id: binding.op_id.clone(),
            due,
        })
    }
}

/// Корень участника из остатков и расхода ключей. `pending_credit` в него не входит.
pub fn root(owner: &Label, balances: &Balances, spent: &Spent) -> Root {
    // Заказа и залога в P0 нет, но ноль записывают явно.
    let mut root: Root = [
        ("free", balances.free.units()),
        ("reserved", balances.reserved.units()),
        ("order_reserved", 0),
        ("pledged", 0),
        ("accrued_fee", balances.accrued_fee.units()),
    ]
    .into_iter()
    .map(|(name, units)| {
        let key = Key::Balance {
            owner: owner.clone(),
            account: owner.clone(),
            name,
        };
        (key, Value::Units(units))
    })
    .collect();
    let burned = Key::Burned {
        owner: owner.clone(),
    };
    root.insert(burned, Value::Units(balances.burned.units()));
    for ((source, replay_key), op_id) in spent {
        if source == owner {
            let key = Key::Spent {
                owner: owner.clone(),
                source: source.clone(),
                replay_key: replay_key.clone(),
            };
            root.insert(key, Value::Op(op_id.clone()));
        }
    }
    root
}

#[cfg(test)]
mod tests;
