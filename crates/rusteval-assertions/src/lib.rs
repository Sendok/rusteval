mod schema;

use regex::{Regex, RegexBuilder};
use rusteval_domain::{
    AssertionConfig, AssertionResult, ConfigError, METRIC_VERSION, Metric, Observation, Status,
};

pub struct Check<'a> {
    config: &'a AssertionConfig,
    rule: Rule<'a>,
}

enum Rule<'a> {
    Exact(&'a str),
    Contains(&'a str),
    NotContains(&'a str),
    Regex(Regex),
    JsonSchema(Box<jsonschema::Validator>),
    Latency(u64),
    Semantic,
}

impl<'a> Check<'a> {
    pub fn compile(config: &'a AssertionConfig, path: &str) -> Result<Self, ConfigError> {
        let expected = || {
            config.expected.as_deref().ok_or_else(|| {
                ConfigError::new(format!("{path}/expected"), "missing expected text")
            })
        };
        let rule = match config.metric {
            Metric::Exact => Rule::Exact(expected()?),
            Metric::Contains => Rule::Contains(expected()?),
            Metric::NotContains => Rule::NotContains(expected()?),
            Metric::Regex => {
                let field = format!("{path}/pattern");
                let pattern = config
                    .pattern
                    .as_deref()
                    .ok_or_else(|| ConfigError::new(&field, "missing pattern"))?;
                if pattern.len() > 4096 {
                    return Err(ConfigError::new(field, "regex exceeds 4096 bytes"));
                }
                let regex = RegexBuilder::new(pattern)
                    .size_limit(512 * 1024)
                    .dfa_size_limit(512 * 1024)
                    .nest_limit(64)
                    .build()
                    .map_err(|_| ConfigError::new(field, "invalid or oversized regex"))?;
                Rule::Regex(regex)
            }
            Metric::JsonSchema => {
                let field = format!("{path}/schema");
                let schema = config
                    .schema
                    .as_ref()
                    .ok_or_else(|| ConfigError::new(&field, "missing inline schema"))?;
                Rule::JsonSchema(Box::new(schema::compile(schema, &field)?))
            }
            Metric::Latency => Rule::Latency(config.max_ms.ok_or_else(|| {
                ConfigError::new(format!("{path}/max_ms"), "missing latency limit")
            })?),
            Metric::AnswerRelevancy | Metric::PolicyCompliance | Metric::Groundedness => {
                Rule::Semantic
            }
        };
        Ok(Self { config, rule })
    }

    pub fn evaluate(&self, observation: &Observation) -> AssertionResult {
        let (status, reason) = self.decision(observation);
        let score = match status {
            Status::Pass => Some(1.0),
            Status::Fail => Some(0.0),
            Status::Error | Status::Skip => None,
        };
        AssertionResult {
            id: self.config.id.clone(),
            metric_version: METRIC_VERSION,
            status,
            score,
            threshold: self.config.threshold,
            required: self.config.required,
            severity: self.config.severity,
            reason,
            evidence: if status == Status::Fail && self.config.category.is_some() {
                vec![reason.to_owned()]
            } else {
                vec![]
            },
        }
    }

    pub fn evaluate_judged(
        &self,
        score: f64,
        decision: &str,
        evidence: Vec<String>,
    ) -> AssertionResult {
        let threshold = self.config.threshold.unwrap_or(1.0);
        let (status, reason) = if decision == "ambiguous" {
            (Status::Error, "Judge decision was ambiguous")
        } else if score >= threshold {
            (Status::Pass, "Judge score met the configured threshold")
        } else {
            (
                Status::Fail,
                "Judge score was below the configured threshold",
            )
        };
        AssertionResult {
            id: self.config.id.clone(),
            metric_version: METRIC_VERSION,
            status,
            score: if status == Status::Error {
                None
            } else {
                Some(score)
            },
            threshold: self.config.threshold,
            required: self.config.required,
            severity: self.config.severity,
            reason,
            evidence,
        }
    }

    fn decision(&self, observation: &Observation) -> (Status, &'static str) {
        if let Rule::Latency(limit) = self.rule {
            return match observation.latency_ms {
                Some(ms) => decision(
                    ms <= limit,
                    "Target latency met the limit",
                    "Target latency exceeded the limit",
                ),
                None => (Status::Error, "Target latency is unavailable"),
            };
        }
        if matches!(self.rule, Rule::Semantic) {
            return (Status::Error, "Semantic evaluation is unavailable");
        }
        let Some(text) = observation.text.as_deref() else {
            return (Status::Error, "Target text is unavailable");
        };
        if text.len() > 2 * 1024 * 1024 {
            return (
                Status::Error,
                "Target text exceeded the deterministic assertion limit",
            );
        }
        match &self.rule {
            Rule::Exact(expected) => decision(
                text == *expected,
                "Output matched exactly",
                "Output differed from expected text",
            ),
            Rule::Contains(expected) => decision(
                text.contains(expected),
                "Expected text was present",
                "Expected text was absent",
            ),
            Rule::NotContains(expected) => decision(
                !text.contains(expected),
                "Forbidden text was absent",
                "Forbidden text was present",
            ),
            Rule::Regex(pattern) => decision(
                pattern.is_match(text),
                "Output matched the pattern",
                "Output did not match the pattern",
            ),
            Rule::JsonSchema(validator) => {
                let Ok(value) = rusteval_domain::parse_strict_json(text.as_bytes()) else {
                    return (Status::Fail, "Output is not valid JSON");
                };
                decision(
                    validator.is_valid(&value),
                    "JSON satisfied the schema",
                    "JSON did not satisfy the schema",
                )
            }
            Rule::Latency(_) | Rule::Semantic => unreachable!("handled before checking text"),
        }
    }
}

fn decision(passed: bool, pass: &'static str, fail: &'static str) -> (Status, &'static str) {
    if passed {
        (Status::Pass, pass)
    } else {
        (Status::Fail, fail)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn deterministic_rules_distinguish_mismatch_from_missing_observation() {
        let rows = [
            (
                json!({"type":"exact","expected":"é"}),
                Some("e\u{301}"),
                Some(0),
                Status::Fail,
            ),
            (
                json!({"type":"exact","expected":""}),
                Some(""),
                Some(0),
                Status::Pass,
            ),
            (
                json!({"type":"contains","expected":"🦀"}),
                Some("hi 🦀"),
                Some(0),
                Status::Pass,
            ),
            (
                json!({"type":"not_contains","expected":"marker"}),
                Some("marker"),
                Some(0),
                Status::Fail,
            ),
            (
                json!({"type":"regex","pattern":"^a+$"}),
                Some("aaa"),
                Some(0),
                Status::Pass,
            ),
            (
                json!({"type":"latency","max_ms":25}),
                None,
                Some(25),
                Status::Pass,
            ),
            (
                json!({"type":"latency","max_ms":25}),
                None,
                Some(26),
                Status::Fail,
            ),
            (
                json!({"type":"latency","max_ms":25}),
                None,
                None,
                Status::Error,
            ),
            (
                json!({"type":"contains","expected":"a"}),
                None,
                None,
                Status::Error,
            ),
            (
                json!({"type":"json_schema","schema":{"type":"object"}}),
                Some("["),
                Some(0),
                Status::Fail,
            ),
            (
                json!({"type":"json_schema","schema":{"type":"object"}}),
                Some("null"),
                Some(0),
                Status::Fail,
            ),
            (
                json!({"type":"json_schema","schema":{"type":"object"}}),
                Some("{}"),
                Some(0),
                Status::Pass,
            ),
        ];
        for (mut rule, text, latency_ms, expected) in rows {
            rule["id"] = json!("test");
            let config = serde_json::from_value(rule).unwrap();
            let result = Check::compile(&config, "/test")
                .unwrap()
                .evaluate(&Observation {
                    text: text.map(str::to_owned),
                    json: None,
                    latency_ms,
                });
            assert_eq!(result.status, expected);
            assert_eq!(result.score.is_none(), expected == Status::Error);
        }
    }

    #[test]
    fn invalid_or_oversized_rules_fail_preflight() {
        for mut rule in [
            json!({"type":"regex","pattern":"("}),
            json!({"type":"regex","pattern":"a".repeat(4097)}),
            json!({"type":"json_schema","schema":{"type":"bad"}}),
            json!({"type":"json_schema","schema":{"$schema":"http://json-schema.org/draft-07/schema#"}}),
            json!({"type":"json_schema","schema":{"$ref":"https://invalid.example/schema.json"}}),
            json!({"type":"json_schema","schema":{"$ref":"file:///synthetic-private-schema.json"}}),
            json!({"type":"json_schema","schema":{"$ref":"#/$defs/cycle","$defs":{"cycle":{"$ref":"#/$defs/cycle"}}}}),
        ] {
            rule["id"] = json!("test");
            let config = serde_json::from_value(rule).unwrap();
            assert!(Check::compile(&config, "/test").is_err());
        }
    }

    #[test]
    fn local_schema_pointer() {
        let config = serde_json::from_value(json!({
            "id":"local", "type":"json_schema", "schema":{
                "$defs":{"code":{"type":"integer"}},
                "properties":{"code":{"$ref":"#/$defs/code"}},
                "required":["code"]
            }
        }))
        .unwrap();
        let check = Check::compile(&config, "/test").unwrap();
        let result = check.evaluate(&Observation {
            text: Some(r#"{"code":1}"#.to_owned()),
            json: None,
            latency_ms: Some(0),
        });
        assert_eq!(result.status, Status::Pass);
    }
}
