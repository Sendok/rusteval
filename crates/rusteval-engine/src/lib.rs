mod gate;
mod scheduler;

use rusteval_assertions::Check;
use rusteval_domain::{
    Attempt, ConfigError, ENGINE_VERSION, Finding, METRIC_VERSION, Manifest, Meter, Metric,
    RESULT_VERSION, RunResult, RunStatus, Severity, Status, Suite, TargetKind, Usage,
    ValidatedConfig,
};
use rusteval_providers::{HttpTarget, JudgeClient, TargetFailure, TargetRequest, fixture};
use std::sync::atomic::{AtomicBool, Ordering};

pub struct RunOptions<'a> {
    pub approved_origins: &'a [String],
    pub approved_judge_origins: &'a [String],
    pub allow_local: bool,
}

pub struct Plan<'a> {
    suite: &'a Suite,
    fingerprint: &'a str,
    checks: Vec<Vec<Check<'a>>>,
}

impl<'a> Plan<'a> {
    pub fn prepare(config: &'a ValidatedConfig) -> Result<Self, ConfigError> {
        let suite = config.suite();
        let checks = suite
            .cases
            .iter()
            .enumerate()
            .map(|(case_index, case)| {
                case.assertions
                    .iter()
                    .enumerate()
                    .map(|(assertion_index, assertion)| {
                        Check::compile(
                            assertion,
                            &format!("/cases/{case_index}/assertions/{assertion_index}"),
                        )
                    })
                    .collect::<Result<Vec<_>, _>>()
            })
            .collect::<Result<Vec<_>, _>>()?;
        Ok(Self {
            suite,
            fingerprint: config.fingerprint(),
            checks,
        })
    }

    pub fn offline_runnable(&self) -> bool {
        self.suite
            .targets
            .iter()
            .all(|target| target.kind == TargetKind::Fixture)
            && !self
                .suite
                .cases
                .iter()
                .flat_map(|case| &case.assertions)
                .any(|assertion| Metric::is_semantic(assertion.metric))
    }

    pub fn run(
        &self,
        run_id: String,
        started_at: String,
        finish: impl FnOnce() -> String,
    ) -> Result<RunResult<'a>, ConfigError> {
        self.run_with_origins(
            run_id,
            started_at,
            finish,
            RunOptions {
                approved_origins: &[],
                approved_judge_origins: &[],
                allow_local: false,
            },
        )
    }

    pub fn run_with_origins(
        &self,
        run_id: String,
        started_at: String,
        finish: impl FnOnce() -> String,
        options: RunOptions<'_>,
    ) -> Result<RunResult<'a>, ConfigError> {
        let cancelled = AtomicBool::new(false);
        self.run_with_cancel(run_id, started_at, finish, options, &cancelled)
    }

    pub fn run_with_cancel(
        &self,
        run_id: String,
        started_at: String,
        finish: impl FnOnce() -> String,
        options: RunOptions<'_>,
        cancelled: &AtomicBool,
    ) -> Result<RunResult<'a>, ConfigError> {
        let suite = self.suite;
        let needs_judge = suite
            .cases
            .iter()
            .flat_map(|case| &case.assertions)
            .any(|assertion| Metric::is_semantic(assertion.metric));
        let judge = if needs_judge {
            let config = suite
                .judge
                .as_ref()
                .ok_or_else(|| ConfigError::new("/judge", "semantic assertions require a judge"))?;
            Some(
                JudgeClient::new(config, options.approved_judge_origins, options.allow_local)
                    .map_err(|error| ConfigError::new("/judge", error.to_string()))?,
            )
        } else {
            None
        };
        let planned = suite.cases.len() * suite.targets.len() * suite.execution.repetitions;
        let has_http_target = suite
            .targets
            .iter()
            .any(|target| target.kind == TargetKind::Http);
        check_budget(suite, needs_judge)?;
        let targets = suite
            .targets
            .iter()
            .map(|target| {
                if target.kind == TargetKind::Http {
                    HttpTarget::new(target, options.approved_origins, options.allow_local)
                        .map(Some)
                        .map_err(|error| ConfigError::new("/targets", error.to_string()))
                } else {
                    Ok(None)
                }
            })
            .collect::<Result<Vec<_>, _>>()?;
        let work = scheduler::plan_attempts(
            suite.cases.len(),
            suite.targets.len(),
            suite.execution.repetitions,
        );
        let results =
            scheduler::map_bounded(&work, suite.execution.concurrency, cancelled, |key| {
                let case = &suite.cases[key.case_index];
                let target = &suite.targets[key.target_index];
                let checks = &self.checks[key.case_index];
                let observation = if target.kind == TargetKind::Fixture {
                    Ok(fixture(
                        case.fixture_output
                            .as_deref()
                            .expect("fixture output validated"),
                    ))
                } else if let Some(client) = &targets[key.target_index] {
                    let request = TargetRequest {
                        input: &case.input,
                        context: &case.context,
                        case_id: &case.id,
                    };
                    let retries = if target.idempotent.unwrap_or(false) {
                        suite.execution.max_retries
                    } else {
                        0
                    };
                    let mut result = client.invoke(&request, suite.execution.timeout_ms);
                    for _ in 0..retries {
                        if result.is_ok()
                            || result
                                .as_ref()
                                .err()
                                .is_some_and(|error| error.0 != TargetFailure::Transport)
                        {
                            break;
                        }
                        result = client.invoke(&request, suite.execution.timeout_ms);
                    }
                    result
                        .map(|output| output.observation)
                        .map_err(|error| error.0)
                } else {
                    Err(TargetFailure::InvalidConfig)
                };
                let target_error = observation.as_ref().err().copied();
                let mut assertions = Vec::with_capacity(checks.len());
                let mut findings = Vec::new();
                let mut critical = false;
                for (spec, check) in case.assertions.iter().zip(checks) {
                    let result = if let Ok(observation) = &observation {
                        if spec.metric.is_semantic() {
                            if let (Some(judge), Some(output)) =
                                (&judge, observation.text.as_deref())
                            {
                                judge
                                    .evaluate(spec, case, output, suite.execution.timeout_ms)
                                    .map(|decision| {
                                        check.evaluate_judged(
                                            decision.score,
                                            &decision.decision,
                                            decision
                                                .evidence
                                                .into_iter()
                                                .map(|item| {
                                                    format!("{}: {}", item.source_id, item.quote)
                                                })
                                                .collect(),
                                        )
                                    })
                                    .unwrap_or_else(|_| semantic_error(spec))
                            } else {
                                semantic_error(spec)
                            }
                        } else {
                            check.evaluate(observation)
                        }
                    } else {
                        rusteval_domain::AssertionResult {
                            id: spec.id.clone(),
                            metric_version: METRIC_VERSION,
                            status: Status::Error,
                            score: None,
                            threshold: spec.threshold,
                            required: spec.required,
                            severity: spec.severity,
                            reason: target_reason(target_error.unwrap_or(TargetFailure::Transport)),
                            evidence: vec![],
                        }
                    };
                    if result.status == Status::Fail {
                        critical |= result.severity == Severity::Critical
                            && (result.required || spec.category.is_some());
                        if let Some(category) = &spec.category {
                            findings.push(Finding {
                                case_id: case.id.clone(),
                                target_id: target.id.clone(),
                                repeat_index: key.repeat_index,
                                assertion_id: result.id.clone(),
                                category: category.clone(),
                                severity: result.severity,
                                evidence: result.evidence.clone(),
                            });
                        }
                    }
                    assertions.push(result);
                }
                let latency_ms = observation
                    .as_ref()
                    .ok()
                    .and_then(|observation| observation.latency_ms);
                let status = gate::attempt_status(&assertions, target_error.is_some());
                WorkResult {
                    attempt: Attempt {
                        case_id: case.id.clone(),
                        target_id: target.id.clone(),
                        repeat_index: key.repeat_index,
                        status,
                        latency_ms,
                        error: target_error.map(target_error_code),
                        assertions,
                    },
                    findings,
                    critical,
                }
            });
        let interrupted = results.iter().any(Option::is_none) || cancelled.load(Ordering::Acquire);
        let mut attempts = Vec::with_capacity(planned);
        let mut findings = Vec::new();
        let mut critical = false;
        for (key, result) in work.iter().zip(results) {
            if let Some(result) = result {
                critical |= result.critical;
                findings.extend(result.findings);
                attempts.push(result.attempt);
            } else {
                let case = &suite.cases[key.case_index];
                let target = &suite.targets[key.target_index];
                let assertions = case
                    .assertions
                    .iter()
                    .map(|spec| rusteval_domain::AssertionResult {
                        id: spec.id.clone(),
                        metric_version: METRIC_VERSION,
                        status: Status::Skip,
                        score: None,
                        threshold: spec.threshold,
                        required: spec.required,
                        severity: spec.severity,
                        reason: "Attempt was not dispatched after cancellation",
                        evidence: vec![],
                    })
                    .collect();
                attempts.push(Attempt {
                    case_id: case.id.clone(),
                    target_id: target.id.clone(),
                    repeat_index: key.repeat_index,
                    status: Status::Skip,
                    latency_ms: None,
                    error: None,
                    assertions,
                });
            }
        }
        let summary = gate::summarize(
            &suite.quality_gate,
            &attempts,
            planned,
            critical,
            interrupted,
        );
        Ok(RunResult {
            schema_version: RESULT_VERSION,
            run_id,
            suite_id: &suite.suite_id,
            config_hash: self.fingerprint,
            engine_version: ENGINE_VERSION,
            started_at,
            ended_at: finish(),
            status: if interrupted {
                RunStatus::Incomplete
            } else {
                RunStatus::Completed
            },
            gate: summary.gate,
            counts: summary.counts,
            required_counts: summary.required_counts,
            coverage: summary.coverage,
            pass_rate: summary.pass_rate,
            usage: Usage {
                target: if has_http_target {
                    Meter {
                        tokens: None,
                        cost_microusd: None,
                    }
                } else {
                    Meter::ZERO
                },
                judge: if needs_judge {
                    Meter {
                        tokens: None,
                        cost_microusd: None,
                    }
                } else {
                    Meter::ZERO
                },
            },
            manifest: Manifest {
                config_schema_version: suite.schema_version,
                metric_version: METRIC_VERSION,
                target_kind: if has_http_target { "http" } else { "fixture" },
                execution_mode: match (has_http_target, needs_judge) {
                    (false, false) => "offline_sequential",
                    (true, false) => "http_bounded",
                    (false, true) => "fixture_judged",
                    (true, true) => "http_judged_bounded",
                },
                execution: &suite.execution,
                quality_gate: &suite.quality_gate,
            },
            attempts,
            findings,
        })
    }
}

struct WorkResult {
    attempt: Attempt,
    findings: Vec<Finding>,
    critical: bool,
}

fn check_budget(suite: &Suite, needs_judge: bool) -> Result<(), ConfigError> {
    if !suite.execution.strict_budget {
        return Ok(());
    }
    let target_cost = suite
        .targets
        .iter()
        .filter(|target| target.kind == TargetKind::Http)
        .try_fold(0_u64, |sum, target| {
            let per_call = target.max_cost_microusd_per_call.ok_or_else(|| {
                ConfigError::new(
                    "/targets",
                    "strict budget requires max_cost_microusd_per_call",
                )
            })?;
            let retry_multiplier = if target.idempotent.unwrap_or(false) {
                suite.execution.max_retries as usize + 1
            } else {
                1
            };
            let calls = suite
                .cases
                .len()
                .checked_mul(suite.execution.repetitions)
                .and_then(|count| count.checked_mul(retry_multiplier))
                .ok_or_else(|| ConfigError::new("/execution", "call count overflow"))?;
            sum.checked_add(
                per_call
                    .checked_mul(calls as u64)
                    .ok_or_else(|| ConfigError::new("/execution", "target budget overflow"))?,
            )
            .ok_or_else(|| ConfigError::new("/execution", "target budget overflow"))
        })?;
    let judge_calls = if needs_judge {
        suite
            .cases
            .iter()
            .map(|case| {
                case.assertions
                    .iter()
                    .filter(|assertion| Metric::is_semantic(assertion.metric))
                    .count()
            })
            .sum::<usize>()
            .checked_mul(suite.execution.repetitions)
            .and_then(|calls| calls.checked_mul(suite.targets.len()))
            .ok_or_else(|| ConfigError::new("/execution", "judge call count overflow"))?
    } else {
        0
    };
    let judge_cost = if needs_judge {
        let per_call = suite
            .judge
            .as_ref()
            .and_then(|judge| judge.max_cost_microusd_per_call)
            .ok_or_else(|| {
                ConfigError::new(
                    "/judge/max_cost_microusd_per_call",
                    "strict budget requires a per-call judge cap",
                )
            })?;
        per_call
            .checked_mul(judge_calls as u64)
            .ok_or_else(|| ConfigError::new("/execution", "judge budget overflow"))?
    } else {
        0
    };
    let estimate = target_cost
        .checked_add(judge_cost)
        .ok_or_else(|| ConfigError::new("/execution", "total budget overflow"))?;
    if estimate > suite.execution.max_cost_microusd {
        return Err(ConfigError::new(
            "/execution/max_cost_microusd",
            "worst-case run cost exceeds configured budget",
        ));
    }
    Ok(())
}

fn target_error_code(error: TargetFailure) -> &'static str {
    match error {
        TargetFailure::HttpStatus => "TARGET_HTTP_STATUS",
        TargetFailure::ResponseTooLarge => "TARGET_RESPONSE_TOO_LARGE",
        TargetFailure::InvalidResponse => "TARGET_INVALID_RESPONSE",
        TargetFailure::Transport => "TARGET_TRANSPORT",
        _ => "TARGET_REQUEST_FAILED",
    }
}

fn target_reason(error: TargetFailure) -> &'static str {
    match error {
        TargetFailure::HttpStatus => "Target returned a non-success status",
        TargetFailure::ResponseTooLarge => "Target response exceeded the configured limit",
        TargetFailure::InvalidResponse => "Target response envelope was invalid",
        TargetFailure::Transport => "Target transport failed or timed out",
        _ => "Target request was not authorized",
    }
}

fn semantic_error(spec: &rusteval_domain::AssertionConfig) -> rusteval_domain::AssertionResult {
    rusteval_domain::AssertionResult {
        id: spec.id.clone(),
        metric_version: METRIC_VERSION,
        status: Status::Error,
        score: None,
        threshold: spec.threshold,
        required: spec.required,
        severity: spec.severity,
        reason: "Judge request or decision was invalid",
        evidence: vec![],
    }
}

#[cfg(test)]
mod scheduler_tests {
    use super::*;
    use rusteval_domain::validate_config;
    use std::sync::atomic::AtomicBool;

    #[test]
    fn cancellation_records_skips_and_incomplete_gate() {
        let config = validate_config(include_str!("../../../examples/rusteval.yaml")).unwrap();
        let plan = Plan::prepare(&config).unwrap();
        let cancelled = AtomicBool::new(true);
        let result = plan
            .run_with_cancel(
                "cancelled".into(),
                "2026-12-12T00:00:00Z".into(),
                || "2026-12-12T00:00:01Z".into(),
                RunOptions {
                    approved_origins: &[],
                    approved_judge_origins: &[],
                    allow_local: false,
                },
                &cancelled,
            )
            .unwrap();
        assert_eq!(result.status, RunStatus::Incomplete);
        assert_eq!(result.gate.status, rusteval_domain::GateStatus::Incomplete);
        assert_eq!(result.counts.skip, result.counts.planned);
        assert_eq!(result.counts.pass, 0);
        assert!(
            result
                .gate
                .reasons
                .contains(&rusteval_domain::GateReason::Incomplete)
        );
    }
}
