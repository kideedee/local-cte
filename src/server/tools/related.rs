//! Tool `related`: callers / callees of a symbol, or server handlers / clients of an HTTP route.
//! The code graph arrives in group 6: until then every lookup answers `found = false`.
use super::super::mcp_app::ToolError;
use crate::config::{self, Repo};
use crate::text::route_norm;
use anyhow::Result;
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{Value, json};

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

pub fn run(repos: &[Repo], a: Args) -> Result<Value> {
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
        let spec = spec.trim();
        let (head, rest) = spec.split_once(' ').unwrap_or((spec, ""));
        let path = if !rest.is_empty() && config::JAXRS.contains(&head.to_uppercase().as_str()) {
            rest
        } else {
            spec
        };
        return Ok(
            json!({"found": false, "route": route_norm(path), "handlers": [], "clients": []}),
        );
    }
    Ok(
        json!({"found": false, "definitions": [], "callers": [], "callees": [], "inherited_by": [], "imported_by": []}),
    )
}
