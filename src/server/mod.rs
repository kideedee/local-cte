//! The interface layer Claude Code talks to: the daemon (HTTP server running MCP over streamable HTTP + the background
//! indexer) and the MCP tools. The only module allowed to use tokio, axum, rmcp and spawn threads.
pub mod daemon;
pub mod mcp_app;
pub mod tools;
