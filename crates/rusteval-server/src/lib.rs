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
use rusteval_engine::{Plan, RunOptions};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, VecDeque},
    path::Path as FsPath,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering},
    },
    time::{Duration, Instant},
};
use tokio::sync::{broadcast, mpsc};
use tokio_stream::{StreamExt, wrappers::ReceiverStream};
use uuid::Uuid;

const DASHBOARD: &str = include_str!("../../../apps/dashboard/index.html");
const RESULT_SCHEMA: &str = include_str!("../../../specs/result.schema.json");
const MAX_MEMORY_RUNS: usize = 100;
const EVENT_HISTORY_CAPACITY: usize = 128;
const MAX_EVENT_STREAMS: usize = 8;
const SESSION_TTL: Duration = Duration::from_secs(8 * 60 * 60);

#[derive(Clone)]
pub struct ServerState(Arc<Inner>);
struct Inner {
    expected_host: String,
    config: Arc<String>,
    sessions: Mutex<Session>,
    runs: Mutex<BTreeMap<String, Value>>,
    store: Option<Mutex<rusteval_storage::Store>>,
    running: AtomicBool,
    cancel: Mutex<Option<Arc<AtomicBool>>>,
    next_event_id: AtomicU64,
    event_history: Mutex<VecDeque<ServerEvent>>,
    active_event_streams: AtomicUsize,
    events: broadcast::Sender<ServerEvent>,
}
struct Session {
    bootstrap_token: Option<String>,
    session_id: Option<String>,
    csrf: Option<String>,
    expires_at: Option<Instant>,
}
#[derive(Clone)]
struct ServerEvent {
    id: u64,
    data: String,
}
struct RunGuard {
    inner: Arc<Inner>,
    cancellation: Arc<AtomicBool>,
}
struct EventStreamGuard(Arc<Inner>);
impl Drop for EventStreamGuard {
    fn drop(&mut self) {
        self.0.active_event_streams.fetch_sub(1, Ordering::AcqRel);
    }
}
impl Drop for RunGuard {
    fn drop(&mut self) {
        let mut cancel = self.inner.cancel.lock().expect("cancel lock");
        if cancel
            .as_ref()
            .is_some_and(|active| Arc::ptr_eq(active, &self.cancellation))
        {
            *cancel = None;
        }
        self.inner.running.store(false, Ordering::Release);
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
                expires_at: None,
            }),
            runs: Mutex::new(BTreeMap::new()),
            store: store.map(Mutex::new),
            running: AtomicBool::new(false),
            cancel: Mutex::new(None),
            next_event_id: AtomicU64::new(0),
            event_history: Mutex::new(VecDeque::with_capacity(EVENT_HISTORY_CAPACITY)),
            active_event_streams: AtomicUsize::new(0),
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
        .route("/api/v1/runs/cancel", post(cancel_run))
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
    session.expires_at = Some(Instant::now() + SESSION_TTL);
    let mut response = Json(json!({"csrf_token":csrf})).into_response();
    let cookie = format!(
        "rusteval_session={id}; HttpOnly; SameSite=Strict; Path=/; Max-Age={}",
        SESSION_TTL.as_secs()
    );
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
    let cancellation = Arc::new(AtomicBool::new(false));
    *state.0.cancel.lock().expect("cancel lock") = Some(Arc::clone(&cancellation));
    let config = Arc::clone(&state.0.config);
    let busy = Arc::clone(&state.0);
    let worker_cancellation = Arc::clone(&cancellation);
    let result = tokio::task::spawn_blocking(move || {
        let _run_guard = RunGuard {
            inner: busy,
            cancellation: worker_cancellation.clone(),
        };
        let validated = validate_config(&config).map_err(|_| "config_invalid")?;
        let plan = Plan::prepare(&validated).map_err(|_| "plan_invalid")?;
        if !plan.offline_runnable() {
            return Err("offline_fixture_only");
        }
        let id = Uuid::new_v4().to_string();
        let run = plan
            .run_with_cancel(
                id.clone(),
                now(),
                now,
                RunOptions {
                    approved_origins: &[],
                    approved_judge_origins: &[],
                    allow_local: false,
                },
                &worker_cancellation,
            )
            .map_err(|_| "run_failed")?;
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
    publish_event(
        &state.0,
        json!({"type":"run.completed","run_id":id,"gate":run["gate"]["status"]}),
    );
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

async fn cancel_run(State(state): State<ServerState>, headers: HeaderMap) -> Response {
    if !authorized(&state, &headers, true) {
        return error(StatusCode::FORBIDDEN, "csrf_or_session_invalid");
    }
    let cancellation = state.0.cancel.lock().expect("cancel lock").clone();
    if !state.0.running.load(Ordering::Acquire) {
        return error(StatusCode::CONFLICT, "no_run_in_progress");
    }
    let Some(cancellation) = cancellation else {
        return error(StatusCode::CONFLICT, "no_run_in_progress");
    };
    cancellation.store(true, Ordering::Release);
    (
        StatusCode::ACCEPTED,
        Json(json!({"status":"cancellation_requested"})),
    )
        .into_response()
}

async fn events(State(state): State<ServerState>, headers: HeaderMap) -> Response {
    if !authorized(&state, &headers, false) {
        return error(StatusCode::UNAUTHORIZED, "session_required");
    }
    let last_id = match headers.get("last-event-id") {
        None => None,
        Some(value) => match value
            .to_str()
            .ok()
            .filter(|text| text.len() <= 20)
            .and_then(|text| text.parse::<u64>().ok())
        {
            Some(id) => Some(id),
            None => return error(StatusCode::BAD_REQUEST, "invalid_event_id"),
        },
    };
    let Some(expiry) = state.0.sessions.lock().expect("session lock").expires_at else {
        return error(StatusCode::UNAUTHORIZED, "session_required");
    };
    if state
        .0
        .active_event_streams
        .fetch_update(Ordering::AcqRel, Ordering::Acquire, |current| {
            (current < MAX_EVENT_STREAMS).then_some(current + 1)
        })
        .is_err()
    {
        return error(StatusCode::TOO_MANY_REQUESTS, "too_many_event_streams");
    }
    let receiver = state.0.events.subscribe();
    let (replay, last_sent) = replay_events(&state.0, last_id);
    let (sender, receiver_stream) = mpsc::channel(16);
    let inner = Arc::clone(&state.0);
    let stream_guard = EventStreamGuard(Arc::clone(&inner));
    tokio::spawn(async move {
        forward_events(
            inner,
            receiver,
            sender,
            replay,
            last_sent,
            expiry,
            stream_guard,
        )
        .await;
    });
    let stream = ReceiverStream::new(receiver_stream).map(|item| {
        Ok::<Event, std::convert::Infallible>(
            Event::default().id(item.id.to_string()).data(item.data),
        )
    });
    Sse::new(stream)
        .keep_alive(
            KeepAlive::new()
                .interval(Duration::from_secs(20))
                .text("keep-alive"),
        )
        .into_response()
}

fn publish_event(inner: &Inner, value: Value) {
    let mut history = inner.event_history.lock().expect("event history lock");
    let id = inner.next_event_id.fetch_add(1, Ordering::Relaxed) + 1;
    let event = ServerEvent {
        id,
        data: value.to_string(),
    };
    if history.len() == EVENT_HISTORY_CAPACITY {
        history.pop_front();
    }
    history.push_back(event.clone());
    let _ = inner.events.send(event);
}

fn replay_events(inner: &Inner, requested: Option<u64>) -> (Vec<ServerEvent>, u64) {
    let history = inner.event_history.lock().expect("event history lock");
    let latest = history.back().map_or(0, |event| event.id);
    let oldest = history
        .front()
        .map_or_else(|| latest.saturating_add(1), |event| event.id);
    if let Some(request_id) = requested
        && (request_id > latest || request_id.saturating_add(1) < oldest)
    {
        let reset = ServerEvent {
            id: latest,
            data: json!({
                "type":"stream.reset",
                "reason":"history_gap",
                "oldest_event_id":oldest,
                "latest_event_id":latest
            })
            .to_string(),
        };
        return (vec![reset], request_id);
    }
    let baseline = requested.unwrap_or(0);
    let replay = history
        .iter()
        .filter(|event| event.id > baseline)
        .cloned()
        .collect::<Vec<_>>();
    let last_sent = replay.last().map_or(baseline, |event| event.id);
    (replay, last_sent)
}

async fn forward_events(
    inner: Arc<Inner>,
    mut source: broadcast::Receiver<ServerEvent>,
    sender: mpsc::Sender<ServerEvent>,
    replay: Vec<ServerEvent>,
    mut last_sent: u64,
    expiry: Instant,
    _stream_guard: EventStreamGuard,
) {
    let expiration = tokio::time::Instant::from_std(expiry);
    let expiration_sleep = tokio::time::sleep_until(expiration);
    tokio::pin!(expiration_sleep);
    for event in replay {
        if !send_before_expiry(&sender, event.clone(), expiry).await {
            return;
        }
        last_sent = event.id;
    }
    loop {
        let received = tokio::select! {
            _ = &mut expiration_sleep => break,
            _ = sender.closed() => break,
            event = source.recv() => event,
        };
        let event = match received {
            Err(broadcast::error::RecvError::Closed) => break,
            Ok(event) => event,
            Err(broadcast::error::RecvError::Lagged(_)) => {
                let (replay, latest) = replay_events(&inner, Some(last_sent));
                for event in replay {
                    if !send_before_expiry(&sender, event.clone(), expiry).await {
                        return;
                    }
                    last_sent = event.id;
                }
                last_sent = last_sent.max(latest);
                continue;
            }
        };
        if event.id <= last_sent {
            continue;
        }
        if !send_before_expiry(&sender, event.clone(), expiry).await {
            break;
        }
        last_sent = event.id;
    }
}

async fn send_before_expiry(
    sender: &mpsc::Sender<ServerEvent>,
    event: ServerEvent,
    expiry: Instant,
) -> bool {
    tokio::time::timeout(
        expiry.saturating_duration_since(Instant::now()),
        sender.send(event),
    )
    .await
    .is_ok_and(|result| result.is_ok())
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
    let mut session = state.0.sessions.lock().expect("session lock");
    if session
        .expires_at
        .is_none_or(|expiry| Instant::now() >= expiry)
    {
        session.session_id = None;
        session.csrf = None;
        session.expires_at = None;
        return false;
    }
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
            s.expires_at = Some(Instant::now() + Duration::from_secs(60));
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
        assert!(
            response.headers()[header::SET_COOKIE]
                .to_str()
                .unwrap()
                .contains("Max-Age=28800")
        );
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
            session.expires_at = Some(Instant::now() + Duration::from_secs(60));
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
        publish_event(&state.0, json!({"type":"run.completed","run_id":"fixture"}));
        let frame = tokio::time::timeout(Duration::from_secs(1), stream.next())
            .await
            .unwrap()
            .unwrap()
            .unwrap();
        assert!(String::from_utf8_lossy(&frame).contains("run.completed"));
    }

    #[tokio::test]
    async fn expired_session_is_rejected_and_cleared() {
        let state = ServerState::new(
            "127.0.0.1:4100".into(),
            include_str!("../../../examples/rusteval.yaml").into(),
            "token".into(),
            None,
        );
        {
            let mut session = state.0.sessions.lock().unwrap();
            session.session_id = Some("expired-session".into());
            session.csrf = Some("csrf".into());
            session.expires_at = Some(std::time::Instant::now() - Duration::from_secs(1));
        }
        let request = Request::builder()
            .uri("/api/v1/runs")
            .header(header::HOST, "127.0.0.1:4100")
            .header(header::COOKIE, "rusteval_session=expired-session")
            .body(Body::empty())
            .unwrap();
        let response = router(state.clone()).oneshot(request).await.unwrap();
        assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
        assert!(state.0.sessions.lock().unwrap().session_id.is_none());
    }

    #[tokio::test]
    async fn run_cancellation_requires_csrf_and_sets_active_flag() {
        let state = ServerState::new(
            "127.0.0.1:4100".into(),
            include_str!("../../../examples/rusteval.yaml").into(),
            "token".into(),
            None,
        );
        {
            let mut session = state.0.sessions.lock().unwrap();
            session.session_id = Some("session".into());
            session.csrf = Some("csrf".into());
            session.expires_at = Some(std::time::Instant::now() + Duration::from_secs(60));
        }
        let cancellation = Arc::new(AtomicBool::new(false));
        *state.0.cancel.lock().unwrap() = Some(Arc::clone(&cancellation));
        state.0.running.store(true, Ordering::Release);
        let request = |csrf: Option<&str>| {
            let mut builder = Request::builder()
                .method("POST")
                .uri("/api/v1/runs/cancel")
                .header(header::HOST, "127.0.0.1:4100")
                .header(header::ORIGIN, "http://127.0.0.1:4100")
                .header(header::COOKIE, "rusteval_session=session");
            if let Some(csrf) = csrf {
                builder = builder.header("x-csrf-token", csrf);
            }
            builder.body(Body::empty()).unwrap()
        };
        let app = router(state);
        let denied = app.clone().oneshot(request(None)).await.unwrap();
        assert_eq!(denied.status(), StatusCode::FORBIDDEN);
        assert!(!cancellation.load(Ordering::Acquire));
        let accepted = app.oneshot(request(Some("csrf"))).await.unwrap();
        assert_eq!(accepted.status(), StatusCode::ACCEPTED);
        assert!(cancellation.load(Ordering::Acquire));
    }

    #[tokio::test]
    async fn cancelling_active_fixture_run_returns_incomplete_result() {
        let cases = (0..100)
            .map(|index| {
                json!({
                    "id":format!("case-{index}"),
                    "input":"synthetic input",
                    "fixture_output":"BENCHMARK_OK",
                    "assertions":[{"id":"exact","type":"exact","expected":"BENCHMARK_OK","required":true}]
                })
            })
            .collect::<Vec<_>>();
        let config = json!({
            "schema_version":1,
            "suite_id":"cancel-test",
            "name":"Synthetic cancel test",
            "targets":[{"id":"fixture","kind":"fixture"}],
            "execution":{"concurrency":4,"repetitions":100,"timeout_ms":5000,"max_retries":0,"max_cost_microusd":0,"strict_budget":true},
            "quality_gate":{"minimum_pass_rate":1.0,"minimum_coverage":1.0,"block_critical_findings":true},
            "cases":cases
        })
        .to_string();
        let state = ServerState::new("127.0.0.1:4100".into(), config, "token".into(), None);
        {
            let mut session = state.0.sessions.lock().unwrap();
            session.session_id = Some("session".into());
            session.csrf = Some("csrf".into());
            session.expires_at = Some(Instant::now() + Duration::from_secs(60));
        }
        let start = Request::builder()
            .method("POST")
            .uri("/api/v1/runs")
            .header(header::HOST, "127.0.0.1:4100")
            .header(header::ORIGIN, "http://127.0.0.1:4100")
            .header(header::COOKIE, "rusteval_session=session")
            .header("x-csrf-token", "csrf")
            .body(Body::empty())
            .unwrap();
        let run_state = state.clone();
        let run = tokio::spawn(async move { router(run_state).oneshot(start).await.unwrap() });
        tokio::time::timeout(Duration::from_secs(1), async {
            loop {
                if state.0.cancel.lock().unwrap().is_some() {
                    break;
                }
                tokio::task::yield_now().await;
            }
        })
        .await
        .expect("fixture run should become cancellable");
        let cancel = Request::builder()
            .method("POST")
            .uri("/api/v1/runs/cancel")
            .header(header::HOST, "127.0.0.1:4100")
            .header(header::ORIGIN, "http://127.0.0.1:4100")
            .header(header::COOKIE, "rusteval_session=session")
            .header("x-csrf-token", "csrf")
            .body(Body::empty())
            .unwrap();
        let cancelled = router(state).oneshot(cancel).await.unwrap();
        assert_eq!(cancelled.status(), StatusCode::ACCEPTED);
        let response = tokio::time::timeout(Duration::from_secs(2), run)
            .await
            .expect("cancelled fixture run should finish")
            .unwrap();
        assert_eq!(response.status(), StatusCode::CREATED);
        let result: Value = serde_json::from_slice(
            &to_bytes(response.into_body(), 8 * 1024 * 1024)
                .await
                .unwrap(),
        )
        .unwrap();
        assert_eq!(result["gate"]["status"], "INCOMPLETE");
        assert_eq!(result["status"], "INCOMPLETE");
    }

    #[tokio::test]
    async fn run_cancellation_without_active_run_conflicts() {
        let state = ServerState::new(
            "127.0.0.1:4100".into(),
            include_str!("../../../examples/rusteval.yaml").into(),
            "token".into(),
            None,
        );
        {
            let mut session = state.0.sessions.lock().unwrap();
            session.session_id = Some("session".into());
            session.csrf = Some("csrf".into());
            session.expires_at = Some(Instant::now() + Duration::from_secs(60));
        }
        let request = Request::builder()
            .method("POST")
            .uri("/api/v1/runs/cancel")
            .header(header::HOST, "127.0.0.1:4100")
            .header(header::ORIGIN, "http://127.0.0.1:4100")
            .header(header::COOKIE, "rusteval_session=session")
            .header("x-csrf-token", "csrf")
            .body(Body::empty())
            .unwrap();
        let response = router(state).oneshot(request).await.unwrap();
        assert_eq!(response.status(), StatusCode::CONFLICT);
    }

    #[tokio::test]
    async fn sse_replays_newer_ids_and_resets_when_history_was_evicted() {
        let state = ServerState::new(
            "127.0.0.1:4100".into(),
            include_str!("../../../examples/rusteval.yaml").into(),
            "token".into(),
            None,
        );
        {
            let mut session = state.0.sessions.lock().unwrap();
            session.session_id = Some("session".into());
            session.expires_at = Some(std::time::Instant::now() + Duration::from_secs(60));
        }
        for run in 1..=130 {
            publish_event(&state.0, json!({"type":"run.completed","run_id":run}));
        }
        let request = |last_id: &str| {
            Request::builder()
                .uri("/api/v1/runs/events")
                .header(header::HOST, "127.0.0.1:4100")
                .header(header::COOKIE, "rusteval_session=session")
                .header("last-event-id", last_id)
                .body(Body::empty())
                .unwrap()
        };
        let mut latest = router(state.clone())
            .oneshot(request("129"))
            .await
            .unwrap()
            .into_body()
            .into_data_stream();
        let frame = tokio::time::timeout(Duration::from_secs(1), latest.next())
            .await
            .unwrap()
            .unwrap()
            .unwrap();
        let text = String::from_utf8_lossy(&frame);
        assert!(text.contains("id: 130"));
        assert!(text.contains("run.completed"));

        let mut stale = router(state)
            .oneshot(request("1"))
            .await
            .unwrap()
            .into_body()
            .into_data_stream();
        let frame = tokio::time::timeout(Duration::from_secs(1), stale.next())
            .await
            .unwrap()
            .unwrap()
            .unwrap();
        let text = String::from_utf8_lossy(&frame);
        assert!(text.contains("id: 130"));
        assert!(text.contains("stream.reset"));
    }

    #[tokio::test]
    async fn sse_rejects_invalid_event_id_and_closes_at_session_expiry() {
        let state = ServerState::new(
            "127.0.0.1:4100".into(),
            include_str!("../../../examples/rusteval.yaml").into(),
            "token".into(),
            None,
        );
        {
            let mut session = state.0.sessions.lock().unwrap();
            session.session_id = Some("session".into());
            session.expires_at = Some(Instant::now() + Duration::from_millis(30));
        }
        let request = |last_id: &str| {
            Request::builder()
                .uri("/api/v1/runs/events")
                .header(header::HOST, "127.0.0.1:4100")
                .header(header::COOKIE, "rusteval_session=session")
                .header("last-event-id", last_id)
                .body(Body::empty())
                .unwrap()
        };
        let invalid = router(state.clone())
            .oneshot(request("not-an-id"))
            .await
            .unwrap();
        assert_eq!(invalid.status(), StatusCode::BAD_REQUEST);
        let response = router(state).oneshot(request("0")).await.unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        let mut stream = response.into_body().into_data_stream();
        let ended = tokio::time::timeout(Duration::from_millis(250), stream.next())
            .await
            .unwrap();
        assert!(ended.is_none());
    }

    #[tokio::test]
    async fn sse_limits_concurrent_streams_and_releases_closed_clients() {
        let state = ServerState::new(
            "127.0.0.1:4100".into(),
            include_str!("../../../examples/rusteval.yaml").into(),
            "token".into(),
            None,
        );
        {
            let mut session = state.0.sessions.lock().unwrap();
            session.session_id = Some("session".into());
            session.expires_at = Some(Instant::now() + Duration::from_secs(60));
        }
        let event_request = || {
            Request::builder()
                .uri("/api/v1/runs/events")
                .header(header::HOST, "127.0.0.1:4100")
                .header(header::COOKIE, "rusteval_session=session")
                .body(Body::empty())
                .unwrap()
        };
        let mut clients = Vec::new();
        for _ in 0..MAX_EVENT_STREAMS {
            let response = router(state.clone())
                .oneshot(event_request())
                .await
                .unwrap();
            assert_eq!(response.status(), StatusCode::OK);
            clients.push(response);
        }
        let excess = router(state.clone())
            .oneshot(event_request())
            .await
            .unwrap();
        assert_eq!(excess.status(), StatusCode::TOO_MANY_REQUESTS);
        drop(clients);
        tokio::time::timeout(Duration::from_secs(1), async {
            while state.0.active_event_streams.load(Ordering::Acquire) != 0 {
                tokio::task::yield_now().await;
            }
        })
        .await
        .expect("closed SSE clients should release stream slots");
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
