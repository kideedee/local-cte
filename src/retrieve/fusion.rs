//! Rank fusion (design D10): Reciprocal Rank Fusion (k = RRF_K) over the BM25, vector and symbol-match chunk lists, then
//! grouping by file (a file ranks by its best chunk, at most FILE_CHUNKS chunks per file, k files) and snippets.
//! `why` lists the contributing signals.
use super::semantic::Vectors;
use super::{Hit, assemble, lexical, localise, symbol};
use crate::config::{self, RrfWeights};
use crate::store::Connection;
use anyhow::Result;
use std::collections::HashMap;
use std::path::Path;

/// `lists`: signal name -> ranked chunks. Returns chunks (each with score, why) by descending RRF score.
pub fn fuse(lists: &[(&str, Vec<Hit>)]) -> Vec<Hit> {
    fuse_with(lists, &config::RRF_WEIGHTS)
}

pub fn fuse_with(lists: &[(&str, Vec<Hit>)], weights: &RrfWeights) -> Vec<Hit> {
    let mut acc: Vec<Hit> = vec![];
    let mut index: HashMap<(String, String, i64, i64), usize> = HashMap::new();
    for (signal, chunks) in lists {
        for (rank, c) in chunks.iter().enumerate() {
            let key = (c.repo.clone(), c.path.clone(), c.start_line, c.end_line);
            let i = *index.entry(key).or_insert_with(|| {
                acc.push(Hit {
                    score: 0.0,
                    why: vec![],
                    ..c.clone()
                });
                acc.len() - 1
            });
            acc[i].score += weights.of(signal) / (config::RRF_K + (rank + 1) as f64);
            acc[i].why.push(signal.to_string());
        }
    }
    // ties broken by location, so a rebuilt index (new chunk ids, other FTS row order) ranks the same
    acc.sort_by(|a, b| {
        b.score
            .total_cmp(&a.score)
            .then_with(|| (&a.repo, &a.path, a.start_line).cmp(&(&b.repo, &b.path, b.start_line)))
    });
    acc
}

/// Python's `round(x, 6)`: the exactly rounded decimal, not `(x * 1e6).round() / 1e6`.
fn round6(x: f64) -> f64 {
    format!("{x:.6}").parse().unwrap_or(x)
}

/// Up to k files (best chunk first, at most FILE_CHUNKS chunks each), as a flat list of chunk results.
#[allow(clippy::too_many_arguments)] // the search filters, as the `search` tool passes them
pub fn search(
    db: &Connection,
    vectors: &dyn Vectors,
    repo_paths: &HashMap<String, String>,
    query: &str,
    keywords: &[String],
    repos: &[String],
    langs: &[String],
    path_glob: Option<&str>,
    kind: Option<&str>,
    k: usize,
) -> Result<Vec<Hit>> {
    let toks = lexical::tokens(query, keywords);
    // list order is Python's: bm25, sym, vec; it decides `why` order
    let mut lists = vec![
        (
            "bm25",
            lexical::hits(db, &toks, repos, langs, path_glob, kind)?,
        ),
        (
            "sym",
            symbol::hits(db, query, keywords, repos, langs, path_glob, kind)?,
        ),
    ];
    match vectors.hits(db, query, keywords, repos, langs, path_glob, kind) {
        Ok(v) => lists.push(("vec", v)),
        // a broken model must not take lexical search down
        Err(e) => log::error!("semantic search failed, using bm25 only: {e:#}"),
    }
    let mut files: Vec<((String, String), Vec<Hit>)> = vec![];
    let mut at: HashMap<(String, String), usize> = HashMap::new();
    for c in assemble::dedupe(fuse(&lists)) {
        let key = (c.repo.clone(), c.path.clone());
        let i = *at.entry(key.clone()).or_insert_with(|| {
            files.push((key, vec![]));
            files.len() - 1
        });
        files[i].1.push(c);
    }
    let mut out = vec![];
    for ((repo, rel), chunks) in files.into_iter().take(k) {
        let root = repo_paths.get(&repo).map_or("", String::as_str);
        let file = Path::new(root).join(&rel).to_string_lossy().into_owned();
        for c in chunks.into_iter().take(config::FILE_CHUNKS) {
            out.push(Hit {
                score: round6(c.score),
                snippet: localise::snippet(&file, &toks, c.start_line, c.end_line),
                ..c
            });
        }
    }
    Ok(out)
}
