//! A17.1, UX-04. The workspace uses the real mock auction and ledger.
//! The estimates below are read-only. Quoted terms freeze at the wallet prompt.
use super::*;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum Scene {
    Bridge,
    Dunes,
    Orbit,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum Objection {
    Difference,
    Artifacts,
    Missing,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum Milestone {
    Review,
    Recovery,
    Finish,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Brief {
    pub title: String,
    pub scene: Scene,
    pub blender: String,
    pub first: u32,
    pub count: u32,
    pub resolution: u32,
    pub vram: u32,
    pub deadline: u32,
    /// Customer ceiling in millionths of a mock ORV.
    pub budget: u64,
    /// Extra room above the provision for the first attempt, inside budget.
    pub risk: u64,
    pub outage: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Offer {
    pub brief: Brief,
    pub draft: Draft,
    pub terms: Terms,
    pub estimate: u64,
    pub seconds: u32,
    pub nodes: u32,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct Render {
    pub ticket: String,
    pub offer: Box<Offer>,
}

impl Brief {
    pub fn validate(&self) -> Checked<()> {
        if !(1..=10_000).contains(&self.count)
            || !(1..=1_000_000).contains(&self.first)
            || self.first + self.count - 1 > 1_000_000
            || !matches!(self.blender.as_str(), "4.2" | "4.3" | "4.5")
            || !(1..=512).contains(&self.vram)
            || !(1..=86400).contains(&self.deadline)
            || !matches!(self.resolution, 720 | 1080 | 2160 | 4320)
            || self.title.trim().is_empty()
            || self.title.chars().count() > 64
            || self.title.chars().any(char::is_control)
        {
            return Err("Проверьте проект, диапазон до 10 000 кадров, память и срок.");
        }
        if self.budget > 1_000_000 * UNIT || self.risk >= self.budget {
            return Err("Бюджет должен превышать запас на повторные попытки.");
        }
        Ok(())
    }

    pub fn trial(&self) -> String {
        format!(
            "{:?}-{}-{}-{}-{}",
            self.scene, self.blender, self.first, self.resolution, self.vram
        )
    }

    fn draft(&self, limit: u64, terms: Terms) -> Draft {
        Draft {
            title: self.title.clone(),
            customer: 1,
            count: self.count,
            resolution: self.resolution,
            vram: self.vram,
            limit,
            budget: (limit + terms.overhead()) * u64::from(self.count) + self.risk,
            deadline: self.deadline,
            lease: 12 * self.resolution.div_ceil(1080),
            review_pct: 100,
        }
    }
}

impl Experiment {
    /// Select a price band from the current supply. Busy compatible nodes can
    /// participate later. Timing assumes waves, no further failures or demand.
    pub fn estimate(&self, b: Brief) -> Checked<[Offer; 3]> {
        b.validate()?;
        if self.admission.is_some() {
            return Err(
                "Сейчас идёт опыт допуска. Для рендера откройте обычный запуск в Simulator.",
            );
        }
        let t = self
            .plan
            .market
            .as_ref()
            .map_or_else(|| Market::demo().terms, |m| m.terms);
        let max = (b.budget - b.risk) / u64::from(b.count);
        let cap = max.saturating_sub(t.overhead()).min(10 * UNIT);
        if cap == 0 {
            return Err(
                "Бюджет не покрывает проверки и работу. Увеличьте его или уменьшите запас.",
            );
        }
        let mut supply: Vec<_> = self
            .quotes(&b.draft(cap.min(UNIT), t), &t)
            .into_iter()
            .filter(|bid| {
                matches!(bid.reason, None | Some(Reason::Busy))
                    || (cap > UNIT
                        && bid.reason == Some(Reason::Price)
                        && bid.ok >= 10
                        && bid.rate <= cap)
            })
            .collect();
        supply.sort_by_key(|q| q.rate);
        if supply.is_empty() {
            return Err(
                "Нет подходящих GPU. Увеличьте бюджет, уменьшите требования к памяти или проверьте ставки в Operator.",
            );
        }
        let make = |step: usize, strategy| -> Checked<Offer> {
            let ceiling = supply[(supply.len() * step).div_ceil(4) - 1].rate;
            let terms = Terms { strategy, ..t };
            let draft = b.draft(ceiling, terms);
            self.validate_order(&draft, Some(terms))?;
            let mut chosen: Vec<_> = self
                .quotes(&draft, &terms)
                .into_iter()
                .filter(|bid| matches!(bid.reason, None | Some(Reason::Busy)))
                .collect();
            if chosen.is_empty() {
                return Err("Нет предложений для выбранного бюджета.");
            }
            chosen.sort_by(|a, b| a.compare(b, strategy));
            let nodes = chosen.len() as u32;
            let used = b.count.min(nodes);
            let wave = chosen
                .iter()
                .take(used as usize)
                .map(|q| q.seconds)
                .max()
                .unwrap()
                + 6;
            let seconds = b.count.div_ceil(used).saturating_mul(wave);
            let rates: u64 = chosen.iter().take(used as usize).map(|q| q.rate).sum();
            let estimate = rates * u64::from(b.count) / u64::from(used)
                + (terms.fee + terms.check) * u64::from(b.count);
            Ok(Offer {
                brief: b.clone(),
                draft,
                terms,
                estimate,
                seconds,
                nodes,
            })
        };
        Ok([
            make(1, Strategy::Price)?,
            make(3, Strategy::Value)?,
            make(4, Strategy::Adaptive)?,
        ])
    }

    pub(super) fn place_render(&mut self, offer: Box<Offer>, ticket: String) -> Checked<()> {
        let b = &offer.brief;
        b.validate()?;
        self.validate_order(&offer.draft, Some(offer.terms))?;
        if ticket.is_empty()
            || ticket.len() > 96
            || self
                .orders
                .iter()
                .any(|o| o.render.as_ref().is_some_and(|r| r.ticket == ticket))
            || b.draft(offer.draft.limit, offer.terms) != offer.draft
            || offer.draft.budget > b.budget
            || offer.draft.budget > self.customers[0].available
            || offer.estimate > offer.draft.budget
            || offer.nodes == 0
        {
            return Err("Проверьте номер операции, условия и доступный остаток.");
        }
        let id = self.push_job(offer.draft.clone(), Some(offer.terms));
        self.orders[id as usize - 1].render = Some(Render { ticket, offer });
        self.log(Change::Created, id, 0, 0, 0, 0);
        self.fund(id)
    }

    /// Prefer an independent example for objections in the outage scenario.
    /// The sole open case must still be visible, including a one-frame job.
    pub fn render_review(&self, o: &Order) -> Option<&Case> {
        let first = o.render.as_ref().map_or(1, |r| r.offer.brief.first);
        let mut fallback = None;
        for c in self
            .cases
            .iter()
            .rev()
            .take_while(|c| self.time - c.time <= 12)
        {
            if c.job != o.id || c.resolved.is_some() || c.disputed || c.due <= self.time {
                continue;
            }
            if first + c.frame - 1 != 37 {
                return Some(c);
            }
            fallback.get_or_insert(c);
        }
        fallback
    }

    pub(super) fn milestone(&mut self, job: u32, stop: Milestone) -> Checked<()> {
        let j = job.wrapping_sub(1) as usize;
        let order = self
            .orders
            .get(j)
            .filter(|o| o.render.is_some() && o.state == Stage::Active)
            .ok_or("Выберите активный заказ Render Workspace.")?;
        let number = 38u32.checked_sub(order.render.as_ref().unwrap().offer.brief.first);
        if stop == Milestone::Recovery
            && !matches!(number,Some(n) if n>0 && n<=order.draft.count && order.render.as_ref().unwrap().offer.brief.outage)
        {
            return Err("В этом заказе нет учебного сбоя кадра 37.");
        }
        // Bound the synchronous demo step, even with no compatible GPU.
        for _ in 0..600 {
            let o = &self.orders[j];
            if o.state != Stage::Active {
                break;
            }
            match stop {
                Milestone::Review if self.render_review(o).is_some() => break,
                Milestone::Recovery if o.frames[number.unwrap() as usize - 1].attempt > 1 => break,
                _ => self.advance(1)?,
            }
        }
        Ok(())
    }
}
