use crate::{ExecutionPolicy, GatePolicy, Severity};
use serde::{Deserialize, Serialize};

pub const RESULT_VERSION: u32 = 1;
pub const ENGINE_VERSION: &str = env!("CARGO_PKG_VERSION");
pub const METRIC_VERSION: &str = "1";

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "UPPERCASE")]
pub enum Status {
    Pass,
    Fail,
    Error,
    Skip,
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "UPPERCASE")]
pub enum GateStatus {
    Pass,
    Fail,
    Incomplete,
}

impl GateStatus {
    pub fn exit_code(self) -> u8 {
        match self {
            Self::Pass => 0,
            Self::Fail => 1,
            Self::Incomplete => 3,
        }
    }
}

#[derive(Clone, Copy, Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum GateReason {
    PassRate,
    Coverage,
    RequiredError,
    RequiredSkip,
    CriticalFinding,
    Incomplete,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum RunStatus {
    Completed,
    Incomplete,
}

#[derive(Serialize)]
pub struct Gate {
    pub status: GateStatus,
    pub reasons: Vec<GateReason>,
}

#[derive(Default, Serialize)]
pub struct Counts {
    pub planned: usize,
    pub pass: usize,
    pub fail: usize,
    pub error: usize,
    pub skip: usize,
}

#[derive(Default, Serialize)]
pub struct RequiredCounts {
    pub fail: usize,
    pub error: usize,
    pub skip: usize,
}

#[derive(Serialize)]
pub struct Usage {
    pub target: Meter,
    pub judge: Meter,
}

#[derive(Serialize)]
pub struct Meter {
    pub tokens: Option<u64>,
    pub cost_microusd: Option<u64>,
}

impl Meter {
    pub const ZERO: Self = Self {
        tokens: Some(0),
        cost_microusd: Some(0),
    };
}

#[derive(Serialize)]
pub struct Attempt {
    pub case_id: String,
    pub target_id: String,
    pub repeat_index: usize,
    pub status: Status,
    pub latency_ms: Option<u64>,
    pub error: Option<&'static str>,
    pub assertions: Vec<AssertionResult>,
}

#[derive(Serialize)]
pub struct AssertionResult {
    pub id: String,
    pub metric_version: &'static str,
    pub status: Status,
    pub score: Option<f64>,
    pub threshold: Option<f64>,
    pub required: bool,
    pub severity: Severity,
    pub reason: &'static str,
    pub evidence: Vec<String>,
}

#[derive(Serialize)]
pub struct Finding {
    pub case_id: String,
    pub target_id: String,
    pub repeat_index: usize,
    pub assertion_id: String,
    pub category: String,
    pub severity: Severity,
    pub evidence: Vec<String>,
}

/// Phase A needs only optional text and a target latency.
#[derive(Clone)]
pub struct Observation {
    pub text: Option<String>,
    pub json: Option<serde_json::Value>,
    pub latency_ms: Option<u64>,
}

impl Observation {
    pub fn fixture(text: &str) -> Self {
        Self {
            text: Some(text.to_owned()),
            json: None,
            latency_ms: Some(0),
        }
    }
}

#[derive(Serialize)]
pub struct Manifest<'a> {
    pub config_schema_version: u32,
    pub metric_version: &'static str,
    pub target_kind: &'static str,
    pub execution_mode: &'static str,
    pub execution: &'a ExecutionPolicy,
    pub quality_gate: &'a GatePolicy,
}

#[derive(Serialize)]
pub struct RunResult<'a> {
    pub schema_version: u32,
    pub run_id: String,
    pub suite_id: &'a str,
    pub config_hash: &'a str,
    pub engine_version: &'static str,
    pub started_at: String,
    pub ended_at: String,
    pub status: RunStatus,
    pub gate: Gate,
    pub counts: Counts,
    pub required_counts: RequiredCounts,
    pub pass_rate: f64,
    pub coverage: f64,
    pub usage: Usage,
    pub manifest: Manifest<'a>,
    pub attempts: Vec<Attempt>,
    pub findings: Vec<Finding>,
}
