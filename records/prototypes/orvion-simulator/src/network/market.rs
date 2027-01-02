//! Scheduling and snapshots. Only the requested historical auction is materialized.
use super::*;

impl Order {
    // Retries have individual exclusions and prices. All untouched frames have the same terms.
    fn candidates(&self) -> impl Iterator<Item = &Frame> {
        self.queue
            .iter()
            .enumerate()
            .take_while(|(pos, _)| {
                *pos == 0 || self.frames[self.queue[*pos - 1] as usize - 1].attempt != 0
            })
            .map(|(_, &id)| &self.frames[id as usize - 1])
    }
}

impl Experiment {
    pub(super) fn prepare_market(&mut self) {
        let Some(m) = self.plan.market.as_ref() else {
            return;
        };
        let count = self.plan.nodes as usize;
        let share = |pct: u32| (count * pct as usize + 50) / 100;
        let mut ranks: Vec<usize> = (0..count).collect();
        let seed = self.plan.seed;
        ranks.sort_by_key(|&i| sample(seed ^ 40, i as u32));
        for (r, &i) in ranks.iter().enumerate() {
            let n = &mut self.nodes[i];
            if let Some(pct) = m.high {
                let tier = usize::from(r < share(pct)) * 2 + (sample(seed ^ 2, n.id) % 2) as usize;
                n.machine = equipment(&self.plan, n.id, Kind::Compute, tier);
            }
        }
        ranks.sort_by_key(|&i| sample(seed ^ 41, i as u32));
        for (r, &i) in ranks.iter().enumerate() {
            if r >= share(m.novices) {
                let n = &mut self.nodes[i];
                let x = sample(seed ^ 51, n.id);
                n.history.ok = match x % 3 {
                    0 => 10 + x % 90,
                    1 => 100 + x % 900,
                    _ => 1000 + x % 3000,
                };
                n.history.failures = n.history.ok * (sample(seed ^ 52, n.id) % 5) / 100;
            }
        }
        ranks.sort_by_key(|&i| sample(seed ^ 42, i as u32));
        for (r, &i) in ranks.iter().enumerate() {
            let n = &mut self.nodes[i];
            if r < share(m.invalid) {
                n.machine.profile = Profile::Invalid;
            } else if r < share(m.invalid) + share(m.unstable) {
                n.machine.profile = Profile::Unstable;
                n.history.failures = n.history.ok / 2;
            }
        }
        self.sync_nodes();
    }

    pub fn quotes(&self, d: &Draft, t: &Terms) -> Vec<Bid> {
        let lot = Lot {
            prior: self.trust.prior,
            opening: true,
            seed: self.plan.seed,
            job: self.orders.len() as u32 + 1,
            draft: d,
            terms: *t,
            ceiling: d.limit,
            excluded: &[],
            novice_blocked: false,
            novice_full: false,
            last: 0,
            classic: false,
        };
        self.collect_bids(&lot)
    }

    fn collect_bids(&self, lot: &Lot) -> Vec<Bid> {
        self.nodes
            .iter()
            .filter(|n| n.machine.kind == Kind::Compute)
            .map(|n| n.bid(lot))
            .collect()
    }

    fn inspect(&self, j: usize, frame: u32, assigned: Option<u32>) -> Auction {
        let order = &self.orders[j];
        let f = &order.frames[frame as usize - 1];
        let lot = Lot::new(self.plan.seed, order, f);
        let bids = self.collect_bids(&lot);
        Auction {
            job: order.id,
            frame,
            attempt: f.attempt + 1,
            time: self.time,
            terms: lot.terms,
            ceiling: f.ceiling,
            winner: assigned,
            classic: lot.classic,
            bids,
        }
    }

    // Only replay of a specific frame asks for this snapshot. A later bid edit
    // must not appear in the auction of a closed order, even without a lease.
    pub(super) fn observe_unassigned(&mut self, j: usize) {
        if let Some((job, frame, 0)) = self.watch
            && self.orders[j].id == job
            && self.orders[j]
                .frames
                .get(frame.wrapping_sub(1) as usize)
                .is_some_and(|f| f.attempt == 0 && f.state == Status::Waiting)
        {
            let mut snapshot = self.inspect(j, frame, None);
            snapshot.attempt = 0;
            self.auction = Some(snapshot);
        }
    }

    // Record the first blocked frame per order, computed only for live snapshots.
    // A busy GPU can become free. A lost novice slot stays lost for this order.
    pub fn has_gap(&self, job: u32) -> bool {
        self.offer_gaps().iter().any(|gap| gap.job == job)
    }

    pub(super) fn offer_gaps(&self) -> Vec<OfferGap> {
        self.orders
            .iter()
            .filter_map(|o| {
                o.candidates().find_map(|f| {
                    let lot = Lot::new(self.plan.seed, o, f);
                    let capable = self.nodes.iter().any(|n| {
                        if n.machine.kind != Kind::Compute
                            || (!lot.classic
                                && n.history.novice()
                                && o.novice_losses >= o.novice_slots())
                        {
                            return false;
                        }
                        matches!(n.bid(&lot).reason, None | Some(Reason::Busy))
                    });
                    (!capable).then_some(OfferGap {
                        job: o.id,
                        frame: f.number,
                    })
                })
            })
            .collect()
    }

    // Orders take turns. A retry that nobody can serve must not block new frames.
    pub(super) fn assign_market(&mut self) {
        let count = self.orders.len();
        if !self.orders.iter().any(|o| !o.queue.is_empty()) {
            return;
        }
        // Batch orders have identical resource requirements. Check them once per node
        // at this instant, even if hundreds of orders have no compatible GPU.
        let common = self.batch.then(|| &self.orders[0].draft);
        let mut idle: Vec<_> = self
            .nodes
            .iter()
            .enumerate()
            .filter_map(|(i, n)| {
                if let Some(d) = common {
                    return n
                        .rejection(d, d.limit, &[], false, false)
                        .is_none()
                        .then_some(i);
                }
                (n.machine.kind == Kind::Compute
                    && n.online
                    && !n.reviewing
                    && !n.history.restricted
                    && n.active.is_none())
                .then_some(i)
            })
            .collect();
        // Retry queues can contain many frames a novice may no longer take.
        // Avoid a scan of the entire idle fleet per such frame when no veteran is free.
        let mut veterans = idle
            .iter()
            .filter(|&&i| !self.nodes[i].history.novice())
            .count();
        let floor = idle
            .iter()
            .map(|&i| self.nodes[i].machine.rate)
            .min()
            .unwrap_or(0);
        while !idle.is_empty() {
            let mut issued = false;
            for step in 0..count {
                let j = (self.next_job + step) % count;
                let o = &self.orders[j];
                if o.queue.is_empty() || o.draft.limit < floor || (veterans == 0 && o.novice_full())
                {
                    continue;
                }
                let found = o.candidates().enumerate().find_map(|(pos, f)| {
                    if f.ceiling < floor || (veterans == 0 && f.novice_failed) {
                        return None;
                    }
                    let lot = Lot::new(self.plan.seed, o, f);
                    idle.iter()
                        .enumerate()
                        .filter_map(|(idx, &i)| {
                            let b = self.nodes[i].bid(&lot);
                            if self.batch && self.track && b.reason.is_none() {
                                self.nodes[i].access.eligible += 1;
                            }
                            b.reason.is_none().then_some((idx, b))
                        })
                        .min_by(|a, b| a.1.compare(&b.1, lot.terms.strategy))
                        .map(|(idx, _)| (pos, idx))
                });
                if let Some((pos, idx)) = found {
                    if pos > 0 {
                        let q = &mut self.orders[j].queue;
                        let id = q.remove(pos).expect("queued");
                        q.push_front(id);
                    }
                    let i = idle.swap_remove(idx);
                    veterans -= usize::from(!self.nodes[i].history.novice());
                    self.issue(i, j);
                    issued = true;
                    break;
                }
            }
            if !issued {
                break;
            }
        }
    }

    pub(super) fn issue(&mut self, i: usize, j: usize) {
        self.next_job = (j + 1) % self.orders.len();
        let o = &self.orders[j];
        let frame = o.queue[0];
        if self.track && !self.batch && o.terms.is_some() {
            self.observe_bids(i, j, frame);
        }
        let node = &self.nodes[i];
        let m = &node.machine;
        let o = &self.orders[j];
        if let Some((job, id, attempt)) = self.watch
            && o.id == job
            && frame == id
            && (attempt == 0 || attempt == o.frames[id as usize - 1].attempt + 1)
        {
            self.auction = Some(self.inspect(j, id, Some(node.id)));
        }
        let duration = node.duration(&o.draft);
        let o = &mut self.orders[j];
        o.queue.pop_front();
        let f = &mut o.frames[frame as usize - 1];
        f.state = Status::Leased;
        f.attempt += 1;
        f.node = node.id;
        f.rate = m.rate;
        o.leased += 1;
        let novice = o.terms.is_some() && node.history.novice();
        o.novices += u32::from(novice);
        let lease = Lease {
            job: o.id,
            frame,
            attempt: f.attempt,
            rate: m.rate,
            invalid: m.profile == Profile::Invalid,
            start: self.time,
            due: self.time + duration,
            expires: self.time + o.draft.lease,
            sample_pct: if o.terms.is_some() {
                o.draft.review_pct.max(node.history.sample_pct())
            } else {
                o.draft.review_pct
            },
            novice,
        };
        let interrupted = f.attempt == 1
            && o.render
                .as_ref()
                .is_some_and(|r| r.offer.brief.outage && r.offer.brief.first + frame - 1 == 37);
        self.nodes[i].active = Some(lease);
        self.log(
            Change::Lease,
            lease.job,
            frame,
            i as u32 + 1,
            lease.attempt,
            lease.rate,
        );
        if interrupted {
            let node = &mut self.nodes[i];
            node.online = false;
            node.outage_until = lease.expires + 2;
            self.log(
                Change::Offline,
                lease.job,
                frame,
                i as u32 + 1,
                lease.attempt,
                0,
            );
        }
    }

    pub(super) fn record_price(&mut self) {
        if self.batch {
            return;
        }
        let mut offers = vec![];
        let mut free = 0;
        for n in &self.nodes {
            if n.machine.kind == Kind::Compute && n.online && !n.history.restricted {
                offers.push(n.machine.rate);
                free += u32::from(n.active.is_none() && !n.reviewing);
            }
        }
        offers.sort_unstable();
        let n = offers.len();
        let median = if n == 0 {
            0
        } else {
            (offers[n / 2] + offers[(n - 1) / 2]) / 2
        };
        let (sum, deals) = self
            .events
            .iter()
            .rev()
            .take_while(|e| e.time == self.time)
            .filter(|e| e.kind == Change::Lease)
            .fold((0u64, 0u32), |(sum, n), e| (sum + e.amount, n + 1));
        let point = Point {
            average: sum / u64::from(deals.max(1)),
            deals,
            time: self.time,
            min: offers.first().copied().unwrap_or(0),
            median,
            max: offers.last().copied().unwrap_or(0),
            supply: free,
            demand: self.orders.iter().map(|o| o.queue.len() as u32).sum(),
        };
        if self.prices.back().is_some_and(|p| p.time == self.time) {
            self.prices.pop_back();
        }
        self.prices.push_back(point);
        if self.prices.len() > 120 {
            self.prices.pop_front();
        }
    }

    pub(super) fn inspect_frame(
        &self,
        job: u32,
        frame: u32,
        attempt: u32,
    ) -> Checked<AuctionResult> {
        let j = job.wrapping_sub(1) as usize;
        let o = self.orders.get(j).ok_or("Заказ не найден.")?;
        let f = o
            .frames
            .get(frame.wrapping_sub(1) as usize)
            .ok_or("Для этого кадра нет резерва.")?;
        let auction = if f.state == Status::Waiting && (attempt == 0 || attempt == f.attempt + 1) {
            self.inspect(j, frame, None)
        } else {
            self.auction.clone().ok_or("Попытка не найдена.")?
        };
        Ok(AuctionResult {
            auction,
            attempts: f.attempt,
            status: f.state,
            observed: self.time,
            waiting: f.state == Status::Waiting,
        })
    }
}

#[derive(serde::Serialize)]
pub(super) struct OfferGap {
    job: u32,
    frame: u32,
}

#[derive(serde::Serialize, Debug)]
pub struct AuctionResult {
    #[serde(flatten)]
    pub auction: Auction,
    pub attempts: u32,
    pub status: Status,
    pub observed: u32,
    pub waiting: bool,
}
