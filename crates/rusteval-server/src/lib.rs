use axum::{
    Json, Router,
    body::Body,
    extract::{Path, Query, State},
    http::{HeaderMap, HeaderValue, StatusCode, header},
    response::{
        IntoResponse, Response, Sse,
        sse::{Event, KeepAlive},
    },
    routing::{get, post},
};
use rusteval_domain::validate_config;
use rusteval_engine::Plan;
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    path::Path as FsPath,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};
use tokio::sync::broadcast;
use tokio_stream::{StreamExt, wrappers::BroadcastStream};
use uuid::Uuid;

const DASHBOARD: &str = include_str!("../../../apps/dashboard/index.html");
const RESULT_SCHEMA: &str = include_str!("../../../specs/result.schema.json");
const MAX_MEMORY_RUNS: usize = 100;

#[derive(Clone)]
pub struct ServerState(Arc<Inner>);
struct Inner {
    expected_host: String,
    config: Arc<String>,
    sessions: Mutex<Session>,
    runs: Mutex<BTreeMap<String, Value>>,
    store: Option<Mutex<rusteval_storage::Store>>,
    running: AtomicBool,
    events: broadcast::Sender<String>,
}
struct Session {
    bootstrap_token: Option<String>,
    session_id: Option<String>,
    csrf: Option<String>,
}
struct RunGuard(Arc<Inner>);
impl Drop for RunGuard {
    fn drop(&mut self) {
        self.0.running.store(false, Ordering::Release);
    }
}

impl ServerState {
    pub fn new(
        expected_host: String,
        config: String,
        bootstrap_token: String,
        store: Option<rusteval_storage::Store>,
    ) -> Self {
        let (events, _) = broadcast::channel(128);
        Self(Arc::new(Inner {
            expected_host,
            config: Arc::new(config),
            sessions: Mutex::new(Session {
                bootstrap_token: Some(bootstrap_token),
                session_id: None,
                csrf: None,
            }),
            runs: Mutex::new(BTreeMap::new()),
            store: store.map(Mutex::new),
            running: AtomicBool::new(false),
            events,
        }))
    }
}

pub fn router(state: ServerState) -> Router {
    Router::new()
        .route("/", get(index))
        .route("/app.js", get(script))
        .route("/api/v1/health", get(health))
        .route("/api/v1/session/bootstrap", post(bootstrap))
        .route("/api/v1/runs", get(list_runs).post(create_run))
        .route("/api/v1/runs/{id}", get(get_run))
        .route("/api/v1/runs/{id}/report", get(report))
        .route("/api/v1/runs/events", get(events))
        .with_state(state)
}

async fn index(State(state): State<ServerState>, headers: HeaderMap) -> Response {
    if !host_ok(&state, &headers) {
        return StatusCode::MISDIRECTED_REQUEST.into_response();
    }
    let mut response = DASHBOARD.into_response();
    response.headers_mut().insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("text/html; charset=utf-8"),
    );
    response
        .headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    response.headers_mut().insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    response.headers_mut().insert(
        header::REFERRER_POLICY,
        HeaderValue::from_static("no-referrer"),
    );
    response.headers_mut().insert(header::CONTENT_SECURITY_POLICY, HeaderValue::from_static("default-src 'none'; script-src 'self'; style-src 'unsafe-inline'; connect-src 'self'; base-uri 'none'; frame-ancestors 'none'; form-action 'self'"));
    response
}

async fn script(State(state): State<ServerState>, headers: HeaderMap) -> Response {
    if !host_ok(&state, &headers) {
        return StatusCode::MISDIRECTED_REQUEST.into_response();
    }
    let mut response = include_str!("../../../apps/dashboard/app.js").into_response();
    response.headers_mut().insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("text/javascript; charset=utf-8"),
    );
    response
        .headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    response.headers_mut().insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    response
}

async fn health(State(state): State<ServerState>, headers: HeaderMap) -> Response {
    if !host_ok(&state, &headers) {
        return StatusCode::MISDIRECTED_REQUEST.into_response();
    }
    Json(json!({"status":"ok","schema_version":1})).into_response()
}

async fn bootstrap(
    State(state): State<ServerState>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> Response {
    if !host_ok(&state, &headers) || !origin_ok(&state, &headers) {
        return error(StatusCode::FORBIDDEN, "origin_denied");
    }
    let Some(token) = body.get("token").and_then(Value::as_str) else {
        return error(StatusCode::UNAUTHORIZED, "invalid_bootstrap");
    };
    let mut session = state.0.sessions.lock().expect("session lock");
    if session.bootstrap_token.as_deref() != Some(token) {
        return error(StatusCode::UNAUTHORIZED, "invalid_bootstrap");
    }
    session.bootstrap_token = None;
    let id = Uuid::new_v4().to_string();
    let csrf = Uuid::new_v4().to_string();
    session.session_id = Some(id.clone());
    session.csrf = Some(csrf.clone());
    let mut response = Json(json!({"csrf_token":csrf})).into_response();
    let cookie = format!("rusteval_session={id}; HttpOnly; SameSite=Strict; Path=/; Max-Age=28800");
    response.headers_mut().insert(
        header::SET_COOKIE,
        HeaderValue::from_str(&cookie).expect("safe cookie value"),
    );
    response
        .headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    response
}

async fn list_runs(State(state): State<ServerState>, headers: HeaderMap) -> Response {
    if !authorized(&state, &headers, false) {
        return error(StatusCode::UNAUTHORIZED, "session_required");
    }
    let stored = if let Some(store) = &state.0.store {
        match store.lock().expect("store lock").list() {
            Ok(rows) => rows,
            Err(_) => return error(StatusCode::INTERNAL_SERVER_ERROR, "history_unavailable"),
        }
    } else {
        state
            .0
            .runs
            .lock()
            .expect("runs lock")
            .values()
            .cloned()
            .collect()
    };
    let mut summaries = stored.iter().map(summary).collect::<Vec<_>>();
    summaries.sort_by(|a, b| b["started_at"].as_str().cmp(&a["started_at"].as_str()));
    Json(json!({"runs":summaries})).into_response()
}

async fn get_run(
    State(state): State<ServerState>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Response {
    if !authorized(&state, &headers, false) {
        return error(StatusCode::UNAUTHORIZED, "session_required");
    }
    let run = state.0.runs.lock().expect("runs lock").get(&id).cloned();
    let run = run.or_else(|| {
        state
            .0
            .store
            .as_ref()
            .and_then(|s| s.lock().ok()?.get(&id).ok().flatten())
    });
    match run {
        Some(run) => Json(run).into_response(),
        None => error(StatusCode::NOT_FOUND, "run_not_found"),
    }
}

async fn report(
    State(state): State<ServerState>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Query(query): Query<BTreeMap<String, String>>,
) -> Response {
    if !authorized(&state, &headers, false) {
        return error(StatusCode::UNAUTHORIZED, "session_required");
    }
    let run = state.0.runs.lock().expect("runs lock").get(&id).cloned();
    let run = run.or_else(|| {
        state
            .0
            .store
            .as_ref()
            .and_then(|s| s.lock().ok()?.get(&id).ok().flatten())
    });
    let Some(run) = run else {
        return error(StatusCode::NOT_FOUND, "run_not_found");
    };
    let format = match query.get("format").map(String::as_str).unwrap_or("json") {
        "json" => rusteval_report::Format::Json,
        "junit" => rusteval_report::Format::Junit,
        "html" => rusteval_report::Format::Html,
        _ => return error(StatusCode::BAD_REQUEST, "unsupported_format"),
    };
    let output = match rusteval_report::render(&run, format) {
        Ok(text) => text,
        Err(_) => return error(StatusCode::INTERNAL_SERVER_ERROR, "report_unavailable"),
    };
    let mime = match format {
        rusteval_report::Format::Json => "application/json",
        rusteval_report::Format::Junit => "application/xml; charset=utf-8",
        rusteval_report::Format::Html => "text/html; charset=utf-8",
    };
    let mut response = Response::new(Body::from(output));
    *response.status_mut() = StatusCode::OK;
    response
        .headers_mut()
        .insert(header::CONTENT_TYPE, HeaderValue::from_static(mime));
    response.headers_mut().insert(
        header::CONTENT_DISPOSITION,
        HeaderValue::from_static("attachment"),
    );
    response
}

async fn create_run(State(state): State<ServerState>, headers: HeaderMap) -> Response {
    if !authorized(&state, &headers, true) {
        return error(StatusCode::FORBIDDEN, "csrf_or_session_invalid");
    }
    if state
        .0
        .running
        .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
        .is_err()
    {
        return error(StatusCode::TOO_MANY_REQUESTS, "run_in_progress");
    }
    let config = Arc::clone(&state.0.config);
    let busy = Arc::clone(&state.0);
    let result = tokio::task::spawn_blocking(move || {
        let _run_guard = RunGuard(busy);
        let validated = validate_config(&config).map_err(|_| "config_invalid")?;
        let plan = Plan::prepare(&validated).map_err(|_| "plan_invalid")?;
        if !plan.offline_runnable() {
            return Err("offline_fixture_only");
        }
        let id = Uuid::new_v4().to_string();
        let run = plan.run(id.clone(), now(), now).map_err(|_| "run_failed")?;
        serde_json::to_value(run).map_err(|_| "run_failed")
    })
    .await;
    let run = match result {
        Ok(Ok(value)) => value,
        Ok(Err(code)) => return error(StatusCode::UNPROCESSABLE_ENTITY, code),
        Err(_) => return error(StatusCode::INTERNAL_SERVER_ERROR, "run_failed"),
    };
    let schema: Value = serde_json::from_str(RESULT_SCHEMA).expect("checked-in schema is JSON");
    let validator = jsonschema::draft202012::options()
        .should_validate_formats(true)
        .build(&schema)
        .expect("checked-in schema valid");
    if !validator.is_valid(&run) {
        return error(StatusCode::INTERNAL_SERVER_ERROR, "result_contract_invalid");
    }
    let id = run["run_id"].as_str().unwrap_or_default().to_owned();
    if let Some(store) = &state.0.store
        && store.lock().expect("store lock").save(&run).is_err()
    {
        return error(StatusCode::INTERNAL_SERVER_ERROR, "history_write_failed");
    }
    let _ = state
        .0
        .events
        .send(json!({"type":"run.completed","run_id":id,"gate":run["gate"]["status"]}).to_string());
    let mut runs = state.0.runs.lock().expect("runs lock");
    runs.insert(id.clone(), run.clone());
    if runs.len() > MAX_MEMORY_RUNS
        && let Some(oldest) = runs
            .iter()
            .min_by_key(|(_, value)| value["started_at"].as_str())
            .map(|(id, _)| id.clone())
    {
        runs.remove(&oldest);
    }
    drop(runs);
    (StatusCode::CREATED, Json(run)).into_response()
}

async fn events(State(state): State<ServerState>, headers: HeaderMap) -> Response {
    if !authorized(&state, &headers, false) {
        return error(StatusCode::UNAUTHORIZED, "session_required");
    }
    let receiver = state.0.events.subscribe();
    let stream = BroadcastStream::new(receiver).filter_map(|item| {
        item.ok()
            .map(|data| Ok::<Event, std::convert::Infallible>(Event::default().data(data)))
    });
    Sse::new(stream)
        .keep_alive(
            KeepAlive::new()
                .interval(Duration::from_secs(20))
                .text("keep-alive"),
        )
        .into_response()
}

fn now() -> String {
    time::OffsetDateTime::now_utc()
        .format(&time::format_description::well_known::Rfc3339)
        .expect("RFC3339")
}
fn summary(run: &Value) -> Value {
    json!({"run_id":run["run_id"],"suite_id":run["suite_id"],"status":run["status"],"gate":run["gate"],"started_at":run["started_at"],"counts":run["counts"],"pass_rate":run["pass_rate"]})
}
fn host_ok(state: &ServerState, headers: &HeaderMap) -> bool {
    headers.get(header::HOST).and_then(|x| x.to_str().ok()) == Some(state.0.expected_host.as_str())
}
fn origin_ok(state: &ServerState, headers: &HeaderMap) -> bool {
    headers.get(header::ORIGIN).and_then(|x| x.to_str().ok())
        == Some(format!("http://{}", state.0.expected_host).as_str())
}
fn authorized(state: &ServerState, headers: &HeaderMap, mutating: bool) -> bool {
    if !host_ok(state, headers) || (mutating && !origin_ok(state, headers)) {
        return false;
    }
    let cookie = headers
        .get(header::COOKIE)
        .and_then(|x| x.to_str().ok())
        .unwrap_or_default();
    let id = cookie
        .split(';')
        .map(str::trim)
        .find_map(|c| c.strip_prefix("rusteval_session="));
    let session = state.0.sessions.lock().expect("session lock");
    if id != session.session_id.as_deref() || id.is_none() {
        return false;
    }
    if mutating {
        headers.get("x-csrf-token").and_then(|x| x.to_str().ok()) == session.csrf.as_deref()
    } else {
        true
    }
}
fn error(status: StatusCode, code: &str) -> Response {
    (
        status,
        Json(json!({"error":{"code":code,"message":"Request could not be completed"}})),
    )
        .into_response()
}

pub async fn serve(
    address: std::net::SocketAddr,
    config: String,
    database: Option<&FsPath>,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    if !address.ip().is_loopback() {
        return Err("RustEval server must bind to a loopback address".into());
    }
    let validated = validate_config(&config)?;
    let plan = Plan::prepare(&validated)?;
    if !plan.offline_runnable() {
        return Err("dashboard accepts fixture-only suites in this milestone".into());
    }
    let listener = tokio::net::TcpListener::bind(address).await?;
    let local = listener.local_addr()?;
    let token = Uuid::new_v4().to_string();
    let host = local.to_string();
    let store = database.map(rusteval_storage::Store::open).transpose()?;
    let state = ServerState::new(host.clone(), config, token.clone(), store);
    eprintln!("RustEval local dashboard: http://{host}/#{token}");
    eprintln!(
        "One-time link; keep this terminal private. No remote targets or judges are enabled."
    );
    axum::serve(listener, router(state)).await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::{body::to_bytes, http::Request};
    use tower::ServiceExt;
    fn app() -> (Router, String) {
        let state = ServerState::new(
            "127.0.0.1:4100".into(),
            include_str!("../../../examples/rusteval.yaml").into(),
            "one-use-token".into(),
            None,
        );
        (router(state), "127.0.0.1:4100".into())
    }
    fn request(method: &str, uri: &str, host: &str) -> Request<Body> {
        Request::builder()
            .method(method)
            .uri(uri)
            .header(header::HOST, host)
            .body(Body::empty())
            .unwrap()
    }
    #[tokio::test]
    async fn host_header_is_pinned_to_bound_origin() {
        let (app, _) = app();
        let r = app
            .oneshot(request("GET", "/api/v1/health", "evil.example"))
            .await
            .unwrap();
        assert_eq!(r.status(), StatusCode::MISDIRECTED_REQUEST);
    }
    #[tokio::test]
    async fn bootstrap_is_single_use_and_origin_bound() {
        let (app, _) = app();
        let req = |origin: &str| {
            Request::builder()
                .method("POST")
                .uri("/api/v1/session/bootstrap")
                .header(header::HOST, "127.0.0.1:4100")
                .header(header::ORIGIN, origin)
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(r#"{"token":"one-use-token"}"#))
                .unwrap()
        };
        let denied = app
            .clone()
            .oneshot(req("http://evil.example"))
            .await
            .unwrap();
        assert_eq!(denied.status(), StatusCode::FORBIDDEN);
        let ok = app
            .clone()
            .oneshot(req("http://127.0.0.1:4100"))
            .await
            .unwrap();
        assert_eq!(ok.status(), StatusCode::OK);
        let again = app.oneshot(req("http://127.0.0.1:4100")).await.unwrap();
        assert_eq!(again.status(), StatusCode::UNAUTHORIZED);
    }
    #[tokio::test]
    async fn mutation_needs_csrf_even_with_session() {
        let (_app, _) = app();
        let state = ServerState::new(
            "127.0.0.1:4100".into(),
            include_str!("../../../examples/rusteval.yaml").into(),
            "x".into(),
            None,
        );
        {
            let mut s = state.0.sessions.lock().unwrap();
            s.session_id = Some("session".into());
            s.csrf = Some("csrf".into());
        }
        let app = router(state);
        let req = Request::builder()
            .method("POST")
            .uri("/api/v1/runs")
            .header(header::HOST, "127.0.0.1:4100")
            .header(header::ORIGIN, "http://127.0.0.1:4100")
            .header(header::COOKIE, "rusteval_session=session")
            .body(Body::empty())
            .unwrap();
        let r = app.oneshot(req).await.unwrap();
        assert_eq!(r.status(), StatusCode::FORBIDDEN);
    }

    #[tokio::test]
    async fn session_run_history_and_report_round_trip() {
        let (app, _) = app();
        let bootstrap = Request::builder()
            .method("POST")
            .uri("/api/v1/session/bootstrap")
            .header(header::HOST, "127.0.0.1:4100")
            .header(header::ORIGIN, "http://127.0.0.1:4100")
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(r#"{"token":"one-use-token"}"#))
            .unwrap();
        let response = app.clone().oneshot(bootstrap).await.unwrap();
        let cookie = response.headers()[header::SET_COOKIE]
            .to_str()
            .unwrap()
            .split(';')
            .next()
            .unwrap()
            .to_owned();
        let bytes = to_bytes(response.into_body(), 4096).await.unwrap();
        let csrf: String = serde_json::from_slice::<Value>(&bytes).unwrap()["csrf_token"]
            .as_str()
            .unwrap()
            .to_owned();
        let run_req = Request::builder()
            .method("POST")
            .uri("/api/v1/runs")
            .header(header::HOST, "127.0.0.1:4100")
            .header(header::ORIGIN, "http://127.0.0.1:4100")
            .header(header::COOKIE, &cookie)
            .header("x-csrf-token", csrf)
            .body(Body::empty())
            .unwrap();
        let run_response = app.clone().oneshot(run_req).await.unwrap();
        assert_eq!(run_response.status(), StatusCode::CREATED);
        let run: Value = serde_json::from_slice(
            &to_bytes(run_response.into_body(), 2 * 1024 * 1024)
                .await
                .unwrap(),
        )
        .unwrap();
        let id = run["run_id"].as_str().unwrap();
        let list = Request::builder()
            .uri("/api/v1/runs")
            .header(header::HOST, "127.0.0.1:4100")
            .header(header::COOKIE, &cookie)
            .body(Body::empty())
            .unwrap();
        let response = app.clone().oneshot(list).await.unwrap();
        let body = to_bytes(response.into_body(), 64 * 1024).await.unwrap();
        assert_eq!(
            serde_json::from_slice::<Value>(&body).unwrap()["runs"]
                .as_array()
                .unwrap()
                .len(),
            1
        );
        let export = Request::builder()
            .uri(format!("/api/v1/runs/{id}/report?format=junit"))
            .header(header::HOST, "127.0.0.1:4100")
            .header(header::COOKIE, &cookie)
            .body(Body::empty())
            .unwrap();
        let response = app.oneshot(export).await.unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(
            response.headers()[header::CONTENT_TYPE],
            "application/xml; charset=utf-8"
        );
    }

    #[tokio::test]
    async fn sse_delivers_new_bounded_event_to_session() {
        let state = ServerState::new(
            "127.0.0.1:4100".into(),
            include_str!("../../../examples/rusteval.yaml").into(),
            "token".into(),
            None,
        );
        {
            let mut session = state.0.sessions.lock().unwrap();
            session.session_id = Some("session".into());
        }
        let app = router(state.clone());
        let request = Request::builder()
            .uri("/api/v1/runs/events")
            .header(header::HOST, "127.0.0.1:4100")
            .header(header::COOKIE, "rusteval_session=session")
            .body(Body::empty())
            .unwrap();
        let response = app.oneshot(request).await.unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        assert!(
            response
                .headers()
                .get(header::ACCESS_CONTROL_ALLOW_ORIGIN)
                .is_none()
        );
        let mut stream = response.into_body().into_data_stream();
        state
            .0
            .events
            .send(r#"{"type":"run.completed","run_id":"fixture"}"#.into())
            .unwrap();
        let frame = tokio::time::timeout(Duration::from_secs(1), stream.next())
            .await
            .unwrap()
            .unwrap()
            .unwrap();
        assert!(String::from_utf8_lossy(&frame).contains("run.completed"));
    }

    #[tokio::test]
    async fn server_rejects_non_loopback_bind_before_listening() {
        let result = serve(
            "0.0.0.0:0".parse().unwrap(),
            include_str!("../../../examples/rusteval.yaml").into(),
            None,
        )
        .await;
        assert!(result.is_err());
    }
}
