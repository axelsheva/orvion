use super::journal::Storage;
use super::*;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, VecDeque},
    io,
    path::PathBuf,
    time::{SystemTime, UNIX_EPOCH},
};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "type", rename_all = "camelCase", deny_unknown_fields)]
pub enum Action {
    InspectRender {
        job: u32,
        stop: Milestone,
    },
    Admission {
        spec: admission::Spec,
        example: bool,
    },
    ForkAdmission {
        rule: admission::Rule,
        risk: u64,
    },
    NextLease,
    FirstJob {
        example: bool,
    },
    Reoffer {
        job: u32,
        strategy: Strategy,
    },
    Run {
        plan: Plan,
        play: bool,
    },
    Play,
    Pause,
    Step,
    Speed {
        speed: u32,
    },
    Edit {
        edit: Edit,
    },
    Branch {
        source: u64,
        time: u32,
    },
    Repeat {
        source: u64,
    },
    Research {
        spec: Box<Research>,
        source: Option<u64>,
    },
    Compare {
        spec: Box<Study>,
        source: Option<u64>,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Request {
    pub workspace: String,
    pub run: u64,
    pub version: u64,
    pub role: Role,
    pub request_id: String,
    pub action: Action,
}

impl Request {
    fn permitted(&self) -> bool {
        match &self.action {
            Action::Edit { edit } => match edit {
                Edit::PrepareAdmission { .. } => false,
                Edit::InferenceTime { .. }
                | Edit::InferenceSeries { .. }
                | Edit::StorageTime { .. }
                | Edit::CloudTime { .. } => self.role == Role::Simulator,
                Edit::CloudManage { .. } => self.role == Role::Web,
                Edit::Inference { .. }
                | Edit::Storage { .. }
                | Edit::Cloud { .. }
                | Edit::Render { .. }
                | Edit::Contest { .. } => self.role == Role::Desktop,
                Edit::LabBid { .. } => self.role == Role::Operator,
                Edit::LabOrder { .. } => self.role == Role::Web,
                Edit::LabConnect | Edit::LabTest | Edit::Connect { .. } => {
                    self.role == Role::Desktop
                }
                Edit::Buy { .. }
                | Edit::Challenge { .. }
                | Edit::Create { .. }
                | Edit::Cancel { .. } => {
                    matches!(self.role, Role::Web | Role::Simulator)
                }
                Edit::Rule { .. } | Edit::ResolveAppeal { .. } => self.role == Role::Simulator,
                Edit::Approve { .. } | Edit::Decline { .. } => self.role == Role::Desktop,
                _ => matches!(self.role, Role::Operator | Role::Simulator),
            },
            _ => self.role == Role::Simulator,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Past {
    record: Record,
    summary: Value,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Journal {
    #[serde(default)]
    results: VecDeque<Stored>,
    #[serde(default)]
    research: VecDeque<SavedAssessment>,
    format: u32,
    workspace: String,
    version: u64,
    revision: u64,
    speed: u32,
    record: Record,
    previous: VecDeque<Past>,
    accepted: BTreeMap<String, Request>,
}

impl Default for Journal {
    fn default() -> Self {
        let mut plan = Plan::preset(Scenario::Normal);
        plan.orders = 8;
        plan.market = Some(Box::new(Market::demo()));
        plan.max_rate = 235_000;
        plan.scenario = Scenario::Dispute;
        Self {
            format: 5,
            research: Default::default(),
            results: Default::default(),
            workspace: format!(
                "network-{}",
                SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .unwrap_or_default()
                    .as_nanos()
            ),
            version: 0,
            revision: 0,
            speed: 1,
            record: Record {
                id: 1,
                parent: None,
                plan,
                edits: vec![],
                time: 18,
            },
            previous: VecDeque::new(),
            accepted: BTreeMap::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Stored {
    pub id: u64,
    pub parent: Option<u64>,
    #[serde(flatten)]
    pub result: Comparison,
}

/// Only the model can prepare results. Network clients submit inputs only.
pub struct Prepared(Calculation);
enum Calculation {
    Market(Box<Comparison>),
    Access(Box<Assessment>),
}
impl Prepared {
    pub fn run(spec: &Study) -> Checked<Self> {
        Ok(Self(Calculation::Market(Box::new(spec.compare()?))))
    }
    pub fn research(spec: &Research) -> Checked<Self> {
        Ok(Self(Calculation::Access(Box::new(spec.evaluate()?))))
    }
}

pub struct Lab {
    journal: Journal,
    pub net: Experiment,
    storage: Option<Storage>,
    playing: bool,
    error: Option<&'static str>,
}

impl Lab {
    pub fn open(path: Option<PathBuf>) -> io::Result<Self> {
        let storage = path.map(Storage::open).transpose()?;
        let saved = storage.as_ref().map(Storage::load).transpose()?.flatten();
        let fresh = saved.is_none();
        let journal: Journal = saved.unwrap_or_default();
        if !matches!(journal.format, 2..=9)
            || journal.research.len() > 12
            || journal.results.len() > 12
            || ![1, 10, 100].contains(&journal.speed)
            || journal.previous.len() > 15
        {
            return Err(io::Error::other("Неподдерживаемый формат запуска."));
        }
        let net = journal.record.restore().map_err(io::Error::other)?;
        if fresh && let Some(s) = &storage {
            s.save(&journal)?;
        }
        Ok(Self {
            journal,
            net,
            storage,
            playing: false,
            error: None,
        })
    }

    pub fn workspace(&self) -> &str {
        &self.journal.workspace
    }
    pub fn run(&self) -> u64 {
        self.journal.record.id
    }
    pub fn playing(&self) -> bool {
        self.playing
    }
    pub fn speed(&self) -> u32 {
        self.journal.speed
    }
    pub fn persistent(&self) -> bool {
        self.storage.is_some()
    }
    pub fn has_error(&self) -> bool {
        self.error.is_some()
    }
    pub fn revision(&self) -> u64 {
        self.journal.revision
    }

    pub fn record(&self, id: u64) -> Checked<&Record> {
        if self.run() == id {
            return Ok(&self.journal.record);
        }
        self.journal
            .previous
            .iter()
            .find(|s| s.record.id == id)
            .map(|s| &s.record)
            .ok_or("Запуск отсутствует в истории.")
    }

    pub fn command(&self, role: Role, action: Action, key: &str) -> Request {
        Request {
            workspace: self.journal.workspace.clone(),
            run: self.run(),
            version: self.journal.version,
            role,
            request_id: key.to_owned(),
            action,
        }
    }

    fn save(&mut self) -> Checked<()> {
        let format = if self.net.inference.epoch > 0 {
            9
        } else if self.net.storage.epoch > 0 {
            8
        } else if self.net.cloud.epoch > 0 {
            7
        } else if self.net.orders.iter().any(|order| order.render.is_some()) {
            6
        } else {
            5
        };
        if self.journal.format < format {
            if let Some(storage) = &self.storage {
                storage.keep_legacy(self.journal.format).map_err(
                    |_| "Нужны обычные файлы журнала и резервной копии и поддержка жёстких ссылок.",
                )?;
            }
            self.journal.format = format;
        }
        self.journal.revision += 1;
        if let Some(storage) = &self.storage {
            storage.save(&self.journal).map_err(
                |_| "Не удалось сохранить состояние. Проверьте свободное место и доступ к файлу.",
            )?;
        }
        Ok(())
    }

    fn restore_after_error(&mut self, old: Journal, err: &'static str) {
        self.playing = false;
        self.journal = old;
        self.net = self
            .journal
            .record
            .restore()
            .expect("previously verified journal");
        self.error = Some(err);
    }

    fn switch(&mut self, record: Record, play: bool) -> Checked<()> {
        let next = record.restore()?;
        let previous = Past {
            record: self.journal.record.clone(),
            summary: self.summary(),
        };
        let history = &mut self.journal.previous;
        history.push_front(previous);
        if history.len() > 15 {
            // A repeat or branch can start from the oldest run in a full archive.
            let oldest = history
                .iter()
                .rposition(|past| Some(past.record.id) != record.parent)
                .expect("at most one run is the source");
            history.remove(oldest);
        }
        self.net = next;
        self.journal.record = record;
        self.journal.accepted.clear();
        self.playing = play && self.active();
        Ok(())
    }

    fn active(&self) -> bool {
        self.net.orders.iter().any(|o| o.state == Stage::Active)
    }

    pub fn results(&self) -> &VecDeque<Stored> {
        &self.journal.results
    }

    pub fn research(&self) -> &VecDeque<SavedAssessment> {
        &self.journal.research
    }

    fn apply(&mut self, action: &Action, prepared: Option<Prepared>) -> Checked<()> {
        match action {
            Action::Admission { spec, example } => {
                self.switch(Record::admission(self.run() + 1, *spec, *example)?, false)?
            }
            Action::ForkAdmission { rule, risk } => {
                let branch = self
                    .journal
                    .record
                    .admission_branch(self.run() + 1, *rule, *risk)?;
                self.switch(branch, false)?;
            }
            Action::NextLease => {
                if self.playing || !self.active() || self.net.admission.is_none() {
                    return Err("Приостановите активный заказ допуска.");
                }
                let l = self.net.plan.lease;
                self.advance(l - self.net.time % l)?;
            }
            Action::FirstJob { example } => {
                self.switch(Record::first_job(self.run() + 1, *example)?, false)?
            }
            Action::Reoffer { job, strategy } => {
                let rec = self
                    .journal
                    .record
                    .reoffer(self.run() + 1, *job, *strategy)?;
                self.switch(rec, false)?;
            }
            Action::Research { spec, source } => {
                let result = match prepared {
                    Some(Prepared(Calculation::Access(x))) if x.research == **spec => *x,
                    Some(_) => return Err("Параметры опыта изменились."),
                    None => spec.evaluate()?,
                };
                let history = &mut self.journal.research;
                let id = history.front().map_or(1, |s| s.id + 1);
                history.push_front(SavedAssessment {
                    id,
                    parent: *source,
                    result,
                });
                if history.len() > 12 {
                    let remove = history.iter().rposition(|s| Some(s.id) != *source).unwrap();
                    history.remove(remove);
                }
            }
            Action::Compare { spec, source } => {
                let out = match prepared {
                    Some(Prepared(Calculation::Market(x))) => *x,
                    Some(_) => return Err("Параметры опыта изменились."),
                    None => spec.compare()?,
                };
                if out.study != **spec {
                    return Err("Параметры опыта изменились.");
                }
                let results = &mut self.journal.results;
                let id = results.front().map_or(1, |s| s.id + 1);
                results.push_front(Stored {
                    id,
                    parent: *source,
                    result: out,
                });
                if results.len() > 12 {
                    let remove = results.iter().rposition(|s| Some(s.id) != *source).unwrap();
                    results.remove(remove);
                }
            }
            Action::Run { plan, play } => self.switch(
                Record {
                    id: self.run() + 1,
                    parent: None,
                    plan: plan.clone(),
                    edits: vec![],
                    time: 0,
                },
                *play,
            )?,
            Action::Branch { source, time } => {
                let mut rec = self.record(*source)?.prefix(*time)?;
                rec.id = self.run() + 1;
                rec.parent = Some(*source);
                self.switch(rec, false)?;
            }
            Action::Repeat { source } => {
                let mut rec = self.record(*source)?.clone();
                rec.id = self.run() + 1;
                rec.parent = Some(*source);
                self.switch(rec, false)?;
            }
            Action::Edit { edit } => {
                if self.journal.record.edits.len() >= 4096 {
                    return Err("Начните новый эксперимент. Достигнут предел команд.");
                }
                self.net.edit(edit.clone())?;
                self.journal.record.edits.push(Input {
                    time: self.net.time,
                    edit: edit.clone(),
                });
                if !self.active() {
                    self.playing = false;
                }
            }
            Action::InspectRender { job, stop } => {
                if self.playing {
                    return Err("Сначала остановите часы симулятора.");
                }
                self.net.milestone(*job, *stop)?;
                self.net.audit()?;
                self.journal.record.time = self.net.time;
            }
            Action::Play => {
                if !self.active() {
                    return Err("Сначала подтвердите заказ в Desktop или создайте эксперимент.");
                }
                self.playing = true;
            }
            Action::Pause => self.playing = false,
            Action::Speed { speed } => {
                if ![1, 10, 100].contains(speed) {
                    return Err("Выберите скорость 1, 10 или 100.");
                }
                self.journal.speed = *speed;
            }
            Action::Step => {
                if self.playing || !self.active() {
                    return Err("Остановите часы и выберите активный заказ.");
                }
                self.advance(1)?;
            }
        }
        Ok(())
    }

    pub fn pending(&self, request: &Request) -> Checked<bool> {
        if !request.permitted() || request.request_id.is_empty() || request.request_id.len() > 100 {
            return Err("Команда недоступна этому приложению.");
        }
        if let Some(accepted) = self.journal.accepted.get(&request.request_id) {
            return if accepted == request {
                Ok(false)
            } else {
                Err("Повтор номера с другой командой.")
            };
        }
        if request.workspace != self.journal.workspace
            || request.run != self.run()
            || request.version != self.journal.version
        {
            return Err("Изменился запуск или параметры. Проверьте данные и повторите.");
        }
        if let Action::Research {
            source: Some(id), ..
        } = request.action
            && !self.research().iter().any(|s| s.id == id)
        {
            return Err("Исходный опыт отсутствует в истории.");
        }
        if let Action::Compare {
            source: Some(id), ..
        } = request.action
            && !self.results().iter().any(|s| s.id == id)
        {
            return Err("Исходный опыт отсутствует в истории.");
        }
        Ok(true)
    }

    pub fn submit(&mut self, request: Request) -> Checked<()> {
        self.submit_prepared(request, None)
    }
    pub fn submit_prepared(&mut self, request: Request, prepared: Option<Prepared>) -> Checked<()> {
        if !self.pending(&request)? {
            return Ok(());
        }
        let old_events = self.net.events.len();
        let old = self.journal.clone();
        if let Err(err) = self.apply(&request.action, prepared) {
            if matches!(
                request.action,
                Action::Step
                    | Action::NextLease
                    | Action::Edit { .. }
                    | Action::InspectRender { .. }
            ) && (self.net.time != old.record.time || self.net.events.len() != old_events)
            {
                self.restore_after_error(old, err);
            }
            return Err(err);
        }
        self.journal.version += 1;
        self.journal
            .accepted
            .insert(request.request_id.clone(), request);
        if self.journal.accepted.len() > 4096 {
            let version = self.journal.version;
            self.journal
                .accepted
                .retain(|_, r| r.version + 2048 >= version);
        }
        if let Err(err) = self.save() {
            self.restore_after_error(old, err);
            return Err(err);
        }
        self.error = None;
        Ok(())
    }

    fn advance(&mut self, seconds: u32) -> Checked<()> {
        let limit = self.net.plan.fail_at;
        // The recovery preset rebuilds from the same compact input as a cold start.
        if self.net.plan.scenario == Scenario::Recovery
            && self.net.time < limit
            && self.net.time + seconds >= limit
        {
            let first = limit - self.net.time;
            self.net.advance(first)?;
            self.journal.record.time = self.net.time;
            self.net = self.journal.record.restore()?;
            self.net.advance(seconds - first)?;
        } else {
            self.net.advance(seconds)?;
        }
        self.net.audit()?;
        self.journal.record.time = self.net.time;
        self.playing = self.playing && self.active();
        Ok(())
    }

    pub fn tick(&mut self, seconds: u32) -> Checked<()> {
        if self.playing {
            let old = self.journal.clone();
            if let Err(err) = self.advance(seconds).and_then(|_| self.save()) {
                self.restore_after_error(old, err);
                return Err(err);
            }
        }
        Ok(())
    }

    pub fn summary(&self) -> Value {
        let net = &self.net;
        // Withdrawn or declined work is not a missing payment.
        let excluded = net
            .orders
            .iter()
            .filter(|o| matches!(o.state, Stage::Declined | Stage::Cancelled))
            .map(|o| o.draft.count - o.paid)
            .sum::<u32>();
        let mut summary = json!({"excludedFrames":excluded,"id":self.run(),"parent":self.journal.record.parent,"time":net.time,"plan":net.plan,
            "nodes":net.nodes.len(),"orders":net.orders.len(),"frames":net.orders.iter().map(|o|o.draft.count).sum::<u32>(),
            "stats":net.stats,"balance":net.balance(),"events":net.events.len(),"complete":net.complete(),
            "balanced":net.audit().is_ok(),"inputs":self.journal.record.edits.len()});
        if let Some(live) = &net.admission {
            summary["admission"] = json!(live);
        }
        summary
    }

    pub fn snapshot(&self) -> Value {
        let journal = &self.journal;
        let recent = &self.net.events[self.net.events.len().saturating_sub(60)..];
        json!({"workspace":journal.workspace,"run":self.run(),"version":journal.version,"revision":journal.revision,
            "playing":self.playing,"speed":self.speed(),"persistent":self.persistent(),"error":self.error,
            "researchId":journal.research.front().map_or(0,|s|s.id),
            "studyId":journal.results.front().map_or(0,|s|s.id),
            "offerGaps":self.net.offer_gaps(),
            "net":self.net,"cloud":self.net.cloud.public(),"storage":self.net.storage.public(),"inference":self.net.inference.public(),"recent":recent,"summary":self.summary(),
            "history":journal.previous.iter().map(|past|&past.summary).collect::<Vec<_>>()})
    }
}
