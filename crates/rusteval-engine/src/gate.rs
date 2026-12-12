use rusteval_domain::{
    AssertionResult, Attempt, Counts, Gate, GatePolicy, GateReason, GateStatus, RequiredCounts,
    Status,
};

pub fn attempt_status(assertions: &[AssertionResult], target_error: bool) -> Status {
    let required_has = |status| {
        assertions
            .iter()
            .any(|check| check.required && check.status == status)
    };
    if required_has(Status::Fail) {
        Status::Fail
    } else if target_error || required_has(Status::Error) {
        Status::Error
    } else if required_has(Status::Skip) || !required_has(Status::Pass) {
        Status::Skip
    } else {
        Status::Pass
    }
}

pub struct Summary {
    pub counts: Counts,
    pub required_counts: RequiredCounts,
    pub gate: Gate,
    pub pass_rate: f64,
    pub coverage: f64,
}

pub fn summarize(
    policy: &GatePolicy,
    attempts: &[Attempt],
    planned: usize,
    critical: bool,
    interrupted: bool,
) -> Summary {
    let mut counts = Counts {
        planned,
        ..Counts::default()
    };
    let mut required_counts = RequiredCounts::default();
    for attempt in attempts {
        match attempt.status {
            Status::Pass => counts.pass += 1,
            Status::Fail => counts.fail += 1,
            Status::Error => counts.error += 1,
            Status::Skip => counts.skip += 1,
        }
        for check in attempt.assertions.iter().filter(|check| check.required) {
            match check.status {
                Status::Fail => required_counts.fail += 1,
                Status::Error => required_counts.error += 1,
                Status::Skip => required_counts.skip += 1,
                Status::Pass => {}
            }
        }
    }
    let completed = counts.pass + counts.fail + counts.error;
    let denominator = planned.max(1) as f64;
    let pass_rate = counts.pass as f64 / denominator;
    let coverage = completed as f64 / denominator;
    let incomplete = interrupted || planned == 0 || planned != attempts.len();
    let mut reasons = Vec::new();
    if pass_rate < policy.minimum_pass_rate {
        reasons.push(GateReason::PassRate);
    }
    if coverage < policy.minimum_coverage {
        reasons.push(GateReason::Coverage);
    }
    if required_counts.error != 0
        || counts.error != 0
        || attempts.iter().any(|attempt| attempt.error.is_some())
    {
        reasons.push(GateReason::RequiredError);
    }
    if required_counts.skip != 0 || counts.skip != 0 {
        reasons.push(GateReason::RequiredSkip);
    }
    if critical && policy.block_critical_findings {
        reasons.push(GateReason::CriticalFinding);
    }
    let status = if incomplete {
        reasons.push(GateReason::Incomplete);
        GateStatus::Incomplete
    } else if reasons.is_empty() {
        GateStatus::Pass
    } else {
        GateStatus::Fail
    };
    Summary {
        counts,
        required_counts,
        gate: Gate { status, reasons },
        pass_rate,
        coverage,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rusteval_domain::Severity;

    fn check(status: Status, required: bool) -> AssertionResult {
        AssertionResult {
            id: "check".into(),
            metric_version: "1",
            status,
            score: None,
            threshold: None,
            required,
            severity: Severity::Info,
            reason: "synthetic",
            evidence: vec![],
        }
    }

    fn attempt(checks: Vec<AssertionResult>) -> Attempt {
        Attempt {
            case_id: "case".into(),
            target_id: "fixture".into(),
            repeat_index: 0,
            status: attempt_status(&checks, false),
            latency_ms: Some(0),
            error: None,
            assertions: checks,
        }
    }

    #[test]
    fn counts_thresholds_optional_failures_and_interruptions() {
        let policy = GatePolicy {
            minimum_pass_rate: 0.9,
            minimum_coverage: 1.0,
            block_critical_findings: true,
        };
        let mut attempts: Vec<_> = (0..9)
            .map(|_| attempt(vec![check(Status::Pass, true), check(Status::Fail, false)]))
            .collect();
        attempts.push(attempt(vec![check(Status::Fail, true)]));
        let summary = summarize(&policy, &attempts, 10, false, false);
        assert_eq!(summary.gate.status, GateStatus::Pass);
        assert_eq!(summary.pass_rate, 0.9);
        assert_eq!(summary.coverage, 1.0);
        assert_eq!(summary.required_counts.fail, 1);
        assert_eq!(
            summarize(&policy, &attempts, 10, true, false).gate.reasons,
            vec![GateReason::CriticalFinding]
        );
        assert_eq!(
            summarize(&policy, &attempts, 10, false, true).gate.status,
            GateStatus::Incomplete
        );
        assert_eq!(
            summarize(&policy, &attempts[..9], 10, false, false)
                .gate
                .status,
            GateStatus::Incomplete
        );
    }

    #[test]
    fn precedence_and_required_error_or_skip_block_at_zero_thresholds() {
        let policy = GatePolicy {
            minimum_pass_rate: 0.0,
            minimum_coverage: 0.0,
            block_critical_findings: false,
        };
        let mixed = attempt(vec![
            check(Status::Fail, true),
            check(Status::Error, true),
            check(Status::Skip, true),
        ]);
        let skipped = attempt(vec![check(Status::Pass, true), check(Status::Skip, true)]);
        let error = attempt(vec![check(Status::Pass, true), check(Status::Error, true)]);
        assert_eq!(mixed.status, Status::Fail);
        assert_eq!(skipped.status, Status::Skip);
        assert_eq!(error.status, Status::Error);
        let summary = summarize(&policy, &[mixed, skipped, error], 3, false, false);
        assert_eq!(summary.coverage, 2.0 / 3.0);
        assert_eq!(
            summary.counts.fail + summary.counts.error + summary.counts.skip + summary.counts.pass,
            summary.counts.planned
        );
        assert_eq!(summary.required_counts.error, 2);
        assert_eq!(summary.required_counts.skip, 2);
        assert_eq!(
            summary.gate.reasons,
            vec![GateReason::RequiredError, GateReason::RequiredSkip]
        );
        assert_eq!(summary.gate.status, GateStatus::Fail);
    }
}
