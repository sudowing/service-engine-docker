//! The service-engine Docker image, Rust implementation.
//!
//! Configured by environment variables (see `env.template` in the repo root)
//! and the JSON files in `config/`; search middleware lives in
//! `src/middleware.rs`. On start it applies pending migrations (unless
//! `MIGRATIONS=false`), then serves REST and GraphQL on `REST_PORT` and gRPC
//! on `GRPC_PORT` until SIGTERM or SIGINT.
//!
//! `service-engine-docker --healthcheck` requests `/healthz` on the local
//! REST port and exits 0 on a 200 (for Docker `HEALTHCHECK`).

mod config;
mod middleware;

use std::process::ExitCode;
use std::time::Duration;

use serde_json::json;
use service_engine::migrate::Migrator;
use service_engine::{IgniteError, IgniteOptions, Ignited, LogFormat, NumberLike, ignite};
use tokio::io::{AsyncReadExt, AsyncWriteExt};

fn main() -> ExitCode {
    if std::env::args().nth(1).as_deref() == Some("--healthcheck") {
        return healthcheck();
    }
    // `/healthz` reports APP_VERSION; default to the image's version, as
    // `npm start` does for the Node image. Set before any thread starts.
    if config::env("APP_VERSION").is_none() {
        // SAFETY: single-threaded here; the runtime is built below.
        unsafe { std::env::set_var("APP_VERSION", env!("CARGO_PKG_VERSION")) };
    }
    init_tracing();
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .expect("tokio runtime");
    match runtime.block_on(run()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            tracing::error!("STARTUP FAILED: {e}");
            ExitCode::FAILURE
        }
    }
}

/// `LOG_FORMAT`: `bunyan` (default) writes the engine's log as the Node
/// image's bunyan JSON lines on stdout; `json` and `text` route it through
/// `tracing`. Either way `RUST_LOG` filters this program's own messages
/// and the `tracing` output (default `info`).
fn log_format() -> LogFormat {
    match config::env("LOG_FORMAT").as_deref() {
        Some("json" | "text") => LogFormat::Tracing,
        _ => LogFormat::Bunyan,
    }
}

fn init_tracing() {
    let filter = tracing_subscriber::EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info"));
    let builder = tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_writer(std::io::stderr);
    if config::env("LOG_FORMAT").as_deref() == Some("text") {
        builder.init();
    } else {
        builder.json().init();
    }
}

async fn run() -> Result<(), String> {
    let rest_port = config::rest_port()?;
    let grpc_port = config::grpc_port()?;
    let db = config::db_config()?;

    if config::migrations_enabled() {
        // before ignite(), so the new schema is what gets published
        let applied = Migrator::new(&db, config::migrations_dir())
            .map_err(|e| e.to_string())?
            .with_lock_timeout(config::migrations_lock_timeout()?)
            .latest()
            .await
            .map_err(|e| e.to_string())?;
        tracing::info!(?applied, "DB Migrations Run");
    }

    let dir = config::config_dir();
    let (system_permissions, resource_permissions) = config::permissions(&dir)?;
    let mut options = IgniteOptions::new(db, config::metadata(&dir, rest_port)?);
    options.system_permissions = system_permissions;
    options.resource_permissions = resource_permissions;
    options.redacted_fields = config::redactions(&dir)?;
    options.complex_resources = config::complex_resources(&dir)?;
    options.resource_search_middleware = middleware::resource_search_middleware();
    options.pagination_limit = config::pagination_limit()?.map(NumberLike::Number);
    options.grpc_port = Some(NumberLike::Number(grpc_port.into()));
    options.log_format = log_format();

    let Ignited {
        app,
        logger,
        grpc_service,
        apollo_server,
        ..
    } = ignite(options).await.map_err(|e| match e {
        IgniteError::Startup(s) => format!("{}: {} {}", s.code.as_str(), s.message, s.detail),
        other => other.to_string(),
    })?;

    let listener = match tokio::net::TcpListener::bind(("::", rest_port)).await {
        Ok(listener) => listener,
        // no IPv6 in this network namespace
        Err(_) => tokio::net::TcpListener::bind(("0.0.0.0", rest_port))
            .await
            .map_err(|e| format!("REST port {rest_port}: {e}"))?,
    };
    let fields = |v: serde_json::Value| match v {
        serde_json::Value::Object(m) => m.into_iter().collect(),
        _ => Default::default(),
    };
    logger.info(fields(json!({ "port": rest_port })), "App Started");
    logger.info(
        fields(json!({ "port": rest_port, "graphql": apollo_server.graphql_path })),
        "REST & GraphQL service available",
    );
    logger.info(
        fields(json!({ "port": grpc_service.local_addr.port() })),
        "gRPC service available",
    );

    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown_signal())
        .await
        .map_err(|e| e.to_string())?;
    grpc_service.shutdown();
    logger.info(Default::default(), "App Stopped");
    Ok(())
}

/// SIGTERM (`docker stop`, Kubernetes) or SIGINT (Ctrl-C).
async fn shutdown_signal() {
    let ctrl_c = async {
        let _ = tokio::signal::ctrl_c().await;
    };
    #[cfg(unix)]
    let terminate = async {
        match tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()) {
            Ok(mut s) => {
                s.recv().await;
            }
            Err(_) => std::future::pending::<()>().await,
        }
    };
    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();
    tokio::select! {
        () = ctrl_c => {},
        () = terminate => {},
    }
}

/// `GET /healthz` on the local REST port; exit 0 on a 200.
fn healthcheck() -> ExitCode {
    let port = config::rest_port().unwrap_or(8080);
    let check = async move {
        let mut stream = tokio::net::TcpStream::connect(("127.0.0.1", port)).await?;
        stream
            .write_all(b"GET /healthz HTTP/1.0\r\nHost: localhost\r\n\r\n")
            .await?;
        let mut head = [0u8; 16];
        let n = stream.read(&mut head).await?;
        // "HTTP/1.1 200 OK"
        Ok::<bool, std::io::Error>(head[..n].split(|b| *b == b' ').nth(1) == Some(b"200"))
    };
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("tokio runtime");
    match runtime.block_on(async { tokio::time::timeout(Duration::from_secs(3), check).await }) {
        Ok(Ok(true)) => ExitCode::SUCCESS,
        _ => ExitCode::FAILURE,
    }
}
