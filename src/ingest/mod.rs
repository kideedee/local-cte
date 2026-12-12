//! The indexing side, turning repo files into store rows.
//!
//! Decides which files to index (`select`), cuts files into chunks (`chunk`), and keeps the index in line with the
//! working trees, rebuilds it and holds the shared indexing STATE (`sync`).
//! Depends only on config, sources, text, embedding and store; never uses `retrieve` or `server`.
pub mod chunk;
pub mod embed;
pub mod graph;
pub mod resolve;
pub mod routes;
pub mod select;
pub mod sync;
