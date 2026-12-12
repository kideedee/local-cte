//! Keyword (BM25) retriever: query + keywords -> folded / split tokens -> chunk FTS search -> ranked chunks.
use super::Hit;
use crate::config;
use crate::store::{self, Connection};
use crate::text::{fold, parts};
use anyhow::Result;
use std::collections::HashSet;

pub fn tokens(query: &str, keywords: &[String]) -> Vec<String> {
    let (mut seen, mut out) = (HashSet::new(), vec![]);
    for text in std::iter::once(query).chain(keywords.iter().map(String::as_str)) {
        for w in config::TOKEN_WORD.find_iter(text) {
            let p = parts(w.as_str());
            let subs = if p.len() > 1 { &p[..] } else { &[] };
            for t in std::iter::once(w.as_str()).chain(subs.iter().map(String::as_str)) {
                let t = fold(t);
                if t.chars().count() > 1 && seen.insert(t.clone()) {
                    out.push(t);
                }
            }
        }
    }
    out.truncate(64);
    out
}

/// Top CANDIDATES chunks by BM25, best first.
pub fn hits(
    db: &Connection,
    toks: &[String],
    repos: &[String],
    langs: &[String],
    path_glob: Option<&str>,
    kind: Option<&str>,
) -> Result<Vec<Hit>> {
    if toks.is_empty() {
        return Ok(vec![]);
    }
    Ok(
        store::fts_search(db, toks, repos, langs, path_glob, kind, config::CANDIDATES)?
            .into_iter()
            .map(|r| Hit {
                repo: r.repo,
                path: r.path,
                kind: r.kind,
                start_line: r.start_line,
                end_line: r.end_line,
                symbol: r.symbol,
                ..Hit::default()
            })
            .collect(),
    )
}
