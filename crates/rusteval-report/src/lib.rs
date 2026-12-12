use serde_json::Value;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Format {
    Json,
    Junit,
    Html,
}

pub fn render(value: &Value, format: Format) -> Result<String, &'static str> {
    match format {
        Format::Json => serde_json::to_string_pretty(value).map_err(|_| "invalid JSON"),
        Format::Junit => junit(value),
        Format::Html => html(value),
    }
}
fn txt<'a>(v: &'a Value, path: &[&str]) -> &'a str {
    let mut n = v;
    for p in path {
        n = &n[*p];
    }
    n.as_str().unwrap_or("")
}
fn junit(v: &Value) -> Result<String, &'static str> {
    let attempts = v
        .get("attempts")
        .and_then(Value::as_array)
        .ok_or("missing attempts")?;
    let mut failures = 0;
    let mut errors = 0;
    let mut skipped = 0;
    let mut cases = String::new();
    for a in attempts {
        let id = format!(
            "{}/{}#{}",
            a["case_id"].as_str().unwrap_or(""),
            a["target_id"].as_str().unwrap_or(""),
            a["repeat_index"].as_u64().unwrap_or(0)
        );
        let status = a["status"].as_str().unwrap_or("");
        let assertion_failures = a["assertions"]
            .as_array()
            .map(|xs| xs.iter().filter(|x| x["status"] == "FAIL").count())
            .unwrap_or(0);
        let assertion_errors = a["assertions"]
            .as_array()
            .map(|xs| xs.iter().filter(|x| x["status"] == "ERROR").count())
            .unwrap_or(0);
        let assertion_skips = a["assertions"]
            .as_array()
            .map(|xs| xs.iter().filter(|x| x["status"] == "SKIP").count())
            .unwrap_or(0);
        if status == "FAIL" || assertion_failures > 0 {
            failures += 1;
        } else if status == "ERROR" || assertion_errors > 0 {
            errors += 1;
        } else if status == "SKIP" || assertion_skips > 0 {
            skipped += 1;
        }
        cases.push_str(&format!(
            "<testcase classname=\"{}\" name=\"{}\" time=\"{}\">",
            esc(txt(v, &["suite_id"])),
            esc(&id),
            a["latency_ms"].as_u64().unwrap_or(0) as f64 / 1000.0
        ));
        let outcome = if status == "FAIL" || assertion_failures > 0 {
            "<failure message=\"assertion failed\"/>"
        } else if status == "ERROR" || assertion_errors > 0 {
            "<error message=\"evaluation error\"/>"
        } else if status == "SKIP" || assertion_skips > 0 {
            "<skipped/>"
        } else {
            ""
        };
        cases.push_str(outcome);
        cases.push_str("</testcase>");
    }
    let n = attempts.len();
    Ok(format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?><testsuite name=\"{}\" tests=\"{n}\" failures=\"{failures}\" errors=\"{errors}\" skipped=\"{skipped}\">{cases}</testsuite>",
        esc(txt(v, &["suite_id"]))
    ))
}
fn html(v: &Value) -> Result<String, &'static str> {
    let attempts = v
        .get("attempts")
        .and_then(Value::as_array)
        .ok_or("missing attempts")?;
    let mut rows = String::new();
    for a in attempts {
        rows.push_str(&format!(
            "<tr><td>{}</td><td>{}</td><td>{}</td></tr>",
            esc(a["case_id"].as_str().unwrap_or("")),
            esc(a["target_id"].as_str().unwrap_or("")),
            esc(a["status"].as_str().unwrap_or(""))
        ));
    }
    Ok(format!(
        "<!doctype html><html lang=\"en\"><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width\"><title>RustEval report</title><style>body{{font:16px system-ui;max-width:960px;margin:3rem auto;padding:0 1rem;color:#18302a}}table{{border-collapse:collapse;width:100%}}td,th{{text-align:left;padding:.6rem;border-bottom:1px solid #ccd5d0}}</style><h1>RustEval run report</h1><p>Suite: {}</p><p>Gate: {}</p><table><thead><tr><th>Case</th><th>Target</th><th>Status</th></tr></thead><tbody>{rows}</tbody></table></html>",
        esc(txt(v, &["suite_id"])),
        esc(txt(v, &["gate", "status"]))
    ))
}
fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}

#[derive(Debug, PartialEq)]
pub struct Delta {
    pub added: usize,
    pub removed: usize,
    pub changed: usize,
    pub baseline_pass_rate: f64,
    pub current_pass_rate: f64,
}
pub fn compare(baseline: &Value, current: &Value) -> Result<Delta, &'static str> {
    for key in ["suite_id", "manifest"] {
        if baseline.get(key) != current.get(key) {
            return Err("baseline cohort mismatch");
        }
    }
    let key = |a: &Value| format!("{}|{}|{}", a["case_id"], a["target_id"], a["repeat_index"]);
    let map = |v: &Value| -> Result<std::collections::BTreeMap<String, String>, &'static str> {
        Ok(v["attempts"]
            .as_array()
            .ok_or("missing attempts")?
            .iter()
            .map(|a| (key(a), a["status"].as_str().unwrap_or("").to_owned()))
            .collect())
    };
    let b = map(baseline)?;
    let c = map(current)?;
    let added = c.keys().filter(|k| !b.contains_key(*k)).count();
    let removed = b.keys().filter(|k| !c.contains_key(*k)).count();
    let changed = c
        .iter()
        .filter(|(k, s)| b.get(*k).is_some_and(|old| old != *s))
        .count();
    let rate = |m: &std::collections::BTreeMap<String, String>| {
        if m.is_empty() {
            0.0
        } else {
            m.values().filter(|s| *s == "PASS").count() as f64 / m.len() as f64
        }
    };
    Ok(Delta {
        added,
        removed,
        changed,
        baseline_pass_rate: rate(&b),
        current_pass_rate: rate(&c),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn html_escapes_untrusted_text() {
        let v = serde_json::json!({"suite_id":"<bad>","gate":{"status":"FAIL"},"attempts":[{"case_id":"<script>","target_id":"t","status":"FAIL"}]});
        let s = html(&v).unwrap();
        assert!(!s.contains("<script>"));
        assert!(s.contains("&lt;script&gt;"));
    }
    #[test]
    fn json_and_junit_golden_output() {
        let v = serde_json::json!({"suite_id":"suite-a","gate":{"status":"PASS"},"attempts":[{"case_id":"case-a","target_id":"fixture","repeat_index":0,"status":"PASS","latency_ms":5,"assertions":[]}]});
        assert_eq!(
            render(&v, Format::Json).unwrap(),
            serde_json::to_string_pretty(&v).unwrap()
        );
        assert_eq!(
            render(&v, Format::Junit).unwrap(),
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?><testsuite name=\"suite-a\" tests=\"1\" failures=\"0\" errors=\"0\" skipped=\"0\"><testcase classname=\"suite-a\" name=\"case-a/fixture#0\" time=\"0.005\"></testcase></testsuite>"
        );
        assert_eq!(
            render(&v, Format::Html).unwrap(),
            "<!doctype html><html lang=\"en\"><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width\"><title>RustEval report</title><style>body{font:16px system-ui;max-width:960px;margin:3rem auto;padding:0 1rem;color:#18302a}table{border-collapse:collapse;width:100%}td,th{text-align:left;padding:.6rem;border-bottom:1px solid #ccd5d0}</style><h1>RustEval run report</h1><p>Suite: suite-a</p><p>Gate: PASS</p><table><thead><tr><th>Case</th><th>Target</th><th>Status</th></tr></thead><tbody><tr><td>case-a</td><td>fixture</td><td>PASS</td></tr></tbody></table></html>"
        );
    }
    #[test]
    fn baseline_checks_cohort_and_tracks_change() {
        let b = serde_json::json!({"suite_id":"s","manifest":{},"attempts":[{"case_id":"c","target_id":"t","repeat_index":0,"status":"PASS"}]});
        let mut c = b.clone();
        c["attempts"][0]["status"] = Value::String("FAIL".into());
        let d = compare(&b, &c).unwrap();
        assert_eq!(d.changed, 1);
        assert_eq!(d.current_pass_rate, 0.0);
        c["manifest"] = serde_json::json!({"metric_version":"2"});
        assert_eq!(compare(&b, &c), Err("baseline cohort mismatch"));
    }
}
