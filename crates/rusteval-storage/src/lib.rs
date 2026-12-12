use rusqlite::{Connection, OptionalExtension, params};
use serde_json::Value;
use std::path::Path;

pub const SCHEMA_VERSION: i64 = 1;
const MIGRATION_0001: &str = include_str!("../migrations/0001_initial.sql");

#[derive(Debug)]
pub enum StoreError {
    Sql(rusqlite::Error),
    NewerSchema(i64),
    InvalidArtifact,
}
impl std::fmt::Display for StoreError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Sql(e) => write!(f, "database error: {e}"),
            Self::NewerSchema(v) => write!(
                f,
                "database schema {v} is newer than supported {SCHEMA_VERSION}"
            ),
            Self::InvalidArtifact => f.write_str("run artifact is invalid"),
        }
    }
}
impl std::error::Error for StoreError {}
impl From<rusqlite::Error> for StoreError {
    fn from(e: rusqlite::Error) -> Self {
        Self::Sql(e)
    }
}

pub struct Store {
    connection: Connection,
}
impl Store {
    pub fn open(path: impl AsRef<Path>) -> Result<Self, StoreError> {
        Self::from_connection(Connection::open(path)?)
    }
    pub fn memory() -> Result<Self, StoreError> {
        Self::from_connection(Connection::open_in_memory()?)
    }
    fn from_connection(connection: Connection) -> Result<Self, StoreError> {
        connection.pragma_update(None, "foreign_keys", "ON")?;
        let version: i64 = connection.pragma_query_value(None, "user_version", |r| r.get(0))?;
        if version > SCHEMA_VERSION {
            return Err(StoreError::NewerSchema(version));
        }
        if version == 0 {
            connection.execute_batch("BEGIN IMMEDIATE;")?;
            connection.execute_batch(MIGRATION_0001)?;
            connection.pragma_update(None, "user_version", SCHEMA_VERSION)?;
            connection.execute_batch("COMMIT;")?;
        }
        Ok(Self { connection })
    }
    pub fn save(&mut self, artifact: &Value) -> Result<(), StoreError> {
        let field = |name: &str| {
            artifact
                .get(name)
                .and_then(Value::as_str)
                .ok_or(StoreError::InvalidArtifact)
        };
        let run_id = field("run_id")?;
        let suite_id = field("suite_id")?;
        let status = field("status")?;
        let gate = artifact
            .get("gate")
            .and_then(|v| v.get("status"))
            .and_then(Value::as_str)
            .ok_or(StoreError::InvalidArtifact)?;
        let config_hash = field("config_hash")?;
        let engine_version = field("engine_version")?;
        let started_at = field("started_at")?;
        let ended_at = field("ended_at")?;
        let attempts = artifact
            .get("attempts")
            .and_then(Value::as_array)
            .ok_or(StoreError::InvalidArtifact)?;
        // Evidence can contain prompt or answer excerpts; keep measurements
        // and statuses but remove excerpts from the local history database.
        let mut persisted = artifact.clone();
        if let Some(xs) = persisted.get_mut("attempts").and_then(Value::as_array_mut) {
            for attempt in xs {
                if let Some(assertions) =
                    attempt.get_mut("assertions").and_then(Value::as_array_mut)
                {
                    for assertion in assertions {
                        assertion["evidence"] = Value::Array(Vec::new());
                    }
                }
            }
        }
        if let Some(xs) = persisted.get_mut("findings").and_then(Value::as_array_mut) {
            for finding in xs {
                finding["evidence"] = Value::Array(Vec::new());
            }
        }
        let tx = self.connection.transaction()?;
        tx.execute("INSERT INTO runs(id,suite_id,status,gate,config_hash,engine_version,started_at,ended_at,artifact_json) VALUES(?,?,?,?,?,?,?,?,?)",
            params![run_id, suite_id, status, gate, config_hash, engine_version, started_at, ended_at, persisted.to_string()])?;
        for attempt in attempts {
            let strf = |key: &str| {
                attempt
                    .get(key)
                    .and_then(Value::as_str)
                    .ok_or(StoreError::InvalidArtifact)
            };
            let case_id = strf("case_id")?;
            let target_id = strf("target_id")?;
            let attempt_status = strf("status")?;
            let repeat = attempt
                .get("repeat_index")
                .and_then(Value::as_u64)
                .ok_or(StoreError::InvalidArtifact)?;
            let repeat = i64::try_from(repeat).map_err(|_| StoreError::InvalidArtifact)?;
            let latency = attempt
                .get("latency_ms")
                .and_then(Value::as_u64)
                .map(i64::try_from)
                .transpose()
                .map_err(|_| StoreError::InvalidArtifact)?;
            tx.execute("INSERT INTO attempts(run_id,case_id,target_id,repeat_index,status,latency_ms) VALUES(?,?,?,?,?,?)", params![run_id,case_id,target_id,repeat,attempt_status,latency])?;
            let aid = tx.last_insert_rowid();
            let assertions = attempt
                .get("assertions")
                .and_then(Value::as_array)
                .ok_or(StoreError::InvalidArtifact)?;
            for assertion in assertions {
                let af = |key: &str| {
                    assertion
                        .get(key)
                        .and_then(Value::as_str)
                        .ok_or(StoreError::InvalidArtifact)
                };
                tx.execute("INSERT INTO assertion_results(attempt_id,assertion_id,metric_version,status,score,threshold,severity,evidence_json,reason) VALUES(?,?,?,?,?,?,?,?,?)", params![aid,af("id")?,af("metric_version")?,af("status")?,assertion.get("score").and_then(Value::as_f64),assertion.get("threshold").and_then(Value::as_f64),af("severity")?,"[]",af("reason")?])?;
            }
        }
        tx.commit()?;
        Ok(())
    }
    pub fn get(&self, run_id: &str) -> Result<Option<Value>, StoreError> {
        let value = self
            .connection
            .query_row("SELECT artifact_json FROM runs WHERE id=?", [run_id], |r| {
                r.get::<_, String>(0)
            })
            .optional()?;
        value
            .map(|text| serde_json::from_str(&text).map_err(|_| StoreError::InvalidArtifact))
            .transpose()
    }
    pub fn list(&self) -> Result<Vec<Value>, StoreError> {
        let mut statement = self
            .connection
            .prepare("SELECT artifact_json FROM runs ORDER BY started_at DESC, id DESC")?;
        let rows = statement.query_map([], |row| row.get::<_, String>(0))?;
        rows.map(|row| {
            let text = row?;
            serde_json::from_str(&text).map_err(|_| StoreError::InvalidArtifact)
        })
        .collect()
    }
    pub fn run_count(&self) -> Result<u64, StoreError> {
        Ok(self
            .connection
            .query_row("SELECT count(*) FROM runs", [], |r| r.get::<_, i64>(0))? as u64)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn migration_and_newer_schema_guard() {
        let s = Store::memory().unwrap();
        let version: i64 = s
            .connection
            .pragma_query_value(None, "user_version", |r| r.get(0))
            .unwrap();
        assert_eq!(version, 1);
        s.connection.pragma_update(None, "user_version", 2).unwrap();
        drop(s);
        let c = Connection::open_in_memory().unwrap();
        c.pragma_update(None, "user_version", 2).unwrap();
        assert!(matches!(
            Store::from_connection(c),
            Err(StoreError::NewerSchema(2))
        ));
    }
    #[test]
    fn invalid_artifact_does_not_write() {
        let mut s = Store::memory().unwrap();
        assert!(matches!(
            s.save(&Value::Null),
            Err(StoreError::InvalidArtifact)
        ));
        assert_eq!(s.run_count().unwrap(), 0);
    }
    #[test]
    fn fixture_run_round_trips_with_evidence_removed() {
        let mut s = Store::memory().unwrap();
        let v: Value = serde_json::from_str(include_str!(
            "../../../docs/testing/artifacts/passing-run.json"
        ))
        .unwrap();
        s.save(&v).unwrap();
        let got = s.get(v["run_id"].as_str().unwrap()).unwrap().unwrap();
        assert_eq!(got["gate"]["status"], "PASS");
        for attempt in got["attempts"].as_array().unwrap() {
            for assertion in attempt["assertions"].as_array().unwrap() {
                assert_eq!(assertion["evidence"], serde_json::json!([]));
            }
        }
        assert_eq!(s.run_count().unwrap(), 1);
    }
}
