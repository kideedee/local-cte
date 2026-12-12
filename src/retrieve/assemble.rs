//! Response assembly (design D10): drop chunks that overlap a better chunk of the same file, keep the serialized
//! response within RESPONSE_CHARS.
use super::Hit;
use crate::config;
use serde::Serialize;
use std::collections::HashMap;

/// `chunks` best first; a chunk whose line range overlaps an already kept chunk of the same file is dropped.
pub fn dedupe(chunks: Vec<Hit>) -> Vec<Hit> {
    let mut kept: HashMap<(String, String), Vec<(i64, i64)>> = HashMap::new();
    let mut out = vec![];
    for c in chunks {
        let k = kept.entry((c.repo.clone(), c.path.clone())).or_default();
        if !k.iter().any(|&(s, e)| c.start_line <= e && s <= c.end_line) {
            k.push((c.start_line, c.end_line));
            out.push(c);
        }
    }
    out
}

/// Drop results from the tail until the whole response (`{results, status, truncated}`) is <= RESPONSE_CHARS.
/// Returns (results, truncated). Measured as MCP sends it to the client: pretty-printed JSON, 2-space indent,
/// non-ASCII kept, in code points.
pub fn fit<T: Serialize + Clone>(results: &[T], status: &impl Serialize) -> (Vec<T>, bool) {
    fit_with(results, status, config::RESPONSE_CHARS)
}

pub fn fit_with<T: Serialize + Clone>(
    results: &[T],
    status: &impl Serialize,
    limit: usize,
) -> (Vec<T>, bool) {
    let size = |rs: &[T]| {
        let body = serde_json::json!({"results": rs, "status": status, "truncated": true});
        serde_json::to_string_pretty(&body).map_or(usize::MAX, |s| s.chars().count())
    };
    let mut out = results.to_vec();
    while !out.is_empty() && size(&out) > limit {
        out.pop();
    }
    let truncated = out.len() < results.len();
    (out, truncated)
}
