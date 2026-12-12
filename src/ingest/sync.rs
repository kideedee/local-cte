//! Incremental updates (design D8): poll each repo's file list + stat, re-hash changed files, one transaction per file.
//!
//! `poll_forever` is run by the server's indexer thread; the first pass is also the initial index, and after a crash it
//! resumes where it stopped because every file is committed on its own. `index_all` (CLI `reindex`) is the same sync with
//! the repo's rows dropped first, in one transaction, so readers keep seeing the old rows until the rebuild commits.
//! STATE (indexing flag + per-repo errors) is read by the MCP tools to report index status.
use super::chunk::chunk_file;
use super::select::{Rules, overrides, read_if_indexable};
use super::{graph, resolve};
use crate::config::{self, Repo};
use crate::sources;
use crate::store::{self, Connection};
use crate::text::{drop_vi, idents, parts};
use anyhow::{Context, Result};
use sha1::{Digest, Sha1};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::convert::Infallible;
use std::fmt;
use std::sync::{LazyLock, Mutex, MutexGuard};
use std::time::Duration;

/// What the MCP tools report: whether the first pass is still running, and per-repo error messages.
#[derive(Debug, Default)]
pub struct State {
    pub indexing: bool,
    pub errors: BTreeMap<String, String>, // repo name -> message
}
pub static STATE: Mutex<State> = Mutex::new(State {
    indexing: false,
    errors: BTreeMap::new(),
});
/// the indexer thread's `Syncer`: its skip and rule caches live as long as the daemon
static SYNCER: LazyLock<Mutex<Syncer>> = LazyLock::new(|| Mutex::new(Syncer::new()));

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().expect("state mutex poisoned")
}

/// A repo problem the user can act on (path not found, not a git tree): shown in `index_status`, not logged as a bug.
#[derive(Debug)]
pub struct RepoError(pub String);
impl fmt::Display for RepoError {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str(&self.0)
    }
}
impl std::error::Error for RepoError {}

type ReadFn = Box<dyn Fn(&str, &str, &[String], &[String]) -> Option<String> + Send + Sync>;
type IndexFn =
    Box<dyn Fn(&Connection, &str, &str, &str, i64, i64, &str) -> Result<()> + Send + Sync>;

/// The sync loop with the two steps tests replace (`read` and `index`) and the caches Python keeps in module globals.
pub struct Syncer {
    /// (repo, rel) -> (size, mtime_ns) of files select rejected, so polls don't re-read them
    skipped: HashMap<(String, String), (i64, i64)>,
    /// repo -> (include, exclude) seen on the last pass; a change re-checks every file once
    rules: HashMap<String, Rules>,
    pub read: ReadFn,
    pub index: IndexFn,
}

impl Default for Syncer {
    fn default() -> Self {
        Self::new()
    }
}

/// Insert one file with its chunks (caller commits). size/mtime must be the stat taken BEFORE reading text,
/// so a write racing the read leaves a newer stat on disk and the next poll re-indexes the file.
pub fn index_file(
    db: &Connection,
    name: &str,
    rel: &str,
    text: &str,
    size: i64,
    mtime: i64,
    now: &str,
) -> Result<()> {
    let (lang, kind) = sources::file_meta(rel);
    let mut words: Vec<String> = rel
        .replace(['/', '.'], " ")
        .split_whitespace()
        .map(String::from)
        .collect();
    words.extend(
        config::IDENT_WORD
            .find_iter(rel)
            .flat_map(|w| parts(w.as_str())),
    );
    let fid = store::insert_file(
        db,
        name,
        rel,
        size,
        mtime,
        &sha1(text),
        Some(&lang),
        kind,
        now,
    )?;
    let chunks = chunk_file(rel, &lang, kind, text)?;
    let rows: Vec<store::ChunkIn> = chunks
        .iter()
        .map(|c| {
            let (body, sym) = (drop_vi(&c.text), drop_vi(c.symbol.as_deref().unwrap_or("")));
            store::ChunkIn {
                start_line: c.start as i64,
                end_line: c.end as i64,
                kind: c.kind.clone(),
                idents: idents(&format!("{body} {sym}")),
                hash: chunk_hash(name, rel, c.symbol.as_deref(), &c.text),
                symbol: c.symbol.clone(),
                body,
            }
        })
        .collect();
    store::insert_chunks(db, fid, &words.join(" "), &rows)?;
    // a graph failure must not lose the file's chunks
    if let Err(e) =
        graph::extract(&lang, text, &chunks).and_then(|g| store::insert_graph(db, fid, &g))
    {
        log::error!("graph extraction failed: {name}/{rel}: {e:#}");
    }
    Ok(())
}

/// What the embedding model sees (design D9): `repo/path`, symbol, chunk text, without Vietnamese words.
pub fn embed_text(repo: &str, rel: &str, symbol: Option<&str>, text: &str) -> String {
    format!(
        "{repo}/{rel}\n{}\n{}",
        drop_vi(symbol.unwrap_or("")),
        drop_vi(text)
    )
}

/// sha1 of the embed text; the vector cache key is `embedding::key(model, this hash)`.
pub fn chunk_hash(repo: &str, rel: &str, symbol: Option<&str>, text: &str) -> String {
    sha1(&embed_text(repo, rel, symbol, text))
}

pub fn sha1(text: &str) -> String {
    hex::encode(Sha1::digest(text.as_bytes()))
}

impl Syncer {
    pub fn new() -> Self {
        Syncer {
            skipped: HashMap::new(),
            rules: HashMap::new(),
            read: Box::new(read_if_indexable),
            index: Box::new(index_file),
        }
    }

    /// Bring one repo's rows in line with its working tree; returns number of files added/changed/deleted.
    /// full=true drops the repo's rows first (rebuild) and commits once at the end. A `RepoError` (path not found /
    /// not git) is returned before touching rows.
    pub fn sync_repo(
        &mut self,
        db: &Connection,
        name: &str,
        root: &str,
        full: bool,
    ) -> Result<usize> {
        let rels = sources::list_files(root).map_err(|e| RepoError(e.to_string()))?;
        let rules = overrides(root)?;
        let (include, exclude) = &rules;
        // unknown or changed include/exclude: stat shortcuts can't be trusted, re-check every file (also once per daemon start)
        let recheck = full || self.rules.get(name) != Some(&rules);
        if recheck {
            self.skipped.retain(|k, _| k.0 != name);
        }
        // rebuild: one transaction, readers never see a half-empty repo
        let commit = |db: &Connection| if full { Ok(()) } else { store::commit(db) };
        if full {
            store::begin(db)?;
            store::delete_repo(db, name)?;
        }
        let known = store::repo_files(db, name)?;
        let now = store::now_local(db)?;
        let (mut changed, mut present) = (0, HashSet::new());
        for rel in &rels {
            let path = std::path::Path::new(root).join(rel);
            let Ok((size, mtime)) = sources::file_stat(&path.to_string_lossy()) else {
                continue; // tracked but deleted, or dangling symlink
            };
            let (size, mtime) = (size as i64, mtime);
            present.insert(rel.clone());
            let row = known.get(rel);
            if !recheck && row.is_some_and(|r| (r.size, r.mtime_ns) == (Some(size), Some(mtime))) {
                continue;
            }
            let key = (name.to_string(), rel.clone());
            if !recheck && row.is_none() && self.skipped.get(&key) == Some(&(size, mtime)) {
                continue;
            }
            let Some(text) = (self.read)(root, rel, include, exclude) else {
                if let Some(r) = row {
                    store::begin(db)?;
                    store::delete_file(db, r.id)?;
                    commit(db)?;
                    changed += 1;
                }
                self.skipped.insert(key, (size, mtime));
                continue;
            };
            self.skipped.remove(&key);
            store::begin(db)?;
            match row {
                Some(r) if r.sha1.as_deref() == Some(sha1(&text).as_str()) => {
                    store::touch_file(db, r.id, size, mtime)?
                }
                _ => {
                    if let Some(r) = row {
                        store::delete_file(db, r.id)?;
                    }
                    (self.index)(db, name, rel, &text, size, mtime, &now)?;
                    changed += 1;
                }
            }
            commit(db)?;
        }
        for (rel, row) in &known {
            if !present.contains(rel) {
                store::begin(db)?;
                store::delete_file(db, row.id)?;
                commit(db)?;
                changed += 1;
            }
        }
        self.rules.insert(name.to_string(), rules);
        if changed > 0 {
            // constants of this repo may complete route paths of any repo
            store::begin(db)?;
            resolve::resolve_routes(db)?;
        }
        if changed > 0 || store::last_scan(db, name)?.is_none() {
            store::begin(db)?;
            store::set_scan_time(db, name, &now)?;
        }
        store::commit(db)?;
        Ok(changed)
    }

    /// One pass over `repos` (or just `only`); errors are recorded per repo in `state`, other repos continue.
    pub fn sync_all(
        &mut self,
        state: &Mutex<State>,
        repos: &[Repo],
        db: &Connection,
        only: Option<&str>,
        full: bool,
    ) {
        // removed repos must not keep the index "stale"
        lock(state)
            .errors
            .retain(|k, _| repos.iter().any(|r| &r.name == k));
        for r in repos.iter().filter(|r| only.is_none_or(|o| o == r.name)) {
            let res = self.sync_repo(db, &r.name, &r.path, full);
            let msg = match res {
                Ok(_) => None,
                Err(e) => {
                    // a failed rebuild must not leave its half-done transaction for the next repo to commit
                    if let Err(e) = store::rollback(db) {
                        log::error!("rollback failed: {e:#}");
                    }
                    Some(match e.downcast_ref::<RepoError>() {
                        Some(re) => re.0.clone(), // keep existing rows, report in index_status
                        None => {
                            log::error!("sync failed: {}: {e:#}", r.name);
                            "internal error, see daemon.log".to_string()
                        }
                    })
                }
            };
            let mut s = lock(state);
            match msg {
                Some(m) => s.errors.insert(r.name.clone(), m),
                None => s.errors.remove(&r.name),
            };
        }
    }
}

/// `Syncer::sync_repo` on the daemon's shared caches.
pub fn sync_repo(db: &Connection, name: &str, root: &str, full: bool) -> Result<usize> {
    lock(&SYNCER).sync_repo(db, name, root, full)
}

/// One pass over the registered repos on the shared STATE.
pub fn sync_all(db: &Connection, only: Option<&str>, full: bool) -> Result<()> {
    let repos = config::load()?.repos;
    lock(&SYNCER).sync_all(&STATE, &repos, db, only, full);
    Ok(())
}

/// Full rebuild of registered repos (CLI `reindex`); caller holds the index lock. rebuild: see `store::connect`.
pub fn index_all(only: Option<&str>, rebuild: bool) -> Result<()> {
    let db = store::connect(rebuild)?;
    sync_all(&db, only, true)
}

pub fn poll_forever(interval: Duration) -> Result<Infallible> {
    let db = store::connect(true)?;
    lock(&STATE).indexing = true; // until the first pass that ran = initial index
    loop {
        let pass = || -> Result<()> {
            match sources::index_lock(Duration::ZERO)? {
                Some(_lock) => {
                    sync_all(&db, None, false)?;
                    lock(&STATE).indexing = false;
                }
                None => log::debug!("index lock held elsewhere, skipping pass"),
            }
            Ok(())
        };
        if let Err(e) = pass().context("poll failed") {
            log::error!("{e:#}");
        }
        std::thread::sleep(interval);
    }
}
