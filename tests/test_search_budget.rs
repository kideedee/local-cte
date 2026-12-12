mod common;
use common::{git, repo};
use context_engine::config::Repo;
use context_engine::ingest::sync::{State, Syncer};
use context_engine::retrieve::semantic::Off;
use context_engine::server::mcp_app::ok;
use context_engine::server::tools::search::{Args, run};
use context_engine::store;
use serde_json::Value;
use std::path::Path;
use std::sync::Mutex;

fn args(query: &str, k: i64) -> Args {
    serde_json::from_value(serde_json::json!({"query": query, "k": k})).unwrap()
}

fn text_of(v: Value) -> String {
    let r = serde_json::to_value(ok(v)).unwrap();
    r["content"][0]["text"].as_str().unwrap().to_string()
}

fn registered(tmp: &Path, names: &[&str], files: &[(&str, String)]) -> Vec<Repo> {
    names
        .iter()
        .map(|n| {
            let r = repo(tmp, n, files);
            git(&r, &["add", "-A"]);
            Repo {
                name: n.to_string(),
                path: r.to_string_lossy().into(),
            }
        })
        .collect()
}

#[test]
fn test_search_text_sent_to_client_fits_budget() {
    let tmp = tempfile::tempdir().unwrap();
    let files: Vec<(String, String)> = (0..40)
        .map(|i| {
            (
                format!("RefundService{i}.java"),
                format!("class RefundService{i} {{\n  // refund handling, ünïcode\n  void refund{i}() {{}}\n}}\n"),
            )
        })
        .collect();
    let files: Vec<(&str, String)> = files.iter().map(|(p, t)| (p.as_str(), t.clone())).collect();
    let repos = registered(tmp.path(), &["r"], &files);
    let db = store::connect_at(&tmp.path().join("i.db"), true).unwrap();
    let state = Mutex::new(State::default());
    Syncer::new().sync_all(&state, &repos, &db, None, false);
    let v = run(&db, &repos, &state, &Off, args("refund", 50), 4000).unwrap(); // RESPONSE_CHARS = 4000
    let text = text_of(v);
    let n = text.chars().count();
    assert!(text.contains("\"truncated\": true") && n <= 4000, "{n}");
}

#[test]
fn test_stale_names_the_failing_repo() {
    let tmp = tempfile::tempdir().unwrap();
    let repos = registered(
        tmp.path(),
        &["a", "b"],
        &[("A.java", "class Refund {}\n".into())],
    );
    std::fs::remove_dir_all(tmp.path().join("b")).unwrap(); // b's path is gone: its scan fails
    let db = store::connect_at(&tmp.path().join("i.db"), true).unwrap();
    let state = Mutex::new(State::default());
    Syncer::new().sync_all(&state, &repos, &db, None, false);
    let v = run(&db, &repos, &state, &Off, args("refund", 10), 16000).unwrap();
    let text = text_of(v);
    assert!(text.contains("\"stale\": [\n      \"b\"\n    ]"), "{text}");
}
