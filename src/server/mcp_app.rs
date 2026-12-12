//! The MCP server object: name, instructions, the three tools and the error wrapper that turns unexpected errors into
//! a clean tool error. Tool bodies are sync (DB + search) and run on `spawn_blocking`.
use super::tools::{index_status, related, search};
use crate::config;
use crate::ingest::sync::STATE;
use crate::retrieve::semantic::Daemon;
use crate::store;
use anyhow::{Result, anyhow};
use rmcp::model::{
    CallToolRequestParams, CallToolResponse, CallToolResult, ContentBlock, Implementation,
    JsonObject, ListToolsResult, PaginatedRequestParams, ServerCapabilities, ServerConfig, Tool,
};
use rmcp::service::RequestContext;
use rmcp::{ErrorData, RoleServer, ServerHandler};
use serde::de::DeserializeOwned;
use serde_json::Value;
use std::fmt;

/// An input error the caller can act on: its text goes to the client as is.
#[derive(Debug)]
pub struct ToolError(pub String);
impl fmt::Display for ToolError {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str(&self.0)
    }
}
impl std::error::Error for ToolError {}

fn schema_of<T: schemars::JsonSchema>() -> JsonObject {
    match serde_json::to_value(schemars::schema_for!(T)) {
        Ok(Value::Object(o)) => o,
        _ => JsonObject::new(),
    }
}

pub fn tools() -> Vec<Tool> {
    let status = match index_status::schema() {
        Value::Object(o) => o,
        _ => JsonObject::new(),
    };
    vec![
        Tool::new(
            "search",
            config::SEARCH_DESCRIPTION,
            schema_of::<search::Args>(),
        ),
        Tool::new(
            "related",
            config::RELATED_DESCRIPTION,
            schema_of::<related::Args>(),
        ),
        Tool::new("index_status", config::INDEX_STATUS_DESCRIPTION, status),
    ]
}

/// A successful result: the response object as `structuredContent` and as one text item, pretty-printed (2-space
/// indent, non-ASCII kept) as Python's server provides it and the eval scripts read it.
pub fn ok(v: Value) -> CallToolResult {
    let text = serde_json::to_string_pretty(&v).unwrap_or_default();
    let mut r = CallToolResult::success(vec![ContentBlock::text(text)]);
    r.structured_content = Some(v);
    r
}

fn fail(msg: impl Into<String>) -> CallToolResult {
    CallToolResult::error(vec![ContentBlock::text(msg)])
}

fn args<T: DeserializeOwned>(a: Option<JsonObject>) -> Result<T> {
    serde_json::from_value(Value::Object(a.unwrap_or_default()))
        .map_err(|e| anyhow!(ToolError(format!("invalid arguments: {e}"))))
}

/// `f` fails with `ToolError` for input errors (text passed on); anything else is logged and hidden. As on Python's
/// wire, both texts carry the framework prefix `Error executing tool <name>: ` (Python's `internal error` is itself a ToolError).
pub fn tool_errors(name: &str, f: impl FnOnce() -> Result<Value>) -> CallToolResult {
    match f() {
        Ok(v) => ok(v),
        Err(e) => match e.downcast_ref::<ToolError>() {
            Some(t) => fail(format!("Error executing tool {name}: {}", t.0)),
            None => {
                log::error!("tool {name} failed: {e:#}");
                fail(format!(
                    "Error executing tool {name}: internal error, see daemon.log"
                ))
            }
        },
    }
}

/// Run one tool call against the real home (config.toml, index.db) and the shared indexing STATE.
pub fn call(name: &str, a: Option<JsonObject>) -> CallToolResult {
    tool_errors(name, || match name {
        "search" => {
            let a: search::Args = args(a)?;
            let db = store::connect(true)?;
            search::run(
                &db,
                &config::load()?.repos,
                &STATE,
                &Daemon,
                a,
                config::RESPONSE_CHARS,
            )
        }
        "related" => {
            let a: related::Args = args(a)?;
            let db = store::connect(true)?;
            related::run(&db, &config::load()?.repos, a)
        }
        "index_status" => {
            let db = store::connect(true)?;
            index_status::run(&db, &config::load()?.repos, &STATE, &Daemon)
        }
        _ => Err(ToolError(format!("Unknown tool: {name}")).into()),
    })
}

#[derive(Clone, Default)]
pub struct ContextEngine;

impl ServerHandler for ContextEngine {
    fn get_info(&self) -> ServerConfig {
        ServerConfig::new(ServerCapabilities::builder().enable_tools().build())
            .with_server_info(Implementation::new(
                config::SERVER_NAME,
                env!("CARGO_PKG_VERSION"),
            ))
            .with_instructions(config::SERVER_INSTRUCTIONS)
    }

    async fn list_tools(
        &self,
        _request: Option<PaginatedRequestParams>,
        _context: RequestContext<RoleServer>,
    ) -> Result<ListToolsResult, ErrorData> {
        Ok(ListToolsResult::with_all_items(tools()))
    }

    async fn call_tool(
        &self,
        request: CallToolRequestParams,
        _context: RequestContext<RoleServer>,
    ) -> Result<CallToolResponse, ErrorData> {
        let r = tokio::task::spawn_blocking(move || call(&request.name, request.arguments))
            .await
            .map_err(|e| ErrorData::internal_error(e.to_string(), None))?;
        Ok(r.into())
    }
}
