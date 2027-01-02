//! T15 steps 4–6. A separate logical clock per order. All debits, checks,
//! receipts and keeper credits derive from the same replayable inputs.
mod fixture;
mod order;
mod view;

use super::{Checked, MAX_ORDERS, UNIT, sample};
use fixture::{Reader, Reference};
use serde::{Deserialize, Serialize};

pub const RATE: u64 = 12 * UNIT / 100; // test ORV per 256 MiB replica and interval
pub const MAX_INTERVALS: u32 = 60;
pub const HEIGHTS: u32 = 6_000;
pub const PARTS: u16 = 256;
pub const SAMPLE: usize = 30;
pub const FULL_EVERY: u32 = 30;
pub const STALE: &str = "Заказ изменился. Обновите условия хранения.";
const CLOSED: &str = "Срок выдачи закончился.";
const BUSY: &str = "Сначала завершите передачу в Desktop.";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum FileKind {
    Atlas,
    Halo,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
pub enum Terms {
    Place { intervals: u32 },
    Recover { order: u32, replica: u8 },
    Cancel { order: u32 },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Quote {
    pub terms: Terms,
    pub epoch: u32,
    pub order: u32,
    pub amount: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
pub enum EventAction {
    Inspect,
    Full { replica: u8 },
    Accept,
    Dispute,
    Collect,
    Read,
    Remove,
    Corrupt,
    Hit,
    Miss,
}

impl EventAction {
    pub fn fault(self) -> bool {
        matches!(self, Self::Remove | Self::Corrupt | Self::Hit | Self::Miss)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Phase {
    Active,
    Checked,
    Disputed,
    Closed,
}

#[derive(Debug, Clone, Copy, Serialize)]
pub struct Full {
    pub interval: u32,
    pub valid: bool,
    pub recovery: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Replica {
    pub operator: &'static str,
    pub removed: bool,
    pub corrupt: bool,
    pub missing: Vec<u16>,
    pub last_full: Option<Full>,
}

impl Replica {
    fn new(operator: &'static str) -> Self {
        Self {
            operator,
            removed: false,
            corrupt: false,
            missing: vec![],
            last_full: None,
        }
    }

    fn has(&self, part: u16) -> bool {
        !self.removed && !self.missing.contains(&part)
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct Inspection {
    pub interval: u32,
    pub height: u32,
    pub number: u32,
    pub selected: Vec<u16>,
    pub correct: [u32; 2],
    pub full: [Option<bool>; 2],
    pub paid: Option<[u64; 2]>,
    pub disputed: bool,
}

impl Inspection {
    fn due(&self) -> [u64; 2] {
        std::array::from_fn(|i| {
            if self.correct[i] as usize == SAMPLE && self.full[i] != Some(false) {
                RATE
            } else {
                0
            }
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Outcome {
    Reading,
    Accepted,
    Incomplete,
    WrongRoot,
    WrongOriginal,
    Expired,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Attempt {
    pub number: u32,
    pub interval: u32,
    pub replica: u8,
    pub parts: u16,
    pub outcome: Outcome,
    pub root_match: Option<bool>,
    pub original_match: Option<bool>,
}

#[derive(Debug, Clone)]
pub struct FileOrder {
    pub id: u32,
    pub file: FileKind,
    pub intervals: u32,
    pub interval: u32,
    pub phase: Phase,
    pub cancelled: bool,
    pub replicas: [Replica; 2],
    pub checks: Vec<Inspection>,
    pub attempts: Vec<Attempt>,
    pub funded: u64,
    pub returned: u64,
    seed: u32,
    reference: &'static Reference,
    reader: Option<Reader>,
    local_bands: Vec<[u8; 4]>,
}

#[derive(Debug, Clone, Default, Copy, Serialize)]
pub struct Totals {
    pub funded: u64,
    pub held: u64,
    pub paid: u64,
    pub returned: u64,
}

#[derive(Debug, Clone, Default)]
pub struct Vault {
    pub epoch: u32,
    pub orders: Vec<FileOrder>,
    receipts: Vec<(String, Quote)>,
}

impl Vault {
    fn get(&self, id: u32) -> Checked<&FileOrder> {
        self.orders
            .get(id.wrapping_sub(1) as usize)
            .ok_or("Заказ хранения не найден.")
    }

    pub fn quote(&self, terms: Terms) -> Checked<Quote> {
        let (order, amount) = match terms {
            Terms::Place { intervals } => {
                if self.orders.len() >= MAX_ORDERS {
                    return Err("Достигнут предел заказов. Начните новый запуск.");
                }
                if !(1..=MAX_INTERVALS).contains(&intervals) {
                    return Err("Выберите от 1 до 60 интервалов.");
                }
                (
                    self.orders.len() as u32 + 1,
                    2 * RATE * u64::from(intervals),
                )
            }
            Terms::Cancel { order } => {
                let o = self.get(order)?;
                if o.cancelled || o.phase == Phase::Closed || o.phase == Phase::Disputed {
                    return Err("Заказ уже завершается или закрыт.");
                }
                (order, 0)
            }
            Terms::Recover { order, replica } => {
                let o = self.get(order)?;
                if o.phase == Phase::Closed {
                    return Err(CLOSED);
                }
                if o.reader.is_some() {
                    return Err(BUSY);
                }
                if o.replicas[index(replica)?].removed {
                    return Err("Реплика недоступна. Выберите другого хранителя.");
                }
                (order, 0)
            }
        };
        Ok(Quote {
            terms,
            epoch: self.epoch,
            order,
            amount,
        })
    }

    pub(super) fn approve(
        &mut self,
        quote: Quote,
        file: Option<FileKind>,
        ticket: String,
        seed: u32,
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
            return Err("Недостаточно средств для резерва хранения.");
        }
        if file.is_some() != matches!(quote.terms, Terms::Place { .. }) {
            return Err("Проверьте выбор тестового файла в Desktop.");
        }
        match quote.terms {
            Terms::Place { intervals } => {
                let file = file.unwrap();
                let reference = Reference::before_placement(file);
                self.orders.push(FileOrder {
                    id: quote.order,
                    file,
                    intervals,
                    interval: 1,
                    phase: Phase::Active,
                    cancelled: false,
                    replicas: [Replica::new("Nord 04"), Replica::new("Vega 12")],
                    checks: vec![],
                    attempts: vec![],
                    funded: quote.amount,
                    returned: 0,
                    seed: sample(seed, quote.order),
                    reference,
                    reader: None,
                    local_bands: vec![],
                });
                *wallet -= quote.amount;
            }
            Terms::Cancel { order } => self.orders[order as usize - 1].cancelled = true,
            Terms::Recover { order, replica } => self.orders[order as usize - 1].begin(replica),
        }
        self.receipts.push((ticket, quote));
        self.epoch += 1;
        Ok(())
    }

    pub(super) fn pulse(&mut self, id: u32, event: EventAction, wallet: &mut u64) -> Checked<()> {
        let o = self
            .orders
            .get_mut(id.wrapping_sub(1) as usize)
            .ok_or("Заказ хранения не найден.")?;
        o.step(event, wallet)?;
        self.epoch += 1;
        Ok(())
    }

    pub fn totals(&self) -> Totals {
        let mut total = Totals::default();
        for o in &self.orders {
            total.funded += o.funded;
            total.paid += o.earnings().iter().sum::<u64>();
            total.returned += o.returned;
        }
        total.held = total.funded - total.paid - total.returned;
        total
    }

    pub(super) fn audit(&self) -> Checked<()> {
        for o in &self.orders {
            o.audit()?;
        }
        Ok(())
    }
}

fn index(replica: u8) -> Checked<usize> {
    match replica {
        1 | 2 => Ok(replica as usize - 1),
        _ => Err("Выберите реплику 1 или 2."),
    }
}
