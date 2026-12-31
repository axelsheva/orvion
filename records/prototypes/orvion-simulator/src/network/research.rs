use super::*;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Research {
    Policies(PolicyPlan),
    Probe(ProbePlan),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Assessment {
    pub research: Research,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub rows: Vec<PolicyRow>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub probe: Option<ProbeResult>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SavedAssessment {
    pub id: u64,
    pub parent: Option<u64>,
    #[serde(flatten)]
    pub result: Assessment,
}

impl Research {
    pub fn evaluate(&self) -> Checked<Assessment> {
        let (rows, probe) = match self {
            Self::Policies(spec) => (spec.compare()?, None),
            Self::Probe(spec) => (Vec::new(), Some(spec.run()?)),
        };
        Ok(Assessment {
            research: self.clone(),
            rows,
            probe,
        })
    }
}
