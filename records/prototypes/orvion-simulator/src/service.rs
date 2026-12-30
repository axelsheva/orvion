//! A single local demonstration. Roles describe the UI, not user authentication.
use crate::{
    Action, BUDGET, Balance, COUNT, Counts, EXTRAS, INITIAL, LIMIT, Phase, RATE, Simulation,
};
use serde::{Deserialize, Serialize};
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum Role {
    Simulator,
    Web,
    Desktop,
    Operator,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Command {
    pub session_id: String,
    pub revision: u64,
    pub request_id: String,
    pub role: Role,
    pub action: Action,
}

impl Command {
    fn permitted(&self) -> bool {
        use Action::*;
        matches!(
            (self.role, self.action),
            (
                Role::Web,
                Create | Cancel | Verify | Dispute | Collect | Settle | Resolve
            ) | (Role::Desktop, Approve | Decline)
                | (
                    Role::Operator,
                    Start | Continue | Disconnect | Reassign | Late
                )
                | (Role::Simulator, Reset)
        )
    }
}

#[derive(Serialize)]
pub struct Order {
    id: &'static str,
    title: &'static str,
    customer: &'static str,
    engine: &'static str,
    resolution: &'static str,
    count: u16,
    limit: u64,
    budget: u64,
    rate: u64,
    extras: u64,
    initial: u64,
}

const ORDER: Order = Order {
    id: "B101",
    title: "Лунный мост",
    customer: "Nova Studio",
    engine: "Blender Cycles · GPU",
    resolution: "1920 × 1080",
    count: COUNT,
    limit: LIMIT,
    budget: BUDGET,
    rate: RATE,
    extras: EXTRAS,
    initial: INITIAL,
};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot<'a> {
    session_id: &'a str,
    revision: u64,
    order: Order,
    #[serde(flatten)]
    simulation: &'a Simulation,
    balance: Balance,
    counts: Counts,
    payouts: [u64; 2],
}

pub struct Session {
    id: String,
    revision: u64,
    simulation: Simulation,
    accepted: Vec<Command>,
    last_reset: Option<Command>,
}

impl Default for Session {
    fn default() -> Self {
        Self {
            id: new_id(0),
            revision: 0,
            simulation: Simulation::new(),
            accepted: vec![],
            last_reset: None,
        }
    }
}

fn new_id(revision: u64) -> String {
    let time = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    format!("b101-{}-{revision}", time.as_nanos())
}

impl Session {
    pub fn id(&self) -> &str {
        &self.id
    }
    pub fn revision(&self) -> u64 {
        self.revision
    }
    pub fn simulation(&self) -> &Simulation {
        &self.simulation
    }
    pub fn snapshot(&self) -> Snapshot<'_> {
        Snapshot {
            session_id: &self.id,
            revision: self.revision,
            order: ORDER,
            simulation: &self.simulation,
            balance: self.simulation.balance(),
            counts: self.simulation.counts(),
            payouts: self.simulation.payouts(),
        }
    }

    pub fn execute(&mut self, command: Command) -> Result<(), &'static str> {
        if self.last_reset.as_ref() == Some(&command) {
            return Ok(());
        }
        if command.session_id != self.id {
            return Err("Начался другой запуск. Проверьте заказ ещё раз.");
        }
        if command.request_id.is_empty() || command.request_id.len() > 100 || !command.permitted() {
            return Err("Команда недоступна этому приложению.");
        }
        if let Some(old) = self
            .accepted
            .iter()
            .find(|c| c.request_id == command.request_id)
        {
            return if old == &command {
                Ok(())
            } else {
                Err("Идентификатор команды уже занят.")
            };
        }
        if command.revision != self.revision {
            return Err("Данные изменились. Проверьте текущий этап.");
        }
        if command.action == Action::Reset {
            self.last_reset = Some(command);
            self.simulation = Simulation::new();
            self.accepted.clear();
            self.id = new_id(self.revision + 1);
        } else {
            self.simulation.apply(command.action)?;
            self.accepted.push(command);
        }
        self.revision += 1;
        Ok(())
    }

    pub fn tick(&mut self) -> bool {
        if !matches!(self.simulation.phase(), Phase::Rendering | Phase::Finishing) {
            return false;
        }
        self.simulation.apply(Action::Tick).expect("running phase");
        self.revision += 1;
        true
    }
}
