//! Symbol retriever (design D10): identifiers in the query / keywords matched against definition names of the code graph.
//!
//! Identifier-shaped words of the query (camelCase, snake_case) and every keyword of 4+ letters (not in the stop-list) must
//! equal a symbol name; keywords also match as a prefix (`refund` -> RefundService). Plain English words of the query are
//! ignored: they matched classes like `File` or `Service` and pushed the right chunks down. Case-insensitive. Returns the
//! chunks holding the matched definitions.
use super::Hit;
use crate::config;
use crate::store::{self, Connection};
use anyhow::Result;
use std::collections::HashSet;

fn words(text: &str, plain: bool) -> Vec<String> {
    config::SYMBOL_WORD
        .find_iter(text)
        .map(|m| m.as_str())
        .filter(|w| {
            w.len() >= config::MIN_SYMBOL
                && !config::STOP_NAMES.contains(&w.to_lowercase().as_str())
                && (plain || config::SYMBOL_SHAPED.is_match(w))
        })
        .map(str::to_lowercase)
        .collect()
}

fn dedupe(v: Vec<String>) -> Vec<String> {
    let mut seen = HashSet::new();
    v.into_iter().filter(|w| seen.insert(w.clone())).collect()
}

/// Up to SYMBOL_CANDIDATES chunks, exact name matches first, same shape as `lexical::hits`.
pub fn hits(
    db: &Connection,
    query: &str,
    keywords: &[String],
    repos: &[String],
    langs: &[String],
    path_glob: Option<&str>,
    kind: Option<&str>,
) -> Result<Vec<Hit>> {
    let kw: Vec<String> = keywords.iter().flat_map(|k| words(k, true)).collect();
    let exact = dedupe([words(query, false), kw.clone()].concat());
    let rows = store::symbol_chunks(
        db,
        &exact,
        &dedupe(kw),
        repos,
        langs,
        path_glob,
        kind,
        config::SYMBOL_CANDIDATES * 3,
    )?;
    let mut seen = HashSet::new();
    Ok(rows
        .into_iter()
        .filter(|r| seen.insert((r.repo.clone(), r.path.clone(), r.start_line, r.end_line))) // a chunk with several matched symbols counts once
        .take(config::SYMBOL_CANDIDATES)
        .map(|r| Hit {
            repo: r.repo,
            path: r.path,
            start_line: r.start_line,
            end_line: r.end_line,
            symbol: r.symbol,
            kind: r.kind,
            ..Hit::default()
        })
        .collect())
}
