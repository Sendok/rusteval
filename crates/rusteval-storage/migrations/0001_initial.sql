CREATE TABLE runs(
    id TEXT PRIMARY KEY NOT NULL,
    suite_id TEXT NOT NULL,
    status TEXT NOT NULL,
    gate TEXT NOT NULL,
    config_hash TEXT NOT NULL,
    engine_version TEXT NOT NULL,
    started_at TEXT NOT NULL,
    ended_at TEXT NOT NULL,
    artifact_json TEXT NOT NULL
);
CREATE TABLE attempts(
    id INTEGER PRIMARY KEY,
    run_id TEXT NOT NULL REFERENCES runs(id) ON DELETE CASCADE,
    case_id TEXT NOT NULL,
    target_id TEXT NOT NULL,
    repeat_index INTEGER NOT NULL,
    status TEXT NOT NULL,
    latency_ms INTEGER,
    UNIQUE(run_id,case_id,target_id,repeat_index)
);
CREATE TABLE assertion_results(
    id INTEGER PRIMARY KEY,
    attempt_id INTEGER NOT NULL REFERENCES attempts(id) ON DELETE CASCADE,
    assertion_id TEXT NOT NULL,
    metric_version TEXT NOT NULL,
    status TEXT NOT NULL,
    score REAL,
    threshold REAL,
    severity TEXT NOT NULL,
    evidence_json TEXT NOT NULL,
    reason TEXT NOT NULL
);
CREATE INDEX attempts_run_status ON attempts(run_id,status);
