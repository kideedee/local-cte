//! Split a file into chunks, choosing the chunker by language (design D7).
//!
//! tree-sitter for code (`code`), one chunk per operation for OpenAPI, 60/10 line windows otherwise (`fallback`, also when
//! a specific chunker declines the file).
mod base;
mod code;
mod fallback;
mod openapi;

use crate::config;
use anyhow::Result;
pub use base::Chunk;
pub(crate) use code::parser;

/// Chunks of one file; never empty (an empty file yields one empty chunk so its path stays searchable).
pub fn chunk_file(rel: &str, lang: &str, kind: &str, text: &str) -> Result<Vec<Chunk>> {
    let mut out = None;
    if let Some((_, grammar)) = config::TS_LANGS.iter().find(|(l, _)| *l == lang) {
        out = code::chunk(text, grammar, kind)?;
    } else if lang == "yaml" || lang == "json" {
        out = openapi::chunk(rel, text, lang);
    }
    Ok(out.unwrap_or_else(|| fallback::chunk(text, kind)))
}
