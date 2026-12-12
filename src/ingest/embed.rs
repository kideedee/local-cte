//! Embedding worker (design D9): fills the vector cache for every chunk whose key is missing, then keeps watching.
//!
//! `embed_forever` runs in the daemon's embedder thread. A pass lists all chunks of index.db, queues only those whose
//! cache key (`embedding::key(model, chunks.hash)`) is absent, re-reads and re-chunks the owning files to get the text
//! (index.db stores none), embeds in batches and commits after each batch, so a restart resumes where it stopped and
//! an edit of one method embeds one chunk. A file that changed since indexing yields no matching hash: skipped until
//! the indexer catches up.
use super::chunk::chunk_file;
use super::sync::{chunk_hash, embed_text};
use crate::config::{self, Repo};
use crate::embedding::{self, Embed};
use crate::{sources, store};
use anyhow::Result;
use std::collections::{HashMap, HashSet};
use std::convert::Infallible;
use std::path::Path;
use std::time::{Duration, Instant};
use store::Connection;

/// Embed `batch` (key, text) pairs and commit them to the cache.
fn flush(cache: &Connection, emb: &dyn Embed, batch: &mut Vec<(String, String)>) -> Result<usize> {
    if batch.is_empty() {
        return Ok(0);
    }
    let texts: Vec<String> = batch.iter().map(|(_, t)| t.clone()).collect();
    let rows: Vec<(String, Vec<u8>)> = batch
        .iter()
        .zip(emb.embed(&texts, false)?)
        .map(|((k, _), v)| {
            let b = embedding::to_int8(&v).iter().map(|&x| x as u8).collect();
            (k.clone(), b)
        })
        .collect();
    store::begin(cache)?;
    store::put_vectors(cache, &rows)?;
    store::commit(cache)?;
    let n = batch.len();
    batch.clear();
    Ok(n)
}

/// One pass; returns the number of chunks embedded. `repos`: the registered repos (name -> root of the files to re-read).
pub fn embed_pass(
    db: &Connection,
    cache: &Connection,
    repos: &[Repo],
    emb: &dyn Embed,
) -> Result<usize> {
    let roots: HashMap<&str, &str> = repos
        .iter()
        .map(|r| (r.name.as_str(), r.path.as_str()))
        .collect();
    let have = store::cached_keys(cache)?;
    // (repo, rel) -> wanted keys, in chunk row order
    let mut order: Vec<(String, String)> = vec![];
    let mut want: HashMap<(String, String), HashSet<String>> = HashMap::new();
    for c in store::chunk_rows(db)? {
        let k = embedding::key(emb.name(), &c.hash);
        if !have.contains(&k) {
            let f = (c.repo, c.path);
            want.entry(f.clone())
                .or_insert_with(|| {
                    order.push(f);
                    HashSet::new()
                })
                .insert(k);
        }
    }
    let (mut done, mut batch, t0) = (0, vec![], Instant::now());
    for (repo, rel) in order {
        let Some(keys) = want.get_mut(&(repo.clone(), rel.clone())) else {
            continue;
        };
        let path = Path::new(roots.get(repo.as_str()).copied().unwrap_or(""))
            .join(&rel)
            .to_string_lossy()
            .into_owned();
        let Some(text) = sources::read_text(&path, Some(config::MAX_SIZE)) else {
            continue;
        };
        let (lang, kind) = sources::file_meta(&rel);
        for c in chunk_file(&rel, &lang, kind, &text)? {
            let k = embedding::key(
                emb.name(),
                &chunk_hash(&repo, &rel, c.symbol.as_deref(), &c.text),
            );
            if keys.remove(&k) {
                batch.push((k, embed_text(&repo, &rel, c.symbol.as_deref(), &c.text)));
            }
        }
        if batch.len() >= config::EMBED_FLUSH {
            done += flush(cache, emb, &mut batch)?;
        }
    }
    done += flush(cache, emb, &mut batch)?;
    if done > 0 {
        let s = t0.elapsed().as_secs_f64();
        log::info!(
            "embedded {done} chunks with {} in {s:.1}s ({:.1} chunks/s)",
            emb.name(),
            done as f64 / s
        );
    }
    Ok(done)
}

fn in_use_keys(db: &Connection, model: &str) -> Result<Vec<String>> {
    Ok(store::chunk_rows(db)?
        .iter()
        .map(|c| embedding::key(model, &c.hash))
        .collect())
}

/// Drop cached vectors unused for CACHE_PRUNE_DAYS; the keys the index still needs are touched first, so a daemon that
/// was off for longer than that keeps them. Returns how many were dropped.
pub fn prune(db: &Connection, cache: &Connection, emb: Option<&dyn Embed>) -> Result<usize> {
    store::begin(cache)?;
    if let Some(e) = emb {
        store::touch_vectors(cache, &in_use_keys(db, e.name())?)?;
    }
    let n = store::prune_vectors(cache, config::CACHE_PRUNE_DAYS)?;
    store::commit(cache)?;
    Ok(n)
}

pub fn embed_forever(interval: Duration) -> Result<Infallible> {
    let (cache, db) = (store::connect_cache()?, store::connect(true)?);
    let emb = embedding::get()?;
    let n = prune(&db, &cache, emb.as_deref().map(|e| e as &dyn Embed))?;
    log::info!("pruned {n} unused vectors");
    let mut last_touch: Option<Instant> = None;
    let mut last_sig = None;
    loop {
        let mut round = || -> Result<()> {
            // wait for the first index pass: batches cut from a half-built index give other vectors (int8 batch quantisation)
            if super::sync::STATE
                .lock()
                .expect("state mutex poisoned")
                .indexing
            {
                return Ok(());
            }
            let Some(emb) = embedding::get()? else {
                return Ok(());
            };
            // nothing to do while chunks and cache are unchanged: skip the full scan of both
            // (a chunk skipped because its file changed after indexing gets new ids once re-indexed)
            let sig = (
                emb.name().to_string(),
                store::chunk_sig(&db)?,
                store::vector_count(&cache)?,
            );
            if last_sig.as_ref() != Some(&sig) {
                embed_pass(&db, &cache, &config::load()?.repos, &*emb)?;
                last_sig = Some(sig);
            }
            if last_touch.is_none_or(|t| t.elapsed().as_secs() > config::TOUCH_SECONDS) {
                store::begin(&cache)?;
                store::touch_vectors(&cache, &in_use_keys(&db, emb.name())?)?;
                store::commit(&cache)?;
                last_touch = Some(Instant::now());
            }
            Ok(())
        };
        if let Err(e) = round() {
            log::error!("embedding pass failed: {e:#}");
            let _ = store::rollback(&cache);
        }
        std::thread::sleep(interval);
    }
}
