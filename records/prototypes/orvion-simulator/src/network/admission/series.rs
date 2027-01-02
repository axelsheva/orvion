//! A single durable sweep. Ordinal = seed index × variant count + variant index.
//! The committed prefix is also the cursor, so a resume needs no separate index.
use super::*;
use crate::network::{Role, journal::Storage};
use serde_json::{Value, json};
use std::{
    io::{self, BufRead},
    path::PathBuf,
    time::{Duration, Instant},
};

const MAX_VARIANTS: usize = 28;
const MAX_ROWS: usize = 70_000;
const STRIDE: u32 = 1_048_583;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Parameter {
    Slots,
    Workers,
    Records,
    Batch,
    Ttl,
    Timeout,
    Risk,
    Impostors,
    Difficulty,
    Validity,
    Frequency,
    Tolerance,
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Axis {
    pub parameter: Parameter,
    pub start: u32,
    pub end: u32,
    pub step: u32,
}
impl Axis {
    fn apply(self, base: Spec, value: u32) -> Spec {
        let mut s = base;
        match self.parameter {
            Parameter::Workers => s.workers = value,
            Parameter::Slots => s.slots = value,
            Parameter::Records => s.records = value,
            Parameter::Batch => s.batch = value,
            Parameter::Ttl => s.ttl = value,
            Parameter::Timeout => s.timeout = value,
            Parameter::Risk => s.risk = u64::from(value),
            Parameter::Impostors => s.impostors = value,
            Parameter::Difficulty => s.difficulty = value,
            Parameter::Validity => s.validity = value,
            Parameter::Frequency => s.frequency = value,
            Parameter::Tolerance => s.tolerance = value,
        }
        s
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Sweep {
    pub spec: Spec,
    pub rules: Vec<Rule>,
    pub axes: Vec<Axis>,
    pub seeds: u32,
}
impl Sweep {
    pub fn variants(&self) -> Checked<Vec<Spec>> {
        self.spec.validate()?;
        if !(1..=10_000).contains(&self.seeds)
            || !(1..=7).contains(&self.rules.len())
            || self
                .rules
                .iter()
                .enumerate()
                .any(|(i, r)| self.rules[..i].contains(r))
            || self.axes.len() > 2
            || (self.axes.len() == 2 && self.axes[0].parameter == self.axes[1].parameter)
        {
            return Err(
                "Выберите от 1 до 7 разных правил, до двух разных параметров и до 10 000 seed.",
            );
        }
        let mut variants = self
            .rules
            .iter()
            .map(|&rule| Spec { rule, ..self.spec })
            .collect::<Vec<_>>();
        for &axis in &self.axes {
            if axis.start > axis.end
                || axis.step == 0
                || !(axis.end - axis.start).is_multiple_of(axis.step)
            {
                return Err("Шаг должен быть положительным и делить диапазон без остатка.");
            }
            if (axis.end - axis.start) / axis.step >= (MAX_VARIANTS / variants.len()) as u32 {
                return Err("Допустимо до 28 сочетаний правил и параметров.");
            }
            let mut expanded = vec![];
            for value in (axis.start..=axis.end).step_by(axis.step as usize) {
                for &base in &variants {
                    let spec = axis.apply(base, value);
                    spec.validate()?;
                    expanded.push(spec);
                }
            }
            variants = expanded;
        }
        if self.seeds as usize * variants.len() > MAX_ROWS {
            return Err("Серия превышает 70 000 результатов. Сократите диапазон или число seed.");
        }
        Ok(variants)
    }
    pub fn replay(&self, count: usize) -> Checked<Vec<Metrics>> {
        let variants = self.variants()?;
        if count > variants.len() * self.seeds as usize {
            return Err("В серии меньше результатов.");
        }
        (0..count).map(|i| at(&variants, i).evaluate()).collect()
    }
}

fn at(variants: &[Spec], i: usize) -> Spec {
    let mut spec = variants[i % variants.len()];
    spec.seed = spec
        .seed
        .wrapping_add(((i / variants.len()) as u32).wrapping_mul(STRIDE));
    spec
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum Phase {
    #[default]
    Idle,
    Running,
    Paused,
    Stopped,
    Complete,
}
#[derive(Debug, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase", deny_unknown_fields)]
pub enum Instruction {
    Start { sweep: Sweep },
    Pause,
    Resume,
    Stop,
}
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Control {
    pub role: Role,
    pub workspace: String,
    pub revision: u64,
    pub action: Instruction,
}
#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Series {
    pub id: u64,
    pub revision: u64,
    pub status: Phase,
    pub sweep: Option<Sweep>,
    pub rows: Vec<Metrics>,
    #[serde(skip)]
    variants: Vec<Spec>,
    #[serde(skip)]
    error: Option<&'static str>,
}

fn quantiles(items: impl Iterator<Item = u64>) -> Value {
    let mut values = items.collect::<Vec<_>>();
    if values.is_empty() {
        return Value::Null;
    }
    values.sort_unstable();
    let at = |p: usize| values[(p * values.len()).div_ceil(100) - 1];
    json!({"min":values[0],"p05":at(5),"median":at(50),"p95":at(95),"p99":at(99),"max":at(100),
        "sum":values.iter().sum::<u64>()})
}

#[derive(Serialize)]
struct SavedRow<'a> {
    seed: u32,
    variant: usize,
    stats: &'a Metrics,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Batch {
    start: usize,
    rows: Vec<Metrics>,
}

impl Series {
    fn read(storage: &Storage) -> io::Result<Self> {
        let Some(mut file) = storage.reader()? else {
            return Ok(Self::default());
        };
        let mut line = vec![];
        file.read_until(b'\n', &mut line)?;
        let mut state: Self = serde_json::from_slice(&line)?;
        // A kill before the final newline did not commit the batch. On resume
        // the atomic control snapshot discards that tail before any new append.
        loop {
            line.clear();
            if file.read_until(b'\n', &mut line)? == 0 || !line.ends_with(b"\n") {
                break;
            }
            if line.len() == 1 {
                continue;
            }
            let batch: Batch = serde_json::from_slice(&line)?;
            if state.status != Phase::Running
                || batch.start != state.rows.len()
                || batch.rows.is_empty()
                || batch.start + batch.rows.len() > MAX_ROWS
            {
                return Err(io::Error::other("Нарушен порядок строк серии."));
            }
            state.rows.extend(batch.rows);
        }
        Ok(state)
    }
    fn total(&self) -> usize {
        self.variants.len() * self.sweep.as_ref().map_or(0, |s| s.seeds as usize)
    }
    fn group(&self, j: usize, s: &Spec) -> Value {
        let mut histogram = vec![0u32; s.honest as usize + 1];
        let rows = self
            .rows
            .iter()
            .enumerate()
            .skip(j)
            .step_by(self.variants.len())
            .collect::<Vec<_>>();
        let mut worst = rows.clone();
        worst.sort_unstable_by_key(|(i, m)| {
            (
                m.reached,
                std::cmp::Reverse(m.worst),
                std::cmp::Reverse(m.worst_risk),
                *i,
            )
        });
        let worst = worst
            .iter()
            .take(8)
            .map(|(i, m)| json!({"seed":at(&self.variants,*i).seed,"stats":m}))
            .collect::<Vec<_>>();
        let mut all = 0;
        let mut timely = 0;
        let mut affordable = 0;
        let mut passed = 0;
        for (_, m) in &rows {
            histogram[m.reached as usize] += 1;
            let covered = m.reached == s.honest;
            let fast = m.worst <= 20;
            let safe = m.worst_risk <= s.risk;
            all += u32::from(covered);
            timely += u32::from(fast);
            affordable += u32::from(safe);
            passed += u32::from(covered && fast && safe);
        }
        json!({"spec":s,"index":j,"count":rows.len(),"histogram":histogram,"all":all,"timely":timely,
            "affordable":affordable,"passed":passed,"worst":worst,
            "reach":quantiles(rows.iter().map(|(_,m)|u64::from(m.reached))),
            "leases":quantiles(rows.iter().map(|(_,m)|u64::from(m.worst))),
            "losses":quantiles(rows.iter().map(|(_,m)|u64::from(m.missed))),
            "risk":quantiles(rows.iter().map(|(_,m)|m.worst_risk)),
            "price":quantiles(rows.iter().map(|(_,m)|(m.payments+m.charges)/u64::from(m.paid)))})
    }
    pub fn report(&self) -> Value {
        json!({"status":self.status,"revision":self.revision,"id":self.id,"error":self.error,
            "count":self.rows.len(),"total":self.total(),"sweep":self.sweep,"stride":STRIDE,
            "groups":self.variants.iter().enumerate().map(|(i,s)|self.group(i,s)).collect::<Vec<_>>()})
    }
    pub fn export(&self) -> String {
        #[derive(Serialize)]
        struct Report<'a> {
            #[serde(flatten)]
            summary: Value,
            rows: Vec<SavedRow<'a>>,
        }
        let rows = self
            .rows
            .iter()
            .enumerate()
            .map(|(i, stats)| SavedRow {
                seed: at(&self.variants, i).seed,
                variant: i % self.variants.len(),
                stats,
            })
            .collect();
        serde_json::to_string(&Report {
            summary: self.report(),
            rows,
        })
        .expect("fixed fields")
    }
    // All cells are typed numbers or fixed enum names, no user strings.
    pub fn csv(&self) -> Checked<String> {
        let Some(sweep) = &self.sweep else {
            return Err("Сначала запустите серию.");
        };
        let mut header = vec!["variant".into()];
        for obj in [json!(sweep.spec), json!(Metrics::default())] {
            header.extend(obj.as_object().unwrap().keys().cloned());
        }
        let mut csv = header.join(",");
        csv.push('\n');
        for (i, m) in self.rows.iter().enumerate() {
            csv.push_str(&(i % self.variants.len()).to_string());
            for obj in [json!(at(&self.variants, i)), json!(m)] {
                for v in obj.as_object().unwrap().values() {
                    csv.push(',');
                    if let Some(text) = v.as_str() {
                        csv.push_str(text);
                    } else {
                        csv.push_str(&v.to_string());
                    }
                }
            }
            csv.push('\n');
        }
        Ok(csv)
    }
}

pub struct Runner {
    state: Series,
    workspace: String,
    storage: Option<Storage>,
}
pub struct Chunk {
    revision: u64,
    start: usize,
    end: usize,
    variants: Vec<Spec>,
}
pub struct Completed {
    revision: u64,
    start: usize,
    rows: Vec<Metrics>,
}
impl Chunk {
    pub fn compute(self) -> Completed {
        let now = Instant::now();
        let mut rows = vec![];
        for i in self.start..self.end {
            let s = at(&self.variants, i);
            rows.push(s.evaluate().expect("validated sweep"));
            if now.elapsed() >= Duration::from_millis(130) {
                break;
            }
        }
        Completed {
            revision: self.revision,
            start: self.start,
            rows,
        }
    }
}

impl Runner {
    pub fn open(path: Option<PathBuf>, workspace: String) -> io::Result<Self> {
        let storage = path.map(Storage::open).transpose()?;
        let mut state: Series = storage
            .as_ref()
            .map(Series::read)
            .transpose()?
            .unwrap_or_default();
        if let Some(sweep) = &state.sweep {
            state.variants = sweep.variants().map_err(io::Error::other)?;
            if state.rows.len() > state.total()
                || state.status == Phase::Idle
                || (state.status == Phase::Complete) != (state.rows.len() == state.total())
                || state.rows.iter().enumerate().any(|(i, r)| {
                    let spec = at(&state.variants, i);
                    r.reached > spec.honest
                        || r.paid != spec.orders * FRAMES
                        || u128::from(r.reserved)
                            != u128::from(r.returned)
                                + u128::from(r.payments)
                                + u128::from(r.charges)
                        || r.reserved != spec.budget() * u64::from(spec.orders)
                })
            {
                return Err(io::Error::other("Нарушена структура серии."));
            }
            if state.status == Phase::Running {
                state.status = Phase::Paused;
                state.revision += 1;
            }
        } else if !state.rows.is_empty() || state.status != Phase::Idle {
            return Err(io::Error::other("Нет плана серии."));
        }
        Ok(Self {
            state,
            workspace,
            storage,
        })
    }
    pub fn state(&self) -> &Series {
        &self.state
    }
    fn save(&self) -> Checked<()> {
        if let Some(f) = &self.storage {
            f.save(&self.state)
                .map_err(|_| "Не удалось сохранить серию. Проверьте свободное место.")?;
        }
        Ok(())
    }
    pub fn control(&mut self, control: Control) -> Checked<()> {
        if control.role != Role::Simulator
            || control.workspace != self.workspace
            || control.revision != self.state.revision
        {
            return Err("Проверьте окно симулятора и обновите состояние серии.");
        }
        let old = match (self.state.status, control.action) {
            (Phase::Idle | Phase::Stopped | Phase::Complete, Instruction::Start { sweep }) => {
                let variants = sweep.variants()?;
                let next = Series {
                    id: self.state.id + 1,
                    revision: self.state.revision,
                    status: Phase::Running,
                    sweep: Some(sweep),
                    variants,
                    ..Default::default()
                };
                std::mem::replace(&mut self.state, next)
            }
            (Phase::Running, Instruction::Pause) => self.transition(Phase::Paused),
            (Phase::Paused, Instruction::Resume) => self.transition(Phase::Running),
            (Phase::Paused | Phase::Running, Instruction::Stop) => self.transition(Phase::Stopped),
            _ => return Err("Эта команда недоступна в текущем состоянии серии."),
        };
        self.state.revision += 1;
        self.state.error = None;
        if let Err(e) = self.save() {
            self.state = old;
            return Err(e);
        }
        Ok(())
    }
    fn transition(&mut self, status: Phase) -> Series {
        let old = self.state.clone();
        self.state.status = status;
        old
    }
    pub fn next(&self) -> Option<Chunk> {
        let start = self.state.rows.len();
        (self.state.status == Phase::Running).then(|| Chunk {
            revision: self.state.revision,
            start,
            end: self.state.total().min(start + 1024),
            variants: self.state.variants.clone(),
        })
    }
    pub fn fail(&mut self, error: &'static str) {
        self.state.status = Phase::Paused;
        self.state.error = Some(error);
        self.state.revision += 1;
    }
    pub fn accept(&mut self, chunk: Completed) -> Checked<()> {
        // A worker can finish after pause, stop or replacement of its plan.
        if self.state.status != Phase::Running
            || self.state.revision != chunk.revision
            || self.state.rows.len() != chunk.start
        {
            return Ok(());
        }
        if let Some(file) = &self.storage
            && chunk.start + chunk.rows.len() < self.state.total()
        {
            let batch = Batch {
                start: chunk.start,
                rows: chunk.rows,
            };
            if file.append_batch(&batch).is_err() {
                let error =
                    "Не удалось записать группу строк. Сохранённые данные доступны для повтора.";
                self.fail(error);
                return Err(error);
            }
            self.state.rows.extend(batch.rows);
            return Ok(());
        }
        self.state.rows.extend(chunk.rows);
        if self.state.rows.len() == self.state.total() {
            self.state.status = Phase::Complete;
            self.state.revision += 1;
        }
        if let Err(e) = self.save() {
            self.state.rows.truncate(chunk.start);
            self.fail(e);
            return Err(e);
        }
        Ok(())
    }
}
