//! Command line: `context-engine serve | status | reindex | download-models | repo add/remove/list`.
//!
//! Parses arguments and calls config / store / ingest / server; holds no indexing or search logic. Errors go to stderr
//! with exit code 1 (argument errors: clap's exit code 2).
use crate::ingest::sync::{self, STATE};
use crate::{config, embedding, server, sources, store};
use anyhow::{Result, bail};
use clap::{Parser, Subcommand};
use std::io::Write;
use std::path::PathBuf;
use std::time::{Duration, Instant};

#[derive(Parser)]
#[command(name = "context-engine")]
struct Cli {
    #[command(subcommand)]
    cmd: Cmd,
}

#[derive(Subcommand)]
enum Cmd {
    Serve,
    Status,
    /// fetch embedding model(s) (the only networked command)
    DownloadModels {
        /// default: configured model; or any of the known models; or 'all'
        model: Vec<String>,
    },
    Reindex {
        repo: Option<String>,
        #[arg(long)]
        all: bool,
    },
    #[command(subcommand)]
    Repo(RepoCmd),
}

#[derive(Subcommand)]
enum RepoCmd {
    Add {
        path: String,
        #[arg(long)]
        name: Option<String>,
    },
    Remove {
        name: String,
    },
    List,
}

/// Where a command finds config.toml, the index and the index lock (the real home unless a test says otherwise).
pub struct Ctx {
    pub cfg: PathBuf,
    pub db: PathBuf,
    pub lock: PathBuf,
    pub lock_wait: Duration,
}

impl Ctx {
    pub fn from_env() -> Self {
        Ctx {
            cfg: config::config_path(),
            db: config::db_path(),
            lock: config::lock_path(),
            lock_wait: config::LOCK_WAIT,
        }
    }

    fn config(&self) -> Result<config::Config> {
        config::load_with(&self.cfg, &|k| {
            std::env::var(k).ok().filter(|v| !v.is_empty())
        })
    }

    /// The daemon holds the configured port; a CLI must then not rebuild an index of another schema version under it.
    pub fn daemon_running(&self) -> Result<bool> {
        Ok(std::net::TcpListener::bind((config::HOST, self.config()?.port)).is_err())
    }
}

pub fn repo_remove(ctx: &Ctx, name: &str) -> Result<()> {
    // the daemon must not re-insert rows mid-delete
    let Some(_lock) = sources::index_lock_at(&ctx.lock, ctx.lock_wait)? else {
        bail!(config::INDEXER_BUSY);
    };
    config::remove_repo_at(&ctx.cfg, name)?;
    let db = store::connect_at(&ctx.db, !ctx.daemon_running()?)?;
    store::begin(&db)?;
    store::delete_repo(&db, name)?;
    store::commit(&db)
}

pub fn status(ctx: &Ctx, out: &mut impl Write) -> Result<()> {
    let db = store::connect_at(&ctx.db, !ctx.daemon_running()?)?;
    for r in ctx.config()?.repos {
        let last = store::last_scan(&db, &r.name)?;
        let files = store::repo_stats(&db, &r.name)?.0;
        writeln!(
            out,
            "{}: {files} files, last scan {}",
            r.name,
            last.as_deref().unwrap_or("never")
        )?;
    }
    writeln!(out, "db size: {} bytes", sources::file_size(&ctx.db)?)?;
    Ok(())
}

fn reindex(ctx: &Ctx, repo: Option<&str>, all: bool, out: &mut impl Write) -> Result<()> {
    if repo.is_none() && !all {
        bail!("give a repo name or --all");
    }
    if let Some(r) = repo
        && !ctx.config()?.repos.iter().any(|x| x.name == r)
    {
        bail!("unknown repo: {r}");
    }
    let t = Instant::now();
    let Some(_lock) = sources::index_lock_at(&ctx.lock, ctx.lock_wait)? else {
        bail!(config::INDEXER_BUSY);
    };
    sync::index_all(repo, !ctx.daemon_running()?)?;
    // Python prints the errors dict (or nothing) after the time
    let errors = STATE
        .lock()
        .expect("state mutex poisoned")
        .errors
        .iter()
        .map(|(k, v)| format!("'{k}': '{v}'"))
        .collect::<Vec<_>>();
    let tail = if errors.is_empty() {
        String::new()
    } else {
        format!("{{{}}}", errors.join(", "))
    };
    writeln!(out, "reindexed in {:.1}s {tail}", t.elapsed().as_secs_f64())?;
    Ok(())
}

fn run(cli: Cli) -> Result<()> {
    let ctx = Ctx::from_env();
    let mut out = std::io::stdout();
    match cli.cmd {
        Cmd::Serve => server::daemon::serve()?,
        Cmd::DownloadModels { model } => {
            let all: Vec<String> = config::MODEL_SPECS
                .iter()
                .map(|m| m.name.to_string())
                .collect();
            let names = if model == ["all"] {
                all.clone()
            } else if model.is_empty() {
                vec![ctx.config()?.model]
            } else {
                model
            };
            let bad: Vec<_> = names.iter().filter(|n| !all.contains(n)).cloned().collect();
            if !bad.is_empty() {
                bail!("unknown model: {}", bad.join(", "));
            }
            for n in &names {
                writeln!(out, "downloading {n} ...")?;
                out.flush()?;
                embedding::download(n)?;
            }
            writeln!(out, "done: {}", names.join(", "))?;
        }
        Cmd::Repo(RepoCmd::Add { path, name }) => writeln!(
            out,
            "added {}",
            config::add_repo_at(&ctx.cfg, &path, name.as_deref())?
        )?,
        Cmd::Repo(RepoCmd::Remove { name }) => repo_remove(&ctx, &name)?,
        Cmd::Repo(RepoCmd::List) => {
            for r in ctx.config()?.repos {
                writeln!(out, "{} {}", r.name, r.path)?;
            }
        }
        Cmd::Reindex { repo, all } => reindex(&ctx, repo.as_deref(), all, &mut out)?,
        Cmd::Status => status(&ctx, &mut out)?,
    }
    Ok(())
}

pub fn main() {
    if let Err(e) = run(Cli::parse()) {
        eprintln!("{e:#}");
        std::process::exit(1);
    }
}
