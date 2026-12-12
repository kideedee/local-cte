//! Tool `related`: callers / callees of a symbol, or server handlers / clients of an HTTP route.
use super::super::mcp_app::ToolError;
use crate::config::Repo;
use crate::retrieve::related;
use crate::store::Connection;
use anyhow::Result;
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::Value;

#[derive(Deserialize, JsonSchema)]
pub struct Args {
    #[schemars(description = "Repo that owns the symbol, or the server of the route.")]
    pub repo: String,
    #[serde(default)]
    #[schemars(description = "Symbol name: `method`, `Class` or `Class.method`.")]
    pub symbol: Option<String>,
    #[serde(default)]
    #[schemars(description = "HTTP route, e.g. `POST /refunds/{id}` (method optional).")]
    pub route: Option<String>,
}

pub fn run(db: &Connection, repos: &[Repo], a: Args) -> Result<Value> {
    if !repos.iter().any(|r| r.name == a.repo) {
        let known: Vec<_> = repos.iter().map(|r| r.name.as_str()).collect();
        return Err(ToolError(format!(
            "unknown repo: {}; known: {}",
            a.repo,
            known.join(", ")
        ))
        .into());
    }
    let given = |o: &Option<String>| o.as_deref().is_some_and(|s| !s.trim().is_empty());
    if given(&a.symbol) == given(&a.route) {
        return Err(ToolError("give exactly one of symbol or route".into()).into());
    }
    if let Some(spec) = a.route.as_deref().filter(|s| !s.trim().is_empty()) {
        return related::route(db, &a.repo, spec.trim());
    }
    related::symbol(db, &a.repo, a.symbol.as_deref().unwrap_or("").trim())
}
