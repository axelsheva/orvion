//! A deterministic stand-in for a model, with no inference engine or answer cache.
use super::*;
use crate::network::sample;
use serde_json::{Value, json};

pub const TOKENS: usize = 512;
const SERIES: u32 = 1_000;

#[derive(Debug, Copy, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum Fault {
    Clean,
    #[default]
    Last,
    Smaller,
    Short,
    Foreign,
}

#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Comparison {
    pub submitted: usize,
    pub reference: usize,
    pub matched: usize,
    pub first: Option<usize>,
}

pub fn compare(left: &[u16], right: &[u16]) -> Comparison {
    let mut first = None;
    let mut matched = 0;
    for i in 0..left.len().max(right.len()) {
        if left.get(i) == right.get(i) {
            matched += 1;
        } else if first.is_none() {
            first = Some(i + 1);
        }
    }
    Comparison {
        submitted: left.len(),
        reference: right.len(),
        matched,
        first,
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Passport {
    pub model: Model,
    pub seed: u32,
}

impl Passport {
    pub fn validate(self) -> Checked<()> {
        if !(1..=999_999).contains(&self.seed) {
            return Err("Введите целый seed от 1 до 999999.");
        }
        Ok(())
    }

    // Each logical node runs the fixture from its inputs. Two compatible nodes
    // must get the same IDs. A smaller model agrees on most, but not all, IDs.
    fn execute(self, unit: u32, input: Sample, fault: Fault) -> Option<Vec<u16>> {
        if input == Sample::Broken {
            return None;
        }
        let seed = self.seed
            ^ match self.model {
                Model::Lyra => 0x15_7000,
                Model::Orion => 0x15_d000,
            }
            ^ if input == Sample::Report { 0x6a10 } else { 0 };
        let seed = sample(seed, unit);
        let mut out: Vec<_> = (1..=TOKENS)
            .map(|i| (100 + sample(seed, i as u32) % 899) as u16)
            .collect();
        if unit == COUNT && self.seed == 42 && self.model == Model::Lyra && input == Sample::Brief {
            out[509..].copy_from_slice(&[328, 715, 416]);
        }
        match fault {
            Fault::Last => out[TOKENS - 1] += 45,
            Fault::Smaller => {
                for i in [118, 220, 410] {
                    out[i] += 1;
                }
            }
            Fault::Short => {
                out.pop();
            }
            Fault::Clean | Fault::Foreign => {}
        }
        Some(out)
    }

    pub fn trial(self, sample: Sample) -> bool {
        self.execute(1, sample, Fault::Clean).is_some()
    }

    pub(super) fn result(self, unit: u32, input: Sample) -> Checked<Vec<u16>> {
        self.execute(unit, input, Fault::Clean)
            .ok_or("Ответа нет. Повтор подтвердил ошибку входа.")
    }

    pub(super) fn verify(self, unit: u32, input: Sample, fault: Fault) -> Option<Comparison> {
        let actual = self.execute(unit, input, fault);
        let reference = self.execute(unit, input, Fault::Clean);
        match (actual, reference) {
            (Some(a), Some(b)) => Some(compare(&a, &b)),
            (None, None) => None,
            _ => unreachable!("Both executions use the same input"),
        }
    }

    pub(super) fn evidence(self, unit: u32, input: Sample, fault: Fault) -> Value {
        let actual = self.execute(unit, input, fault);
        let reference = self.execute(unit, input, Fault::Clean);
        json!({"submitted":actual,"reference":reference})
    }
}

#[derive(Clone, Copy, Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ProfileCheck {
    pub requests: u32,
    pub differences: u32,
    pub first: Option<u32>,
    pub closed: bool,
}
impl ProfileCheck {
    pub fn run(drift: bool) -> Self {
        let pass = Passport {
            model: Model::Lyra,
            seed: 42,
        };
        let mut first = None;
        let mut differences = 0;
        for unit in 1..=SERIES {
            let fault = if drift && unit == SERIES {
                Fault::Last
            } else {
                Fault::Clean
            };
            let check = pass
                .verify(unit, Sample::Brief, fault)
                .expect("valid test input");
            if check.first.is_some() {
                first.get_or_insert(unit);
                differences += 1;
            }
        }
        Self {
            requests: SERIES,
            differences,
            first,
            closed: differences > 0,
        }
    }
}
