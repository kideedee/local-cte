//! Raw file, path and git I/O.
//!
//! The only place (with `config.rs`) that reads files, stats them, runs git or matches globs.
//! Holds no indexing policy (what to index is decided in `ingest::select`) and imports only `config`.
mod download;
mod files;
mod git;
mod paths;

pub use download::fetch;
pub use files::{all_exist, file_size, file_stat, index_lock, index_lock_at, read_text, read_toml};
pub use git::{is_git_tree, list_files};
pub use paths::{file_meta, fnmatchcase, glob_re, matches};
