//! Tool `search`: validate the query and filters, run the hybrid search, attach index status to the results.
//! `status.stale` lists the repos whose last scan failed (their rows may be out of date); empty when all are current.
use super::super::mcp_app::ToolError;
use crate::config::Repo;
use crate::ingest::sync::State;
use crate::retrieve::semantic::Vectors;
use crate::retrieve::{assemble, fusion};
use crate::store::{self, Connection};
use anyhow::Result;
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::HashMap;
use std::sync::Mutex;

#[derive(Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Code,
    Api,
}

fn ten() -> i64 {
    10
}

#[derive(Deserialize, JsonSchema)]
pub struct Args {
    #[serde(default)]
    #[schemars(
        description = "Natural-language question in English (Vietnamese words are not indexed)."
    )]
    pub query: String,
    #[serde(default)]
    #[schemars(
        description = "Likely English identifiers / terms that code would contain (e.g. for 'where are refunds handled' pass ['refund', 'RefundService']). Greatly improves recall."
    )]
    pub keywords: Option<Vec<String>>,
    #[serde(default)]
    pub repos: Option<Vec<String>>,
    #[serde(default)]
    pub langs: Option<Vec<String>>,
    #[serde(default)]
    pub path_glob: Option<String>,
    #[serde(default)]
    #[schemars(extend("default" = null))]
    // the enum is a `$ref`, which carries no default of its own
    pub kind: Option<Kind>,
    #[serde(default = "ten")]
    pub k: i64,
}

/// `limit`: the response budget in characters (config::RESPONSE_CHARS in production).
pub fn run(
    db: &Connection,
    repos: &[Repo],
    state: &Mutex<State>,
    vectors: &dyn Vectors,
    a: Args,
    limit: usize,
) -> Result<Value> {
    let known: HashMap<String, String> = repos
        .iter()
        .map(|r| (r.name.clone(), r.path.clone()))
        .collect();
    let kw = a.keywords.clone().unwrap_or_default();
    if a.query.trim().is_empty() && !kw.iter().any(|x| !x.trim().is_empty()) {
        return Err(
            ToolError("query and keywords are both empty: provide at least one".into()).into(),
        );
    }
    if !(1..=50).contains(&a.k) {
        return Err(ToolError(format!("k must be between 1 and 50, got {}", a.k)).into());
    }
    let want = a.repos.clone().unwrap_or_default();
    let bad: Vec<&str> = want
        .iter()
        .filter(|r| !known.contains_key(*r))
        .map(String::as_str)
        .collect();
    if !bad.is_empty() {
        let names: Vec<_> = repos.iter().map(|r| r.name.as_str()).collect();
        return Err(ToolError(format!(
            "unknown repo: {}; known: {}",
            bad.join(", "),
            names.join(", ")
        ))
        .into());
    }
    if let Some(g) = a.path_glob.as_deref()
        && (g.trim().is_empty() || g.matches('[').count() != g.matches(']').count())
    {
        return Err(ToolError(format!("path_glob is not a valid glob: {g}")).into());
    }
    let kind = a.kind.as_ref().map(|k| match k {
        Kind::Code => "code",
        Kind::Api => "api",
    });
    let langs = a.langs.clone().unwrap_or_default();
    let results = fusion::search(
        db,
        vectors,
        &known,
        &a.query,
        &kw,
        &want,
        &langs,
        a.path_glob.as_deref(),
        kind,
        a.k as usize,
    )?;
    let (indexing, stale) = {
        let s = state.lock().expect("state mutex poisoned");
        (s.indexing, s.errors.keys().cloned().collect::<Vec<_>>())
    };
    let status = json!({"indexing": indexing, "stale": stale, "last_indexed_at": store::last_scan_any(db)?, "semantic": vectors.status(db)?});
    let (results, truncated) = assemble::fit_with(&results, &status, limit);
    Ok(json!({"results": results, "truncated": truncated, "status": status}))
}
