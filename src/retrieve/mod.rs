//! The query side, turning a query into ranked results.
//!
//! One module per retriever (`lexical`, `semantic`, `symbol`), line localisation and rank fusion
//! (RRF + grouping by file); `assemble` dedupes overlapping chunks and keeps the response in budget.
//! Depends only on config, sources, text, embedding and store; never uses `ingest` or `server`.
pub mod assemble;
pub mod fusion;
pub mod lexical;
pub mod localise;
pub mod related;
pub mod semantic;
pub mod symbol;

use serde::Serialize;

/// A chunk on its way through retrieval: the retrievers fill the location, fusion adds `score` and `why`, the final
/// grouping adds `snippet`. Fields are in the order of the `search` response.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Hit {
    pub repo: String,
    pub path: String,
    pub start_line: i64,
    pub end_line: i64,
    pub symbol: Option<String>,
    pub kind: String,
    pub score: f64,
    pub why: Vec<String>,
    pub snippet: String,
}
