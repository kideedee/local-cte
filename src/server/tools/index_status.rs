//! Tool `index_status`: per-repo file / chunk counts, last scan time and indexing errors.
use crate::config::Repo;
use crate::ingest::sync::State;
use crate::retrieve::semantic::Vectors;
use crate::store::{self, Connection};
use anyhow::Result;
use serde_json::{Value, json};
use std::sync::Mutex;

pub fn schema() -> Value {
    json!({"properties": {}, "title": "index_statusArguments", "type": "object"})
}

pub fn run(
    db: &Connection,
    repos: &[Repo],
    state: &Mutex<State>,
    vectors: &dyn Vectors,
) -> Result<Value> {
    let emb = vectors.embedded(db)?;
    let (indexing, errors) = {
        let s = state.lock().expect("state mutex poisoned");
        (s.indexing, s.errors.clone())
    };
    let mut out = vec![];
    for r in repos {
        let (files, chunks) = store::repo_stats(db, &r.name)?;
        out.push(json!({"repo": r.name, "files": files, "chunks": chunks, "embedded": emb.get(&r.name).copied().unwrap_or(0),
            "last_scan": store::last_scan(db, &r.name)?, "error": errors.get(&r.name)}));
    }
    let sem = vectors.status(db)?;
    let mut v = json!({"repos": out, "indexing": indexing, "semantic": sem});
    if sem == "unavailable" {
        v["hint"] = json!("run `context-engine download-models`");
    }
    Ok(v)
}
