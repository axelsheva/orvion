//! JOB-03/04, UNIT-02, T15 (requests). Local sign-off and test prices only.
//! The same sequenced inputs drive every view and every replay.
mod fixture;
mod order;
mod view;

use super::{Checked, MAX_ORDERS, UNIT};
pub use fixture::*;
pub use order::*;
use serde::{Deserialize, Serialize};

pub const COUNT: u32 = 10;
pub const STALE: &str = "Условия инференса изменились. Проверьте запуск и пересчитайте резерв.";
const LIMIT: &str = "Достигнут предел заказов инференса. Создайте новый запуск Simulator.";
const NO_FUNDS: &str = "Недостаточно средств для резерва инференса.";
const CLOSED: &str = "Профиль A закрыт проверкой серии. Создайте новый запуск Simulator.";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Model {
    Lyra,
    Orion,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Sample {
    Brief,
    Report,
    Broken,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Mode {
    Public,
    Encrypted,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Choice {
    pub sample: Sample,
    pub mode: Mode,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Consent {
    pub choice: Choice,
    pub skip_trial: bool,
    pub confirmed: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
pub enum Terms {
    Launch { model: Model, seed: u32 },
    Close { order: u32 },
    Collect { order: u32, unit: u32, attempt: u32 },
}
impl Terms {
    pub fn passport(self) -> Option<Passport> {
        if let Terms::Launch { model, seed } = self {
            Some(Passport { model, seed })
        } else {
            None
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Price {
    pub work: u64,
    pub check: u64,
    pub dispute: u64,
    pub fee: u64,
}
impl Price {
    pub fn new(model: Model) -> Self {
        let work = match model {
            Model::Lyra => 80,
            Model::Orion => 130,
        };
        Self {
            work: work * UNIT / 100,
            check: 9 * UNIT / 100,
            dispute: 9 * UNIT / 100,
            fee: 2 * UNIT / 100,
        }
    }
    pub fn share(self) -> u64 {
        self.work + self.check + self.dispute + self.fee
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Quote {
    pub terms: Terms,
    pub order: u32,
    pub epoch: u32,
    pub price: Price,
    pub amount: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
// Empty struct variants reject additional fields in the tagged wire representation.
pub enum Event {
    Batch {},
    Submit {},
    Publish {},
    Verify {},
    Resolve {},
    Retry {},
    Wait {},
    Pay {},
    Configure { fault: Fault },
    Expire {},
}
impl Event {
    pub fn lab_only(self) -> bool {
        matches!(self, Self::Configure { .. } | Self::Expire {})
    }
}

#[derive(Debug, Clone, Default)]
pub struct Service {
    pub epoch: u32,
    pub orders: Vec<Order>,
    pub series: Option<ProfileCheck>,
    receipts: Vec<(String, Quote)>,
}

impl Service {
    pub fn has_intent(&self, intent: &str) -> bool {
        self.receipts.iter().any(|(t, _)| {
            t.split_once("-inference-")
                .is_some_and(|(_, i)| i == intent)
        })
    }
    pub fn get(&self, id: u32) -> Checked<&Order> {
        self.orders
            .get(id.wrapping_sub(1) as usize)
            .ok_or("Заказ инференса не найден.")
    }

    pub fn quote(&self, terms: Terms) -> Checked<Quote> {
        let (order, price, amount) = match terms {
            Terms::Launch { model, seed } => {
                if self.orders.len() >= MAX_ORDERS {
                    return Err(LIMIT);
                }
                if self.series.is_some_and(|s| s.closed) {
                    return Err(CLOSED);
                }
                Passport { model, seed }.validate()?;
                let price = Price::new(model);
                (
                    self.orders.len() as u32 + 1,
                    price,
                    price.share() * u64::from(COUNT),
                )
            }
            Terms::Close { order } => {
                let o = self.get(order)?;
                if !o.can_close() {
                    return Err("Сейчас закрытие этого заказа недоступно.");
                }
                (order, o.price, 0)
            }
            Terms::Collect {
                order,
                unit,
                attempt,
            } => {
                let o = self.get(order)?;
                let u = o.unit(unit)?;
                let a = u.attempt(attempt)?;
                if !a.accepted() || u.received || a.invalid {
                    return Err("Нет нового принятого ответа для получения.");
                }
                (order, o.price, 0)
            }
        };
        Ok(Quote {
            terms,
            order,
            price,
            amount,
            epoch: self.epoch,
        })
    }

    pub(super) fn approve(
        &mut self,
        quote: Quote,
        consent: Option<Consent>,
        ticket: String,
        wallet: &mut u64,
    ) -> Checked<()> {
        if ticket.is_empty()
            || ticket.len() > 100
            || self.receipts.iter().any(|(t, _)| *t == ticket)
            || self.quote(quote.terms)? != quote
        {
            return Err(STALE);
        }
        if quote.amount > *wallet {
            return Err(NO_FUNDS);
        }
        if quote.terms.passport().is_some() != consent.is_some() {
            return Err("Проверьте условия в Desktop.");
        }
        match quote.terms {
            Terms::Launch { model, seed } => {
                let consent = consent.ok_or(STALE)?;
                if !consent.confirmed
                    || (!consent.skip_trial && consent.choice.sample == Sample::Broken)
                {
                    return Err(
                        "Для резерва требуется успешная проба или отдельное согласие до пробы.",
                    );
                }
                self.orders
                    .push(Order::new(quote.order, Passport { model, seed }, consent));
                *wallet -= quote.amount;
            }
            Terms::Close { order } => self.orders[order as usize - 1].close(wallet),
            Terms::Collect { order, unit, .. } => {
                self.orders[order as usize - 1].units[unit as usize - 1].received = true;
            }
        }
        self.receipts.push((ticket, quote));
        self.epoch += 1;
        Ok(())
    }

    pub(super) fn pulse(
        &mut self,
        epoch: u32,
        id: u32,
        event: Event,
        wallet: &mut u64,
    ) -> Checked<()> {
        if self.epoch != epoch {
            return Err(STALE);
        }
        let o = self
            .orders
            .get_mut(id.wrapping_sub(1) as usize)
            .ok_or(STALE)?;
        o.step(event, wallet)?;
        self.epoch += 1;
        Ok(())
    }
    pub(super) fn check_profile(&mut self, epoch: u32, drift: bool) -> Checked<()> {
        if epoch != self.epoch {
            return Err(STALE);
        }
        if self.series.is_some_and(|s| s.closed) {
            return Err(CLOSED);
        }
        if self.orders.iter().any(|o| !o.finished()) {
            return Err("Сначала завершите открытые заказы инференса.");
        }
        if self.series.is_some() && !drift {
            return Err("Серия без сбоя уже завершена.");
        }
        self.series = Some(ProfileCheck::run(drift));
        self.epoch += 1;
        Ok(())
    }
    pub fn totals(&self) -> Totals {
        let mut t = Totals::default();
        for o in &self.orders {
            t.add(o.totals());
        }
        t
    }
    pub fn audit(&self) -> Checked<()> {
        for (i, o) in self.orders.iter().enumerate() {
            if o.id != i as u32 + 1 {
                return Err(STALE);
            }
            o.audit()?;
        }
        Ok(())
    }
}
