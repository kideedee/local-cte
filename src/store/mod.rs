//! The SQLite databases (all SQL lives here).
//!
//! One DB (WAL) holds every repo. One file per table group, all functions re-exported here. Functions take a
//! `&Connection` and never commit or close: the caller owns the transaction.
pub use rusqlite::Connection; // the handle type, so no module outside `store` names rusqlite
mod chunks;
mod connection;
mod files;
mod graph;
mod repos;
mod schema;
mod vectors;

pub use chunks::{ChunkIn, ChunkRow, FtsHit, chunk_rows, chunk_sig, fts_search, insert_chunks};
pub use connection::{
    begin, commit, connect, connect_at, connect_cache, connect_cache_at, rollback,
};
pub use files::{FileState, delete_file, file_count, insert_file, repo_files, touch_file};
pub use graph::{
    ClientTemplate, ConstRow, Edge, EdgeFrom, EdgeTo, GraphIn, RouteIn, RouteRow, ServerExpr,
    SymbolChunk, SymbolDef, all_consts, client_route_templates, delete_graph, edges_from, edges_to,
    insert_graph, route_rows, server_route_exprs, set_route_path, symbol_chunks, symbols_named,
};
pub use repos::{delete_repo, last_scan, last_scan_any, now_local, repo_stats, set_scan_time};
pub use schema::{CACHE_VERSION, SCHEMA_VERSION, ensure_cache_schema, ensure_schema};
pub use vectors::{
    cached_keys, get_vectors, prune_vectors, put_vectors, touch_vectors, vector_count,
};

/// `?,?,?` for an `IN (...)` list
pub(crate) fn marks(n: usize) -> String {
    vec!["?"; n].join(",")
}
