use clap::{Parser, Subcommand, ValueEnum, error::ErrorKind};
use rusteval_domain::{CONFIG_LIMIT, GateStatus, parse_strict_json, validate_config};
use rusteval_engine::{Plan, RunOptions};
use serde_json::{Value, json};
use std::{
    fs::{self, File},
    io::{self, Read, Write},
    path::{Path, PathBuf},
    process::ExitCode,
    sync::{Arc, atomic::AtomicBool},
};
use time::{OffsetDateTime, format_description::well_known::Rfc3339};
use uuid::Uuid;

const INIT_CONFIG: &str = include_str!("../../../examples/rusteval.yaml");
const RESULT_SCHEMA: &str = include_str!("../../../specs/result.schema.json");
const REPORT_LIMIT: usize = 64 * 1024 * 1024;

#[derive(Clone, Copy, ValueEnum)]
enum ReportFormat {
    Json,
    Junit,
    Html,
}

#[derive(Parser)]
#[command(
    name = "rusteval",
    version,
    about = "Local-first AI production quality gate"
)]
struct Cli {
    #[command(subcommand)]
    command: Action,
}

#[derive(Subcommand)]
enum Action {
    /// Create an offline fixture suite.
    Init {
        #[arg(long, default_value = "rusteval.yaml")]
        config: PathBuf,
    },
    /// Check the configuration schema and execution prerequisites.
    Validate {
        #[arg(long, default_value = "rusteval.yaml")]
        config: PathBuf,
        #[arg(long)]
        json: bool,
    },
    /// Execute a fixture suite and apply its release gate.
    Run {
        #[arg(long, default_value = "rusteval.yaml")]
        config: PathBuf,
        #[arg(long)]
        output_dir: Option<PathBuf>,
        /// Exact origins approved for this run, for example http://127.0.0.1:8080.
        #[arg(long = "allow-origin", value_name = "ORIGIN")]
        allow_origins: Vec<String>,
        /// Permit explicitly approved loopback or private test targets.
        #[arg(long)]
        allow_local_targets: bool,
        /// Exact judge origins explicitly approved for this run.
        #[arg(long = "allow-judge-origin", value_name = "ORIGIN")]
        allow_judge_origins: Vec<String>,
        #[arg(long)]
        json: bool,
        /// Optional local SQLite run history database.
        #[arg(long)]
        database: Option<PathBuf>,
    },
    /// Inspect an existing v1 JSON run artifact.
    Report {
        artifact: PathBuf,
        #[arg(long, value_enum, default_value = "json")]
        format: ReportFormat,
        /// Compatibility alias for --format json.
        #[arg(long, hide = true)]
        json: bool,
    },
    /// Compare two compatible v1 run artifacts.
    Compare { baseline: PathBuf, current: PathBuf },
    /// Start the loopback-only dashboard for an offline fixture suite.
    Serve {
        #[arg(long, default_value = "rusteval.yaml")]
        config: PathBuf,
        #[arg(long, default_value = "127.0.0.1")]
        bind: String,
        #[arg(long, default_value_t = 4317)]
        port: u16,
        /// Persist local runs to the selected SQLite file.
        #[arg(long)]
        database: Option<PathBuf>,
    },
}

struct Failure {
    code: u8,
    message: String,
}

impl Failure {
    fn invalid(message: impl Into<String>) -> Self {
        Self {
            code: 2,
            message: message.into(),
        }
    }
    fn operational(message: impl Into<String>) -> Self {
        Self {
            code: 3,
            message: message.into(),
        }
    }
}

fn main() -> ExitCode {
    let args = match Cli::try_parse() {
        Ok(args) => args,
        Err(error)
            if matches!(
                error.kind(),
                ErrorKind::DisplayHelp | ErrorKind::DisplayVersion
            ) =>
        {
            return if error.print().is_ok() {
                ExitCode::SUCCESS
            } else {
                ExitCode::from(3)
            };
        }
        Err(_) => {
            eprintln!("Invalid command or arguments. Run rusteval --help.");
            return ExitCode::from(2);
        }
    };
    match execute(args.command) {
        Ok(code) => ExitCode::from(code),
        Err(error) => {
            eprintln!("{}", error.message);
            ExitCode::from(error.code)
        }
    }
}

fn execute(command: Action) -> Result<u8, Failure> {
    match command {
        Action::Init { config } => {
            write_new(&config, INIT_CONFIG.as_bytes(), "configuration")?;
            display(b"Created offline fixture configuration.\n")?;
            Ok(0)
        }
        Action::Validate { config, json } => {
            let source = read_config(&config)?;
            let validated =
                validate_config(&source).map_err(|error| Failure::invalid(error.to_string()))?;
            let plan =
                Plan::prepare(&validated).map_err(|error| Failure::invalid(error.to_string()))?;
            let runnable = plan.offline_runnable();
            if json {
                display(&json_bytes(&json!({
                    "schema_version": validated.suite().schema_version, "valid": true,
                    "suite_id": validated.suite().suite_id, "config_hash": validated.fingerprint(), "offline_runnable": runnable,
                }))?)?;
            } else {
                let message = if runnable {
                    "Configuration valid. Fixture execution is available.\n"
                } else {
                    "Configuration valid. This suite requires live target or judge support.\n"
                };
                display(message.as_bytes())?;
            }
            Ok(0)
        }
        Action::Run {
            config,
            output_dir,
            json,
            allow_origins,
            allow_local_targets,
            allow_judge_origins,
            database,
        } => {
            let source = read_config(&config)?;
            let validated =
                validate_config(&source).map_err(|error| Failure::invalid(error.to_string()))?;
            let plan =
                Plan::prepare(&validated).map_err(|error| Failure::invalid(error.to_string()))?;
            let cancelled = Arc::new(AtomicBool::new(false));
            let signal = Arc::clone(&cancelled);
            ctrlc::set_handler(move || signal.store(true, std::sync::atomic::Ordering::Release))
                .map_err(|_| Failure::operational("Could not install interrupt handler"))?;
            let run = plan
                .run_with_cancel(
                    Uuid::new_v4().to_string(),
                    timestamp(),
                    timestamp,
                    RunOptions {
                        approved_origins: &allow_origins,
                        approved_judge_origins: &allow_judge_origins,
                        allow_local: allow_local_targets,
                    },
                    &cancelled,
                )
                .map_err(|error| Failure::invalid(error.to_string()))?;
            if let Some(path) = database {
                let mut store = rusteval_storage::Store::open(path)
                    .map_err(|_| Failure::operational("Could not open local run database"))?;
                let value = serde_json::to_value(&run)
                    .map_err(|_| Failure::operational("Could not encode run"))?;
                store
                    .save(&value)
                    .map_err(|_| Failure::operational("Could not persist run"))?;
            }
            if json || output_dir.is_some() {
                let bytes = json_bytes(&run)?;
                if let Some(dir) = output_dir {
                    fs::create_dir_all(&dir)
                        .map_err(|_| Failure::operational("Could not create report directory"))?;
                    write_new(&dir.join(format!("{}.json", run.run_id)), &bytes, "report")?;
                }
                if json {
                    display(&bytes)?;
                }
            }
            if !json {
                summary(run.gate.status, run.counts.pass, run.counts.planned)?;
            }
            Ok(run.gate.status.exit_code())
        }
        Action::Report {
            artifact,
            format,
            json: _,
        } => report(&artifact, format),
        Action::Compare { baseline, current } => compare_artifacts(&baseline, &current),
        Action::Serve {
            config,
            bind,
            port,
            database,
        } => {
            let source = read_config(&config)?;
            let ip = bind
                .parse::<std::net::IpAddr>()
                .map_err(|_| Failure::invalid("Bind address must be an IP address"))?;
            if !ip.is_loopback() {
                return Err(Failure::invalid(
                    "Dashboard can bind only to loopback addresses",
                ));
            }
            let address = std::net::SocketAddr::new(ip, port);
            let runtime = tokio::runtime::Builder::new_multi_thread()
                .enable_all()
                .build()
                .map_err(|_| Failure::operational("Could not initialize local runtime"))?;
            runtime
                .block_on(rusteval_server::serve(address, source, database.as_deref()))
                .map_err(|error| {
                    Failure::operational(format!("Could not start local dashboard: {error}"))
                })?;
            Ok(0)
        }
    }
}

fn report(artifact: &Path, format: ReportFormat) -> Result<u8, Failure> {
    let bytes = read_limited(artifact, REPORT_LIMIT)
        .map_err(|_| Failure::operational("Could not read report or report exceeds 64 MiB"))?;
    let value: Value =
        parse_strict_json(&bytes).map_err(|_| Failure::invalid("Report is not valid JSON"))?;
    let schema = serde_json::from_str(RESULT_SCHEMA).expect("checked-in result schema is JSON");
    let validator = jsonschema::draft202012::options()
        .should_validate_formats(true)
        .build(&schema)
        .expect("checked-in result schema is valid");
    if !validator.is_valid(&value) {
        return Err(Failure::invalid("Report does not match result schema v1"));
    }
    let status: GateStatus = serde_json::from_value(value["gate"]["status"].clone())
        .map_err(|_| Failure::invalid("Report gate status is invalid"))?;
    let output = rusteval_report::render(
        &value,
        match format {
            ReportFormat::Json => rusteval_report::Format::Json,
            ReportFormat::Junit => rusteval_report::Format::Junit,
            ReportFormat::Html => rusteval_report::Format::Html,
        },
    )
    .map_err(|_| Failure::invalid("Report cannot be rendered"))?;
    display(output.as_bytes())?;
    if matches!(format, ReportFormat::Json) {
        display(b"\n")?;
    } else if !matches!(status, GateStatus::Pass) {
        summary(
            status,
            value["counts"]["pass"].as_u64().unwrap_or(0),
            value["counts"]["planned"].as_u64().unwrap_or(0),
        )?;
    }
    Ok(status.exit_code())
}

fn compare_artifacts(baseline: &Path, current: &Path) -> Result<u8, Failure> {
    let read = |p: &Path| -> Result<Value, Failure> {
        let bytes = read_limited(p, REPORT_LIMIT)
            .map_err(|_| Failure::operational("Could not read run artifact"))?;
        parse_strict_json(&bytes).map_err(|_| Failure::invalid("Run artifact is not valid JSON"))
    };
    let b = read(baseline)?;
    let c = read(current)?;
    let delta = rusteval_report::compare(&b, &c).map_err(Failure::invalid)?;
    display(&json_bytes(
        &json!({"baseline_pass_rate":delta.baseline_pass_rate,"current_pass_rate":delta.current_pass_rate,"added":delta.added,"removed":delta.removed,"changed":delta.changed}),
    )?)?;
    Ok(0)
}

fn timestamp() -> String {
    OffsetDateTime::now_utc()
        .format(&Rfc3339)
        .expect("system UTC time is representable as RFC 3339")
}

fn summary(
    status: GateStatus,
    passed: impl std::fmt::Display,
    planned: impl std::fmt::Display,
) -> Result<(), Failure> {
    let label = match status {
        GateStatus::Pass => "PASS",
        GateStatus::Fail => "FAIL",
        GateStatus::Incomplete => "INCOMPLETE",
    };
    display(format!("Gate {label} · {passed}/{planned} attempts passed\n").as_bytes())
}

fn display(bytes: &[u8]) -> Result<(), Failure> {
    let mut stdout = io::stdout().lock();
    stdout
        .write_all(bytes)
        .and_then(|()| stdout.flush())
        .map_err(|_| Failure::operational("Could not write stdout"))
}

fn json_bytes(value: &impl serde::Serialize) -> Result<Vec<u8>, Failure> {
    let mut bytes = serde_json::to_vec_pretty(value)
        .map_err(|_| Failure::operational("Could not encode JSON"))?;
    bytes.push(b'\n');
    Ok(bytes)
}

fn read_config(path: &Path) -> Result<String, Failure> {
    let bytes = read_limited(path, CONFIG_LIMIT).map_err(|_| {
        Failure::invalid("Could not read configuration or configuration exceeds 1 MiB")
    })?;
    String::from_utf8(bytes).map_err(|_| Failure::invalid("Configuration must be UTF-8"))
}

fn read_limited(path: &Path, limit: usize) -> io::Result<Vec<u8>> {
    if !fs::metadata(path)?.is_file() {
        return Err(io::Error::other("input must be a regular file"));
    }
    let file = File::open(path)?;
    let mut bytes = Vec::new();
    file.take((limit + 1) as u64).read_to_end(&mut bytes)?;
    if bytes.len() > limit {
        return Err(io::Error::other("input exceeds size limit"));
    }
    Ok(bytes)
}

/// Place the temporary file beside its destination for atomic publication.
fn write_new(path: &Path, bytes: &[u8], kind: &str) -> Result<(), Failure> {
    let directory = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let failure = || Failure::operational(format!("Could not write {kind}"));
    let mut file = tempfile::NamedTempFile::new_in(directory).map_err(|_| failure())?;
    file.write_all(bytes)
        .and_then(|()| file.as_file().sync_all())
        .map_err(|_| failure())?;
    file.persist_noclobber(path).map_err(|error| {
        if kind == "configuration" && error.error.kind() == io::ErrorKind::AlreadyExists {
            Failure::invalid("Configuration already exists")
        } else {
            failure()
        }
    })?;
    Ok(())
}
