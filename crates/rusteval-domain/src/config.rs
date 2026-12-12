use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{collections::HashSet, fmt, sync::LazyLock};

pub const MAX_ATTEMPTS: usize = 10_000;
pub const MAX_CHECKS: usize = 50_000;
const CONFIG_SCHEMA: &str = include_str!("../../../specs/config.schema.json");

#[derive(Debug)]
pub struct ConfigError {
    path: String,
    message: String,
}

impl ConfigError {
    pub fn new(path: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            path: path.into(),
            message: message.into(),
        }
    }
}

impl fmt::Display for ConfigError {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.path.is_empty() {
            self.message.fmt(out)
        } else {
            write!(out, "{} — {}", self.path, self.message)
        }
    }
}

impl std::error::Error for ConfigError {}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Suite {
    pub schema_version: u32,
    pub suite_id: String,
    pub name: String,
    pub targets: Vec<TargetConfig>,
    pub judge: Option<JudgeConfig>,
    pub execution: ExecutionPolicy,
    pub quality_gate: GatePolicy,
    pub cases: Vec<Case>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TargetConfig {
    pub id: String,
    pub kind: TargetKind,
    pub url: Option<String>,
    pub model: Option<String>,
    pub credential_env: Option<String>,
    pub max_cost_microusd_per_call: Option<u64>,
    pub max_input_tokens: Option<u64>,
    pub max_output_tokens: Option<u64>,
    pub idempotent: Option<bool>,
}

#[derive(Clone, Copy, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum TargetKind {
    Fixture,
    Http,
    OpenaiCompatible,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct JudgeConfig {
    pub url: String,
    pub model: String,
    pub credential_env: Option<String>,
    pub max_input_tokens: u64,
    pub max_output_tokens: u64,
    pub max_cost_microusd_per_call: Option<u64>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ExecutionPolicy {
    pub concurrency: usize,
    pub repetitions: usize,
    pub timeout_ms: u64,
    pub max_retries: u32,
    pub max_cost_microusd: u64,
    pub strict_budget: bool,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GatePolicy {
    pub minimum_pass_rate: f64,
    pub minimum_coverage: f64,
    pub block_critical_findings: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Case {
    pub id: String,
    pub input: String,
    pub fixture_output: Option<String>,
    #[serde(default)]
    pub context: Vec<String>,
    pub assertions: Vec<AssertionConfig>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AssertionConfig {
    pub id: String,
    #[serde(rename = "type")]
    pub metric: Metric,
    pub expected: Option<String>,
    pub pattern: Option<String>,
    pub schema: Option<Value>,
    pub max_ms: Option<u64>,
    pub threshold: Option<f64>,
    pub policy: Option<String>,
    #[serde(default = "required_by_default")]
    pub required: bool,
    #[serde(default)]
    pub severity: Severity,
    pub category: Option<String>,
}

fn required_by_default() -> bool {
    true
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Metric {
    Exact,
    Contains,
    NotContains,
    Regex,
    JsonSchema,
    Latency,
    AnswerRelevancy,
    PolicyCompliance,
    Groundedness,
}

impl Metric {
    pub const fn is_semantic(self) -> bool {
        matches!(
            self,
            Self::AnswerRelevancy | Self::PolicyCompliance | Self::Groundedness
        )
    }
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Severity {
    #[default]
    Info,
    Low,
    Medium,
    High,
    Critical,
}

pub struct ValidatedConfig {
    suite: Suite,
    fingerprint: String,
}

impl ValidatedConfig {
    pub fn suite(&self) -> &Suite {
        &self.suite
    }

    pub fn fingerprint(&self) -> &str {
        &self.fingerprint
    }
}

pub fn validate_config(source: &str) -> Result<ValidatedConfig, ConfigError> {
    static SCHEMA: LazyLock<jsonschema::Validator> = LazyLock::new(|| {
        let schema = serde_json::from_str(CONFIG_SCHEMA).expect("checked-in config schema is JSON");
        jsonschema::draft202012::options()
            .should_validate_formats(true)
            .build(&schema)
            .expect("checked-in config schema is valid")
    });
    let mut value = crate::parse_config_value(source)?;
    if let Err(error) = SCHEMA.validate(&value) {
        let mut path = error.instance_path().to_string();
        if let jsonschema::error::ValidationErrorKind::Required { property } = error.kind()
            && let Some(field) = property.as_str()
        {
            path.push('/');
            path.push_str(field);
        }
        return Err(ConfigError::new(
            path,
            format!(
                "config schema v1 constraint failed ({})",
                error.kind().keyword()
            ),
        ));
    }
    value.sort_all_objects();
    let fingerprint = format!(
        "{:x}",
        Sha256::digest(serde_json::to_vec(&value).expect("JSON value serializes"))
    );
    let suite: Suite = serde_json::from_value(value)
        .map_err(|_| ConfigError::new("", "invalid config v1 field type"))?;
    validate_suite(&suite)?;
    Ok(ValidatedConfig { suite, fingerprint })
}

fn validate_suite(suite: &Suite) -> Result<(), ConfigError> {
    let mut targets = HashSet::new();
    for (index, target) in suite.targets.iter().enumerate() {
        let path = format!("/targets/{index}");
        if !targets.insert(&target.id) {
            return Err(ConfigError::new(
                format!("{path}/id"),
                "duplicate target ID",
            ));
        }
        if let Some(url) = &target.url {
            validate_url(url, format!("{path}/url"))?;
        }
        if let Some(model) = &target.model
            && model.trim().is_empty()
        {
            return Err(ConfigError::new(
                format!("{path}/model"),
                "model must be nonempty",
            ));
        }
    }
    if let Some(judge) = &suite.judge {
        validate_url(&judge.url, "/judge/url".to_string())?;
        if judge.model.trim().is_empty() {
            return Err(ConfigError::new("/judge/model", "model must be nonempty"));
        }
    }
    let multiplier = suite.targets.len() * suite.execution.repetitions;
    if suite.cases.len() * multiplier > MAX_ATTEMPTS {
        return Err(ConfigError::new(
            "/cases",
            "execution expands beyond 10,000 attempts",
        ));
    }
    if suite
        .cases
        .iter()
        .map(|case| case.assertions.len())
        .sum::<usize>()
        * multiplier
        > MAX_CHECKS
    {
        return Err(ConfigError::new(
            "/cases",
            "execution expands beyond 50,000 assertions",
        ));
    }

    let needs_fixture = suite
        .targets
        .iter()
        .any(|target| target.kind == TargetKind::Fixture);
    let mut cases = HashSet::new();
    for (index, case) in suite.cases.iter().enumerate() {
        let path = format!("/cases/{index}");
        if !cases.insert(&case.id) {
            return Err(ConfigError::new(format!("{path}/id"), "duplicate case ID"));
        }
        if needs_fixture && case.fixture_output.is_none() {
            return Err(ConfigError::new(
                format!("{path}/fixture_output"),
                "fixture target requires output",
            ));
        }
        if !case.assertions.iter().any(|assertion| assertion.required) {
            return Err(ConfigError::new(
                format!("{path}/assertions"),
                "case needs a required assertion",
            ));
        }
        let mut assertions = HashSet::new();
        for (position, assertion) in case.assertions.iter().enumerate() {
            let field = format!("{path}/assertions/{position}");
            if !assertions.insert(&assertion.id) {
                return Err(ConfigError::new(
                    format!("{field}/id"),
                    "duplicate assertion ID",
                ));
            }
            if assertion.metric.is_semantic() && suite.judge.is_none() {
                return Err(ConfigError::new(
                    field,
                    "semantic assertion requires a judge",
                ));
            }
            if assertion.metric == Metric::Groundedness
                && !case.context.iter().any(|text| !text.trim().is_empty())
            {
                return Err(ConfigError::new(
                    format!("{path}/context"),
                    "groundedness requires supplied context",
                ));
            }
            if assertion.metric == Metric::PolicyCompliance
                && assertion
                    .policy
                    .as_deref()
                    .is_none_or(|text| text.trim().is_empty())
            {
                return Err(ConfigError::new(
                    format!("{field}/policy"),
                    "policy must be nonempty",
                ));
            }
        }
    }
    Ok(())
}

fn validate_url(value: &str, path: String) -> Result<(), ConfigError> {
    let parsed =
        url::Url::parse(value).map_err(|_| ConfigError::new(&path, "invalid HTTP endpoint"))?;
    if !matches!(parsed.scheme(), "http" | "https")
        || parsed.host().is_none()
        || !parsed.username().is_empty()
        || parsed.password().is_some()
        || parsed.fragment().is_some()
    {
        return Err(ConfigError::new(
            path,
            "expected an HTTP(S) endpoint without credentials or fragment",
        ));
    }
    Ok(())
}
