//! Daemon process: check the port, set up logging, serve MCP over streamable HTTP on `127.0.0.1:<port>/mcp`, run the
//! indexer and embedder threads, stop gracefully on Ctrl-C / SIGTERM.
use super::mcp_app::ContextEngine;
use crate::{config, ingest::embed::embed_forever, ingest::sync::poll_forever};
use anyhow::{Context, Result, bail};
use log::{Level, LevelFilter, Log, Metadata, Record};
use rmcp::transport::streamable_http_server::{
    StreamableHttpServerConfig, StreamableHttpService, session::local::LocalSessionManager,
};
use std::io::Write;
use std::sync::Mutex;
use std::time::Duration;

/// Writes `timestamp LEVEL target message` lines to daemon.log and stderr.
struct FileLogger(Mutex<std::fs::File>);
impl Log for FileLogger {
    fn enabled(&self, m: &Metadata) -> bool {
        m.level() <= Level::Info
    }
    fn log(&self, r: &Record) {
        if !self.enabled(r.metadata()) {
            return;
        }
        let secs = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_secs());
        let line = format!("{secs} {} {} {}\n", r.level(), r.target(), r.args());
        eprint!("{line}");
        if let Ok(mut f) = self.0.lock() {
            let _ = f.write_all(line.as_bytes());
        }
    }
    fn flush(&self) {}
}

fn init_logging() -> Result<()> {
    let f = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(config::log_path())
        .context("open daemon.log")?;
    log::set_logger(Box::leak(Box::new(FileLogger(Mutex::new(f)))))
        .map_err(|e| anyhow::anyhow!("{e}"))?;
    log::set_max_level(LevelFilter::Info);
    Ok(())
}

async fn stop_signal() {
    let ctrl_c = tokio::signal::ctrl_c();
    match tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()) {
        Ok(mut term) => tokio::select! { _ = ctrl_c => {}, _ = term.recv() => {} },
        Err(_) => {
            let _ = ctrl_c.await;
        }
    }
}

/// Serve until Ctrl-C / SIGTERM. `port` busy -> error before anything starts.
pub fn serve() -> Result<()> {
    let port = config::load()?.port;
    let addr = (config::HOST, port);
    // check first (as Python does) so a busy port fails before the home is touched or threads start
    if std::net::TcpListener::bind(addr).is_err() {
        bail!("port {port} in use; set port in config.toml");
    }
    std::fs::create_dir_all(config::home())?;
    init_logging()?;
    // set before either thread starts, so the embedder cannot run ahead of the first index pass
    crate::ingest::sync::STATE
        .lock()
        .expect("state mutex poisoned")
        .indexing = true;
    std::thread::Builder::new()
        .name("indexer".into())
        .spawn(|| {
            let Err(e) = poll_forever(Duration::from_secs(config::POLL_SECONDS));
            log::error!("indexer stopped: {e:#}");
        })?;
    std::thread::Builder::new()
        .name("embedder".into())
        .spawn(|| {
            let Err(e) = embed_forever(Duration::from_secs(config::EMBED_POLL_SECONDS));
            log::error!("embedder stopped: {e:#}");
        })?;
    let rt = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()?;
    rt.block_on(async move {
        let listener = tokio::net::TcpListener::bind(addr)
            .await
            .with_context(|| format!("port {port} in use; set port in config.toml"))?;
        let cfg = StreamableHttpServerConfig::default()
            .with_legacy_session_mode(false)
            .with_json_response(true)
            .with_sse_keep_alive(None);
        let service: StreamableHttpService<ContextEngine, LocalSessionManager> =
            StreamableHttpService::new(|| Ok(ContextEngine), Default::default(), cfg);
        let app = axum::Router::new().route_service("/mcp", service);
        log::info!("serving on http://{}:{port}/mcp", config::HOST);
        axum::serve(listener, app)
            .with_graceful_shutdown(stop_signal())
            .await
            .context("http server")
    })
}
