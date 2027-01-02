use super::*;

impl FileOrder {
    pub fn reference(&self) -> [String; 2] {
        self.reference.labels()
    }

    pub fn local_copy(&self) -> Option<u32> {
        self.attempts
            .iter()
            .rev()
            .find(|a| a.outcome == Outcome::Accepted)
            .map(|a| a.number)
    }

    pub fn earnings(&self) -> [u64; 2] {
        let mut out = [0; 2];
        for paid in self.checks.iter().filter_map(|c| c.paid) {
            out[0] += paid[0];
            out[1] += paid[1];
        }
        out
    }

    pub fn held(&self) -> u64 {
        self.funded - self.earnings().iter().sum::<u64>() - self.returned
    }

    fn final_interval(&self) -> bool {
        self.cancelled || self.interval == self.intervals
    }

    // The fixture publishes exactly one first number in the final tenth.
    // The caller supplies neither a number nor sample indices.
    fn challenge(&self) -> (u32, u32, Vec<u16>) {
        let height = self.interval * HEIGHTS - HEIGHTS / 10;
        let number = sample(self.seed, height);
        let mut parts: Vec<u16> = (1..=PARTS).collect();
        for i in 0..SAMPLE {
            let j = i + sample(number, i as u32) as usize % (parts.len() - i);
            parts.swap(i, j);
        }
        parts.truncate(SAMPLE);
        (height, number, parts)
    }

    fn note_full(&mut self, i: usize, valid: bool, recovery: bool) {
        self.replicas[i].last_full = Some(Full {
            interval: self.interval,
            valid,
            recovery,
        });
        if let Some(c) = self
            .checks
            .last_mut()
            .filter(|c| c.interval == self.interval)
        {
            c.full[i] = Some(valid);
        }
    }

    fn full(&mut self, i: usize) {
        let mut reader = Reader::new();
        reader.read(self.file, &self.replicas[i], PARTS);
        let valid = reader.check(self.reference) == (true, Some(true));
        self.note_full(i, valid, false);
    }

    fn inspect(&mut self) {
        let (height, number, selected) = self.challenge();
        for i in 0..2 {
            let r = &self.replicas[i];
            if !r.removed && self.interval - r.last_full.map_or(0, |f| f.interval) >= FULL_EVERY {
                self.full(i);
            }
        }
        let correct = self
            .replicas
            .each_ref()
            .map(|r| self.reference.verified(self.file, r, &selected));
        // No repair is implicit: a known failure stays disqualifying. A good
        // result from an earlier interval is never a fresh full check.
        let full = self.replicas.each_ref().map(|r| {
            r.last_full
                .filter(|f| f.interval == self.interval || !f.valid)
                .map(|f| f.valid)
        });
        self.checks.push(Inspection {
            interval: self.interval,
            height,
            number,
            selected,
            correct,
            full,
            paid: None,
            disputed: false,
        });
        self.phase = Phase::Checked;
    }

    fn settle(&mut self, wallet: &mut u64) {
        let check = self.checks.last_mut().unwrap();
        check.paid = Some(check.due());
        if self.final_interval() {
            self.phase = Phase::Closed;
            self.returned = self.held();
            *wallet += self.returned;
            if self.reader.take().is_some() {
                self.attempts.last_mut().unwrap().outcome = Outcome::Expired;
            }
        } else {
            self.interval += 1;
            self.phase = Phase::Active;
        }
    }

    pub(super) fn begin(&mut self, replica: u8) {
        self.reader = Some(Reader::new());
        self.attempts.push(Attempt {
            number: self.attempts.len() as u32 + 1,
            interval: self.interval,
            replica,
            parts: 0,
            outcome: Outcome::Reading,
            root_match: None,
            original_match: None,
        });
    }

    fn read(&mut self) -> Checked<()> {
        let reader = self.reader.as_mut().ok_or("Нет активной передачи.")?;
        let a = self.attempts.last_mut().unwrap();
        let i = index(a.replica)?;
        let end = a.parts + PARTS / 4;
        a.parts = reader.read(self.file, &self.replicas[i], end);
        if a.parts < end {
            self.reader = None;
            a.outcome = Outcome::Incomplete;
        } else if end < PARTS {
            return Ok(());
        } else {
            let mut reader = self.reader.take().unwrap();
            let bands = std::mem::take(&mut reader.bands);
            let (root, original) = reader.check(self.reference);
            a.root_match = Some(root);
            a.original_match = original;
            a.outcome = match (root, original) {
                (false, _) => Outcome::WrongRoot,
                (true, Some(true)) => {
                    self.local_bands = bands;
                    Outcome::Accepted
                }
                _ => Outcome::WrongOriginal,
            };
        }
        let accepted = a.outcome == Outcome::Accepted;
        self.note_full(i, accepted, true);
        Ok(())
    }

    fn partial_loss(&mut self, hit: bool) -> Checked<()> {
        if self.replicas[1].corrupt || !self.replicas[1].missing.is_empty() {
            return Err("Для этого опыта нужна целая вторая реплика.");
        }
        // Construct two specific T15+часть cases. Do not change the number
        // to force a result, and do not publish it before inspection.
        let (_, _, indices) = self.challenge();
        let mut lost: Vec<_> = (1..=PARTS)
            .filter(|i| !indices.contains(i))
            .take(26)
            .collect();
        if hit {
            lost[0] = indices[0];
        }
        lost.sort_unstable();
        self.replicas[1].missing = lost;
        Ok(())
    }

    pub(super) fn step(&mut self, event: EventAction, wallet: &mut u64) -> Checked<()> {
        use EventAction::*;
        if self.phase == Phase::Closed {
            return Err(CLOSED);
        }
        if self.reader.is_some()
            && !matches!(event, Read | Collect)
            && !(event == Accept && self.final_interval())
        {
            return Err(BUSY);
        }
        match event {
            Inspect if self.phase == Phase::Active => self.inspect(),
            Full { replica } => {
                let i = index(replica)?;
                if self.replicas[i].removed {
                    return Err("Реплика недоступна.");
                }
                self.full(i);
            }
            Accept if self.phase == Phase::Checked => self.settle(wallet),
            Dispute if self.phase == Phase::Checked && self.final_interval() => {
                self.phase = Phase::Disputed;
                self.checks.last_mut().unwrap().disputed = true;
            }
            Collect if self.phase == Phase::Disputed => self.settle(wallet),
            Read => self.read()?,
            Remove if self.phase == Phase::Active && !self.replicas[0].removed => {
                self.replicas[0].removed = true;
            }
            Corrupt
                if self.phase != Phase::Disputed
                    && !self.replicas[1].corrupt
                    && self.replicas[1].missing.is_empty() =>
            {
                self.replicas[1].corrupt = true
            }
            Hit | Miss if self.phase == Phase::Active => self.partial_loss(event == Hit)?,
            _ => return Err("Этап уже прошёл или ещё не наступил."),
        }
        Ok(())
    }

    pub(super) fn audit(&self) -> Checked<()> {
        if self.local_bands.len()
            != if self.local_copy().is_some() {
                2 * PARTS as usize
            } else {
                0
            }
            || self.replicas[0].operator == self.replicas[1].operator
            || self.funded != 2 * RATE * u64::from(self.intervals)
            || !(1..=self.intervals).contains(&self.interval)
            || self.checks.len()
                != self.interval as usize - usize::from(self.phase == Phase::Active)
            || self.reader.is_some()
                != self
                    .attempts
                    .last()
                    .is_some_and(|a| a.outcome == Outcome::Reading)
        {
            return Err("Неверный журнал заказа хранения.");
        }
        for (i, c) in self.checks.iter().enumerate() {
            let due = c.interval < self.interval || self.phase == Phase::Closed;
            if c.interval != i as u32 + 1 || c.paid != due.then(|| c.due()) {
                return Err("Выплата за хранение не совпадает с приёмкой.");
            }
        }
        let spent = self.earnings().iter().sum::<u64>();
        if spent + self.returned > self.funded
            || (self.phase == Phase::Closed && spent + self.returned != self.funded)
            || (self.phase != Phase::Closed && self.returned != 0)
        {
            return Err("Не сходится резерв хранения.");
        }
        Ok(())
    }
}
