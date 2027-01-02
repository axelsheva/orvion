//! Local A17.1 demonstration. This is a role simulator, not authentication.
//! A grant and one unsigned intent live only in this process. Economic
//! operations are committed by Lab, which also owns retries and replay.
use super::*;
use network::cloud::{self, ChangeRequest, Manage, Pulse};
use network::inference;
use network::storage::{self, FileKind};
use network::{Action, Brief, Checked, Edit, Milestone, Objection, Offer, Role};
use serde::Deserialize;
use serde_json::Value;
use std::time::{SystemTime, UNIX_EPOCH};

mod files;
mod view;

const CODE_SECONDS: u64 = 120;
const LINK_SECONDS: u64 = 30 * 24 * 3600;
const STALE: &str = "Данные изменились. Проверьте исход в кабинете.";
const UNLINKED: &str = "Сначала подключите Desktop.";
const ROLE: &str = "Действие недоступно для этой роли.";

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Input {
    role: Role,
    #[serde(default)]
    client: String,
    action: Call,
}

#[derive(Deserialize)]
struct Stamp {
    workspace: String,
    run: u64,
    serial: u64,
}

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "camelCase", deny_unknown_fields)]
enum Call {
    Status {
        job: Option<u32>,
        frame: Option<u32>,
        period: Option<u32>,
    },
    Issue,
    Pair {
        code: String,
    },
    Revoke {
        #[serde(flatten)]
        stamp: Stamp,
    },
    InferenceQuote {
        #[serde(flatten)]
        stamp: Stamp,
        terms: inference::Terms,
    },
    InferencePropose {
        #[serde(flatten)]
        stamp: Stamp,
        quote: inference::Quote,
        intent: String,
    },
    InferenceTrial {
        #[serde(flatten)]
        stamp: Stamp,
        ticket: String,
        choice: inference::Choice,
    },
    InferenceStep {
        #[serde(flatten)]
        stamp: Stamp,
        order: u32,
        epoch: u32,
        event: inference::Event,
    },
    InferenceDetail {
        #[serde(flatten)]
        stamp: Stamp,
        order: u32,
        unit: u32,
        attempt: u32,
    },
    InferenceResult {
        #[serde(flatten)]
        stamp: Stamp,
        order: u32,
        unit: u32,
    },
    StorageQuote {
        #[serde(flatten)]
        stamp: Stamp,
        terms: storage::Terms,
    },
    StoragePropose {
        #[serde(flatten)]
        stamp: Stamp,
        terms: storage::Terms,
        epoch: u32,
        intent: String,
    },
    StorageAdvance {
        #[serde(flatten)]
        stamp: Stamp,
        order: u32,
        epoch: u32,
        event: storage::EventAction,
    },
    CloudQuote {
        #[serde(flatten)]
        stamp: Stamp,
        change: ChangeRequest,
    },
    CloudPropose {
        #[serde(flatten)]
        stamp: Stamp,
        change: ChangeRequest,
        epoch: u32,
    },
    CloudReplay {
        #[serde(flatten)]
        stamp: Stamp,
        number: u32,
    },
    CloudAdvance {
        #[serde(flatten)]
        stamp: Stamp,
        hours: u32,
        epoch: u32,
    },
    CloudManage {
        #[serde(flatten)]
        stamp: Stamp,
        command: Manage,
        epoch: u32,
    },
    CloudExport {
        #[serde(flatten)]
        stamp: Stamp,
    },
    Trial {
        #[serde(default)]
        altered: bool,
        #[serde(flatten)]
        stamp: Stamp,
        brief: Brief,
    },
    Estimate {
        #[serde(flatten)]
        stamp: Stamp,
        brief: Brief,
    },
    Propose {
        #[serde(flatten)]
        stamp: Stamp,
        offer: Box<Offer>,
        trial: [String; 2],
        intent: String,
    },
    Object {
        #[serde(flatten)]
        stamp: Stamp,
        id: u32,
        reason: Objection,
    },
    Withdraw {
        #[serde(flatten)]
        stamp: Stamp,
        ticket: String,
    },
    Decide {
        #[serde(flatten)]
        stamp: Stamp,
        ticket: String,
        accept: bool,
        file: Option<FileKind>,
        consent: Option<inference::Consent>,
    },
    Advance {
        #[serde(flatten)]
        stamp: Stamp,
        job: u32,
        stop: Milestone,
    },
    Clock {
        #[serde(flatten)]
        stamp: Stamp,
        control: Control,
    },
    Files {
        #[serde(flatten)]
        stamp: Stamp,
        job: u32,
        numbers: Vec<u32>,
    },
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
enum Control {
    Play,
    Pause,
    Step,
    Normal,
    Fast,
}

#[derive(Serialize)]
struct Pending {
    #[serde(skip)]
    trial: Option<(inference::Choice, bool)>,
    ticket: String,
    edit: Edit,
    job: Option<u32>,
    frame: Option<u32>,
    due: Option<u32>,
}

pub(super) struct Panel {
    site: Option<String>,
    code: Option<(String, u64)>,
    link: Option<(String, u64)>,
    serial: u64,
    run: u64,
    trials: [String; 2],
    // The price alone cannot bind a seed or the target of a free collection.
    // Several open tabs can each hold a valid quote for this connection.
    estimates: std::collections::VecDeque<inference::Quote>,
    pending: Option<Pending>,
    receipt: Option<Value>,
}

fn validate_intent(intent: &str) -> Checked<()> {
    if (1..=36).contains(&intent.len())
        && intent
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-')
    {
        Ok(())
    } else {
        Err("Проверьте номер запроса.")
    }
}

impl Panel {
    pub(super) fn new() -> Self {
        let serial = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_micros() as u64;
        Self {
            serial,
            run: 0,
            site: None,
            code: None,
            link: None,
            trials: Default::default(),
            estimates: Default::default(),
            pending: None,
            receipt: None,
        }
    }

    fn clear(&mut self) {
        self.pending = None;
        self.estimates.clear();
        self.trials = Default::default();
        self.receipt = None;
        self.serial += 1;
    }

    fn refresh(&mut self, lab: &Lab, now: u64) {
        if self.run != lab.run() {
            self.run = lab.run();
            self.clear();
        }
        if self.code.as_ref().is_some_and(|(_, until)| now >= *until) {
            self.code = None;
        }
        if self.link.as_ref().is_some_and(|(_, until)| now >= *until) {
            self.link = None;
            self.clear();
        }
        let expired = self.pending.as_ref().is_some_and(|p| {
            if let Edit::Inference { run, .. } = &p.edit {
                return run.epoch != lab.net.inference.epoch;
            }
            if let Edit::Storage { quote, .. } = &p.edit {
                return quote.epoch != lab.net.storage.epoch;
            }
            if let Edit::Cloud { approval, .. } = &p.edit {
                return approval.epoch != lab.net.cloud.epoch;
            }
            let Edit::Contest { id, .. } = p.edit else {
                return false;
            };
            p.due.is_some_and(|end| lab.net.time >= end)
                || lab
                    .net
                    .cases
                    .get(id as usize - 1)
                    .is_none_or(|c| c.disputed || c.resolved.is_some())
        });
        if expired {
            let p = self.pending.take().unwrap();
            self.receipt =
                Some(json!({"ticket":p.ticket,"status":"expired","job":p.job,"frame":p.frame}));
            self.serial += 1;
        }
    }

    fn next_ticket(&self) -> String {
        format!("W{}-{}", self.run, self.serial)
    }

    fn resolve(
        &mut self,
        lab: &mut Lab,
        ticket: &str,
        accept: bool,
        status: &str,
        file: Option<FileKind>,
        consent: Option<inference::Consent>,
    ) -> Checked<()> {
        let p = self
            .pending
            .as_ref()
            .filter(|p| p.ticket == ticket)
            .ok_or(STALE)?;
        let mut job = p.job;
        if accept {
            let mut edit = p.edit.clone();
            if let Edit::Inference {
                run,
                consent: selection,
                ..
            } = &mut edit
            {
                if run.terms.passport().is_some() {
                    let selection = consent.ok_or("Проверьте вход и режим в Desktop.")?;
                    match p.trial {
                        Some((_, false)) => {
                            return Err("Проба не прошла. Отклоните запрос и исправьте вход.");
                        }
                        Some((choice, true))
                            if choice == selection.choice && !selection.skip_trial => {}
                        None if selection.skip_trial => {}
                        _ => {
                            return Err(
                                "Проведите пробу выбранного входа или отдельно подтвердите пропуск до пробы.",
                            );
                        }
                    }
                }
                *selection = consent;
            } else if consent.is_some() {
                return Err(ROLE);
            }
            if let Edit::Storage { file: selected, .. } = &mut edit {
                *selected = file;
            } else if file.is_some() {
                return Err("Файл относится только к заказу хранения.");
            }
            let command = lab.command(Role::Desktop, Action::Edit { edit }, ticket);
            lab.submit(command)?;
            if matches!(p.edit, Edit::Render { .. }) {
                job = lab.net.orders.last().map(|o| o.id);
            }
        }
        self.receipt = Some(json!({"ticket":p.ticket,"status":status,"job":job,"frame":p.frame}));
        self.pending = None;
        self.serial += 1;
        Ok(())
    }

    fn apply(&mut self, lab: &mut Lab, req: Input, now: u64) -> Checked<Value> {
        self.refresh(lab, now);
        let desktop = req.role == Role::Desktop;
        if !desktop && (req.role != Role::Web || req.client.is_empty() || req.client.len() > 96) {
            return Err(ROLE);
        }
        let linked = self
            .link
            .as_ref()
            .is_some_and(|(id, _)| desktop || id == &req.client);
        let mut focus = None;
        match req.action {
            Call::Status { job, frame, period } => focus = Some((job, frame, period)),
            Call::Issue if desktop && !linked => {
                self.serial += 1;
                // A six-digit fixture, never a credential for a real account.
                self.code = Some((
                    format!("{:06}", self.serial.wrapping_mul(7919) % 1_000_000),
                    now + CODE_SECONDS,
                ));
            }
            Call::Pair { code } if !desktop && self.link.is_none() => {
                if !self
                    .code
                    .as_ref()
                    .is_some_and(|(expected, _)| expected == &code)
                {
                    return Err(
                        "Код не подходит или его срок истёк. Получите новый код в Desktop.",
                    );
                }
                self.link = Some((req.client.clone(), now + LINK_SECONDS));
                self.code = None;
                self.clear();
            }
            action => {
                let stamp = match &action {
                    Call::Revoke { stamp }
                    | Call::InferenceQuote { stamp, .. }
                    | Call::InferencePropose { stamp, .. }
                    | Call::InferenceTrial { stamp, .. }
                    | Call::InferenceDetail { stamp, .. }
                    | Call::InferenceStep { stamp, .. }
                    | Call::InferenceResult { stamp, .. }
                    | Call::StorageQuote { stamp, .. }
                    | Call::StoragePropose { stamp, .. }
                    | Call::StorageAdvance { stamp, .. }
                    | Call::CloudQuote { stamp, .. }
                    | Call::CloudPropose { stamp, .. }
                    | Call::CloudAdvance { stamp, .. }
                    | Call::CloudReplay { stamp, .. }
                    | Call::CloudManage { stamp, .. }
                    | Call::CloudExport { stamp }
                    | Call::Trial { stamp, .. }
                    | Call::Estimate { stamp, .. }
                    | Call::Propose { stamp, .. }
                    | Call::Object { stamp, .. }
                    | Call::Withdraw { stamp, .. }
                    | Call::Decide { stamp, .. }
                    | Call::Advance { stamp, .. }
                    | Call::Clock { stamp, .. }
                    | Call::Files { stamp, .. } => stamp,
                    _ => return Err(ROLE),
                };
                if !linked {
                    return Err(UNLINKED);
                }
                if stamp.workspace != lab.workspace()
                    || stamp.serial != self.serial
                    || stamp.run != self.run
                {
                    return Err(STALE);
                }
                match action {
                    Call::Revoke { .. } => {
                        self.link = None;
                        self.clear();
                    }
                    Call::InferenceQuote { terms, .. } if !desktop => {
                        if lab.net.admission.is_some() {
                            return Err("Создайте обычный запуск вне Admission Lab.");
                        }
                        let quote = lab.net.inference.quote(terms)?;
                        self.estimates
                            .retain(|q| q.epoch == quote.epoch && q != &quote);
                        if self.estimates.len() >= 64 {
                            self.estimates.pop_front();
                        }
                        self.estimates.push_back(quote);
                        return Ok(json!(quote));
                    }
                    Call::InferencePropose { quote, intent, .. }
                        if !desktop && self.pending.is_none() =>
                    {
                        if lab.net.admission.is_some() {
                            return Err("Создайте обычный запуск вне Admission Lab.");
                        }
                        validate_intent(&intent)?;
                        let service = &lab.net.inference;
                        if !self.estimates.contains(&quote)
                            || quote != service.quote(quote.terms)?
                            || service.has_intent(&intent)
                        {
                            return Err(inference::STALE);
                        }
                        if quote.amount > lab.net.customers[0].available {
                            return Err("Недостаточно средств для резерва инференса.");
                        }
                        let ticket = format!("{}-inference-{intent}", self.next_ticket());
                        self.pending = Some(Pending {
                            trial: None,
                            ticket: ticket.clone(),
                            edit: Edit::Inference {
                                run: quote,
                                consent: None,
                                ticket,
                            },
                            job: None,
                            frame: None,
                            due: None,
                        });
                        self.receipt = None;
                        self.serial += 1;
                    }
                    Call::InferenceTrial { ticket, choice, .. } if desktop => {
                        let pending = self
                            .pending
                            .as_mut()
                            .filter(|p| p.ticket == ticket && p.trial.is_none())
                            .ok_or(STALE)?;
                        let Edit::Inference { run, .. } = pending.edit else {
                            return Err(ROLE);
                        };
                        let pass = run.terms.passport().ok_or(ROLE)?;
                        pending.trial = Some((choice, pass.trial(choice.sample)));
                        self.serial += 1;
                    }
                    Call::InferenceStep {
                        order,
                        epoch,
                        event,
                        ..
                    } if !desktop && !event.lab_only() && self.pending.is_none() => {
                        let edit = Edit::InferenceTime {
                            order,
                            epoch,
                            event,
                        };
                        lab.submit(lab.command(
                            Role::Simulator,
                            Action::Edit { edit },
                            &self.next_ticket(),
                        ))?;
                        self.serial += 1;
                    }
                    Call::InferenceDetail {
                        order,
                        unit,
                        attempt,
                        ..
                    } if !desktop => {
                        return lab.net.inference.detail(order, unit, attempt);
                    }
                    Call::InferenceResult { order, unit, .. } if desktop => {
                        return lab.net.inference.result(order, unit);
                    }
                    Call::StorageQuote { terms, .. } if !desktop => {
                        if lab.net.admission.is_some() {
                            return Err("Создайте обычный запуск вне Admission Lab.");
                        }
                        return Ok(json!(lab.net.storage.quote(terms)?));
                    }
                    Call::StoragePropose {
                        terms,
                        epoch,
                        intent,
                        ..
                    } if !desktop && self.pending.is_none() => {
                        if lab.net.admission.is_some() {
                            return Err("Создайте обычный запуск вне Admission Lab.");
                        }
                        validate_intent(&intent)?;
                        if epoch != lab.net.storage.epoch {
                            return Err(storage::STALE);
                        }
                        let quote = lab.net.storage.quote(terms)?;
                        if quote.amount > lab.net.customers[0].available {
                            return Err("Недостаточно средств для резерва хранения.");
                        }
                        let ticket = format!("{}-storage-{intent}", self.next_ticket());
                        self.pending = Some(Pending {
                            trial: None,
                            ticket: ticket.clone(),
                            edit: Edit::Storage {
                                quote,
                                file: None,
                                ticket,
                            },
                            job: None,
                            frame: None,
                            due: None,
                        });
                        self.receipt = None;
                        self.serial += 1;
                    }
                    Call::StorageAdvance {
                        order,
                        epoch,
                        event,
                        ..
                    } if !desktop && !event.fault() => {
                        if epoch != lab.net.storage.epoch {
                            return Err(storage::STALE);
                        }
                        let edit = Edit::StorageTime { order, event };
                        lab.submit(lab.command(
                            Role::Simulator,
                            Action::Edit { edit },
                            &self.next_ticket(),
                        ))?;
                        self.serial += 1;
                    }
                    Call::CloudQuote { change, .. } if !desktop => {
                        if lab.net.admission.is_some() {
                            return Err("Создайте обычный запуск вне Admission Lab.");
                        }
                        return Ok(json!(lab.net.cloud.quote(change)?));
                    }
                    Call::CloudPropose { change, epoch, .. }
                        if !desktop && self.pending.is_none() =>
                    {
                        if lab.net.admission.is_some() {
                            return Err("Создайте обычный запуск вне Admission Lab.");
                        }
                        if epoch != lab.net.cloud.epoch {
                            return Err(cloud::STALE);
                        }
                        let approval = lab.net.cloud.quote(change)?;
                        if let Some(reason) = approval.problem {
                            return Err(reason.message());
                        }
                        let ticket = format!("{}-cloud", self.next_ticket());
                        self.pending = Some(Pending {
                            trial: None,
                            ticket: ticket.clone(),
                            edit: Edit::Cloud {
                                approval: Box::new(approval),
                                ticket,
                            },
                            job: None,
                            frame: None,
                            due: None,
                        });
                        self.receipt = None;
                        self.serial += 1;
                    }
                    Call::CloudReplay { number, .. } if !desktop => {
                        let revision = lab.net.cloud.repeat(number)?;
                        return Ok(
                            json!({"original":revision.number,"current":lab.net.cloud.revision(),"ticket":revision.ticket}),
                        );
                    }
                    Call::CloudExport { .. } if !desktop => return lab.net.cloud.export(),
                    Call::CloudManage { command, epoch, .. } if !desktop => {
                        if epoch != lab.net.cloud.epoch {
                            return Err(cloud::STALE);
                        }
                        let edit = Edit::CloudManage { command };
                        lab.submit(lab.command(
                            Role::Web,
                            Action::Edit { edit },
                            &self.next_ticket(),
                        ))?;
                        self.serial += 1;
                    }
                    Call::CloudAdvance { hours, epoch, .. } if !desktop => {
                        if epoch != lab.net.cloud.epoch {
                            return Err(cloud::STALE);
                        }
                        let event = if hours == 0 {
                            Pulse::Step
                        } else {
                            Pulse::Tick { hours }
                        };
                        let edit = Edit::CloudTime { event };
                        lab.submit(lab.command(
                            Role::Simulator,
                            Action::Edit { edit },
                            &self.next_ticket(),
                        ))?;
                        self.serial += 1;
                    }
                    Call::Trial { brief, altered, .. } if !desktop => {
                        brief.validate()?;
                        let mut sample = brief.trial();
                        if altered {
                            sample.push_str("-different");
                        }
                        self.trials.rotate_left(1);
                        self.trials[1] = sample;
                        return Ok(
                            json!({"trial":self.trials[1], "preview":files::trial(&brief,altered)}),
                        );
                    }
                    Call::Estimate { brief, .. } if !desktop => {
                        let trial = brief.trial();
                        return Ok(
                            json!({"trial":trial,"offers":lab.net.estimate(brief)?,"time":lab.net.time}),
                        );
                    }
                    Call::Propose {
                        offer,
                        trial,
                        intent,
                        ..
                    } if !desktop && self.pending.is_none() => {
                        validate_intent(&intent)?;
                        let expected = offer.brief.trial();
                        if trial != self.trials || trial.iter().any(|proof| proof != &expected) {
                            return Err(
                                "Два результата пробы должны совпадать с выбранной сценой.",
                            );
                        }
                        if !lab.net.estimate(offer.brief.clone())?.contains(&offer) {
                            return Err("Ставки изменились. Обновите оценку и проверьте условия.");
                        }
                        let ticket = format!("{}-{intent}", self.next_ticket());
                        self.pending = Some(Pending {
                            trial: None,
                            ticket: ticket.clone(),
                            edit: Edit::Render { offer, ticket },
                            job: None,
                            frame: None,
                            due: None,
                        });
                        self.receipt = None;
                        self.serial += 1;
                    }
                    Call::Object { id, reason, .. } if !desktop && self.pending.is_none() => {
                        let c = lab
                            .net
                            .cases
                            .get(id.wrapping_sub(1) as usize)
                            .filter(|c| c.resolved.is_none() && !c.disputed && c.due > lab.net.time)
                            .ok_or("Срок возражения прошёл или спор уже открыт.")?;
                        let o = &lab.net.orders[c.job as usize - 1];
                        if o.draft.customer != 1 || o.render.is_none() {
                            return Err("Откройте проверку в Simulator.");
                        }
                        self.pending = Some(Pending {
                            trial: None,
                            ticket: self.next_ticket(),
                            edit: Edit::Contest { id, reason },
                            job: Some(c.job),
                            frame: Some(c.frame),
                            due: Some(c.due),
                        });
                        self.receipt = None;
                        self.serial += 1;
                    }
                    Call::Withdraw { ticket, .. } if !desktop => {
                        self.resolve(lab, &ticket, false, "withdrawn", None, None)?
                    }
                    Call::Decide {
                        ticket,
                        accept,
                        file,
                        consent,
                        ..
                    } if desktop => self.resolve(
                        lab,
                        &ticket,
                        accept,
                        if accept { "accepted" } else { "declined" },
                        file,
                        consent,
                    )?,
                    Call::Advance { job, stop, .. } if !desktop => {
                        lab.submit(lab.command(
                            Role::Simulator,
                            Action::InspectRender { job, stop },
                            &self.next_ticket(),
                        ))?;
                        self.serial += 1;
                    }
                    Call::Clock { control, .. } if !desktop => {
                        let action = match control {
                            Control::Play => Action::Play,
                            Control::Pause => Action::Pause,
                            Control::Step => Action::Step,
                            Control::Normal => Action::Speed { speed: 1 },
                            Control::Fast => Action::Speed { speed: 10 },
                        };
                        lab.submit(lab.command(Role::Simulator, action, &self.next_ticket()))?;
                        self.serial += 1;
                    }
                    Call::Files { job, numbers, .. } if !desktop => {
                        return files::batch(lab, job, numbers);
                    }
                    Call::InferencePropose { .. }
                    | Call::StoragePropose { .. }
                    | Call::CloudPropose { .. }
                    | Call::Propose { .. }
                    | Call::Object { .. }
                        if !desktop =>
                    {
                        return Err("Сначала завершите предыдущий запрос в Desktop.");
                    }
                    _ => return Err(ROLE),
                }
            }
        }
        self.refresh(lab, now);
        let linked = self
            .link
            .as_ref()
            .is_some_and(|(id, _)| desktop || id == &req.client);
        let mut out = json!({"workspace":lab.workspace(),"run":lab.run(),"serial":self.serial,
            "revision":lab.revision(),"now":now,"time":lab.net.time,"linked":linked,
            "playing":lab.playing(),"speed":lab.speed(),"persistent":lab.persistent(),
            "cloudVersion":1,"storageVersion":1,"inferenceVersion":1,"public":view::public(&lab.net)});
        if desktop && !linked {
            out["desktopCloud"] = lab.net.cloud.view();
            out["desktopInference"] = lab.net.inference.view(true);
            out["desktopStorage"] = lab.net.storage.view(true);
        }
        if desktop && let Some((code, end)) = &self.code {
            out["code"] = json!(code);
            out["codeUntil"] = json!(end);
        }
        if linked {
            if desktop {
                out["site"] = json!(self.site);
                if let Some((choice, valid)) = self.pending.as_ref().and_then(|p| p.trial) {
                    out["inferenceTrial"] = json!({"choice":choice,"valid":valid});
                }
            }
            out["until"] = json!(self.link.as_ref().unwrap().1);
            if !desktop && self.pending.is_none() {
                // Two tabs can share a stamp. Web appends an independent intent
                // before sending, so a rejected or lost request cannot claim another result.
                out["ticketPrefix"] = json!(self.next_ticket());
            }
            out["pending"] = json!(self.pending);
            out["receipt"] = json!(self.receipt);
            let (job, frame, period) = focus.unwrap_or_default();
            out["data"] = view::projection(&lab.net, job, frame, period);
            out["data"]["cloud"] = lab.net.cloud.view();
            out["data"]["inference"] = lab.net.inference.view(desktop);
            out["data"]["storage"] = lab.net.storage.view(desktop);
        }
        Ok(out)
    }
}

pub(super) async fn handle(
    State(server): State<Shared>,
    headers: axum::http::HeaderMap,
    Json(input): Json<Input>,
) -> Response {
    let net = &server.network;
    let mut panel = net.panel.lock().await;
    let mut lab = net.lab.lock().await;
    let rev = lab.revision();
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    // The loopback middleware checks the origin. Show the actual Web address
    // in the wallet even with separate development servers.
    let pairing = matches!(input.action, Call::Pair { .. });
    let result = panel.apply(&mut lab, input, stamp);
    if pairing && result.is_ok() {
        panel.site = headers
            .get(header::ORIGIN)
            .and_then(|v| v.to_str().ok())
            .map(String::from);
    }
    if lab.revision() != rev || result.is_err() && lab.has_error() {
        net.publish(&lab);
    }
    drop(lab);
    drop(panel);
    match result {
        Ok(data) => Json(data).into_response(),
        Err(e) => conflict(e),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn send(
        panel: &mut Panel,
        lab: &mut Lab,
        role: Role,
        action: Call,
        now: u64,
    ) -> Checked<Value> {
        panel.apply(
            lab,
            Input {
                role,
                client: "tab".into(),
                action,
            },
            now,
        )
    }
    #[test]
    fn public_price_uses_both_middle_rates_or_no_price() {
        let mut net = Lab::open(None).unwrap().net;
        for n in &mut net.nodes {
            n.online = false;
        }
        assert!(view::public(&net)["median"].is_null());
        for (node, rate) in net
            .nodes
            .iter_mut()
            .filter(|n| n.machine.kind == network::Kind::Compute)
            .zip([100_000, 200_000])
        {
            node.online = true;
            node.machine.rate = rate;
        }
        assert_eq!(view::public(&net)["median"], 150_000);
    }

    #[test]
    fn exact_deadlines_hide_data_and_consume_codes() {
        let mut lab = Lab::open(None).unwrap();
        let mut p = Panel::new();
        let issue = send(&mut p, &mut lab, Role::Desktop, Call::Issue, 0).unwrap();
        let pair = |v: &Value| Call::Pair {
            code: v["code"].as_str().unwrap().to_owned(),
        };
        assert!(send(&mut p, &mut lab, Role::Web, pair(&issue), CODE_SECONDS).is_err());
        let next = send(&mut p, &mut lab, Role::Desktop, Call::Issue, 200).unwrap();
        let linked = 200 + CODE_SECONDS - 1;
        assert!(send(&mut p, &mut lab, Role::Web, pair(&next), linked).is_ok());
        let read = || Call::Status {
            job: None,
            frame: None,
            period: None,
        };
        let at = linked + LINK_SECONDS;
        assert!(
            send(&mut p, &mut lab, Role::Web, read(), at - 1)
                .unwrap()
                .get("data")
                .is_some()
        );
        assert!(
            send(&mut p, &mut lab, Role::Web, read(), at)
                .unwrap()
                .get("data")
                .is_none()
        );
    }
}
