mod common;
use common::repo;
use context_engine::cli::{Ctx, repo_remove, status};
use context_engine::config::{self, Repo};
use context_engine::ingest::sync::{State, Syncer};
use context_engine::{sources, store};
use std::path::Path;
use std::sync::Mutex;
use std::time::Duration;

fn ctx(tmp: &Path) -> Ctx {
    Ctx {
        cfg: tmp.join("config.toml"),
        db: tmp.join("i.db"),
        lock: tmp.join("index.lock"),
        lock_wait: Duration::from_millis(300),
    }
}

fn run(tmp: &Path, args: &[&str]) -> std::process::Output {
    std::process::Command::new(env!("CARGO_BIN_EXE_context-engine"))
        .args(args)
        .env("CONTEXT_ENGINE_HOME", tmp)
        .output()
        .unwrap()
}

#[test]
fn test_reindex_unknown_repo_fails() {
    let tmp = tempfile::tempdir().unwrap();
    let o = run(tmp.path(), &["reindex", "nosuchrepo"]);
    assert_eq!(o.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&o.stderr).contains("unknown repo: nosuchrepo"));
}

#[test]
fn test_removed_repo_error_does_not_stay() {
    let tmp = tempfile::tempdir().unwrap();
    let r = repo(tmp.path(), "r", &[]);
    let repos = [Repo {
        name: "r".into(),
        path: r.to_string_lossy().into(),
    }];
    let state = Mutex::new(State::default());
    state
        .lock()
        .unwrap()
        .errors
        .insert("gone".into(), "path not found".into());
    let db = store::connect_at(&tmp.path().join("i.db"), true).unwrap();
    Syncer::new().sync_all(&state, &repos, &db, None, false);
    assert!(state.lock().unwrap().errors.is_empty());
}

#[test]
fn test_repo_remove_waits_for_the_index_lock() {
    let tmp = tempfile::tempdir().unwrap();
    let c = ctx(tmp.path());
    let _holder = sources::index_lock_at(&c.lock, Duration::ZERO)
        .unwrap()
        .expect("lock"); // the daemon's pass
    let r = repo(tmp.path(), "r", &[]);
    config::add_repo_at(&c.cfg, r.to_str().unwrap(), Some("r")).unwrap();
    let e = repo_remove(&c, "r").unwrap_err();
    assert!(e.to_string().contains("busy"), "{e}");
    // nothing removed while the daemon holds the lock
    let names: Vec<_> = config::load_with(&c.cfg, &|_| None)
        .unwrap()
        .repos
        .into_iter()
        .map(|r| r.name)
        .collect();
    assert_eq!(names, ["r"]);
}

#[test]
fn test_status_never_rebuilds_the_index_of_a_running_daemon() {
    let tmp = tempfile::tempdir().unwrap();
    let c = ctx(tmp.path());
    let db = store::connect_at(&c.db, true).unwrap();
    db.execute("UPDATE meta SET value='old' WHERE key='schema_version'", [])
        .unwrap();
    drop(db);
    // stands in for a daemon of another version holding the port
    let daemon = std::net::TcpListener::bind((config::HOST, 0)).unwrap();
    std::fs::write(
        &c.cfg,
        format!("port = {}\n", daemon.local_addr().unwrap().port()),
    )
    .unwrap();
    let e = status(&c, &mut std::io::sink()).unwrap_err();
    assert!(e.to_string().contains("daemon is running"), "{e}");
    let db = rusqlite::Connection::open(&c.db).unwrap();
    let v: String = db
        .query_row(
            "SELECT value FROM meta WHERE key='schema_version'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(v, "old");
}
