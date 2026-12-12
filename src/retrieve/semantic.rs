//! Vector retriever (design D9): the int8 vectors of all chunks that have one, held in one flat matrix, brute-force dot product.
//!
//! The matrix is rebuilt when the chunk set or the cache changes (checked per query, two cheap counts); rows of keys
//! already in the matrix are copied, only new keys are read from embed-cache.db. Kept as f32 so a query is plain
//! multiply-adds. Status: unavailable (model files missing), building (some chunks have no vector yet), ready.
use super::Hit;
use crate::config::{self, VEC_CANDIDATES};
use crate::embedding::{self, Embed};
use crate::sources::fnmatchcase;
use crate::store::{self, Connection};
use anyhow::Result;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Mutex;

struct Meta {
    repo: String,
    path: String,
    lang: Option<String>,
    kind: String,
    start_line: i64,
    end_line: i64,
    symbol: Option<String>,
}

#[derive(Default)]
struct Ix {
    sig: Option<(String, (i64, i64), i64)>, // model, chunk_sig, vector count
    rows: HashMap<String, usize>,           // cache key -> row of `m`
    meta: Vec<Meta>,
    m: Vec<f32>, // meta.len() x dim, row-major
    dim: usize,
    total: usize, // chunks in the index, with or without a vector
}

/// The in-RAM matrix plus where the vector cache lives (None = the real home's embed-cache.db).
pub struct Semantic {
    ix: Mutex<Option<Ix>>,
    cache: Option<PathBuf>,
}

/// The daemon's matrix.
pub static SEMANTIC: Semantic = Semantic::new();

impl Semantic {
    pub const fn new() -> Self {
        Semantic {
            ix: Mutex::new(None),
            cache: None,
        }
    }

    pub fn at(cache: PathBuf) -> Self {
        Semantic {
            ix: Mutex::new(None),
            cache: Some(cache),
        }
    }

    /// Bring the matrix in line with index.db + cache (callers hold the lock).
    fn sync<'a>(&self, slot: &'a mut Option<Ix>, db: &Connection, model: &str) -> Result<&'a Ix> {
        let cache = match &self.cache {
            Some(p) => store::connect_cache_at(p)?,
            None => store::connect_cache()?,
        };
        let sig = (
            model.to_string(),
            store::chunk_sig(db)?,
            store::vector_count(&cache)?,
        );
        let old = slot.take().unwrap_or_default();
        if old.sig.as_ref() == Some(&sig) {
            return Ok(slot.insert(old));
        }
        let rows = store::chunk_rows(db)?;
        let keyed: Vec<(String, &store::ChunkRow)> = rows
            .iter()
            .map(|r| (embedding::key(model, &r.hash), r))
            .collect();
        // another model: other vectors
        let (old_rows, old_m, old_dim) = match &old.sig {
            Some(s) if s.0 != model => (HashMap::new(), vec![], 0),
            _ => (old.rows, old.m, old.dim),
        };
        let missing: Vec<String> = keyed
            .iter()
            .filter(|(k, _)| !old_rows.contains_key(k))
            .map(|(k, _)| k.clone())
            .collect();
        let new = store::get_vectors(&cache, &missing)?;
        let keyed: Vec<_> = keyed
            .into_iter()
            .filter(|(k, _)| old_rows.contains_key(k) || new.contains_key(k))
            .collect();
        // shortcut: rebuilt on every change (old rows copied, new ones read), fine up to ~100k chunks; make it incremental beyond that
        let dim = if !old_m.is_empty() {
            old_dim
        } else {
            keyed
                .first()
                .map_or(0, |(k, _)| new.get(k).map_or(0, Vec::len))
        };
        let mut m = Vec::with_capacity(keyed.len() * dim);
        for (k, _) in &keyed {
            match old_rows.get(k) {
                Some(&j) => m.extend_from_slice(&old_m[j * dim..(j + 1) * dim]),
                None => m.extend(new[k].iter().map(|&b| b as i8 as f32)),
            }
        }
        Ok(slot.insert(Ix {
            sig: Some(sig),
            rows: keyed
                .iter()
                .enumerate()
                .map(|(i, (k, _))| (k.clone(), i))
                .collect(),
            total: rows.len(),
            dim,
            m,
            meta: keyed
                .iter()
                .map(|(_, r)| Meta {
                    repo: r.repo.clone(),
                    path: r.path.clone(),
                    lang: r.lang.clone(),
                    kind: r.kind.clone(),
                    start_line: r.start_line,
                    end_line: r.end_line,
                    symbol: r.symbol.clone(),
                })
                .collect(),
        }))
    }

    /// `unavailable` | `building` | `ready` for `model`, whose files are (not) there.
    pub fn status_for(
        &self,
        db: &Connection,
        model: &str,
        available: bool,
    ) -> Result<&'static str> {
        if !available {
            return Ok("unavailable");
        }
        let mut slot = self.ix.lock().expect("matrix mutex poisoned");
        let ix = self.sync(&mut slot, db, model)?;
        Ok(if ix.meta.len() == ix.total {
            "ready"
        } else {
            "building"
        })
    }

    /// repo -> number of chunks that have a vector.
    pub fn embedded_for(
        &self,
        db: &Connection,
        model: &str,
        available: bool,
    ) -> Result<HashMap<String, i64>> {
        let mut out = HashMap::new();
        if available {
            let mut slot = self.ix.lock().expect("matrix mutex poisoned");
            for m in &self.sync(&mut slot, db, model)?.meta {
                *out.entry(m.repo.clone()).or_insert(0) += 1;
            }
        }
        Ok(out)
    }

    /// Top VEC_CANDIDATES chunks by dot product, best first, same shape as `lexical::hits`.
    #[allow(clippy::too_many_arguments)] // the search filters, as `fusion::search` passes them
    pub fn hits_with(
        &self,
        db: &Connection,
        emb: &dyn Embed,
        query: &str,
        keywords: &[String],
        repos: &[String],
        langs: &[String],
        path_glob: Option<&str>,
        kind: Option<&str>,
    ) -> Result<Vec<Hit>> {
        let text = std::iter::once(query)
            .chain(keywords.iter().map(String::as_str))
            .collect::<Vec<_>>()
            .join(" ");
        let text = text.trim();
        if text.is_empty() {
            return Ok(vec![]);
        }
        let q = emb.embed(&[text.to_string()], true)?.remove(0);
        let mut slot = self.ix.lock().expect("matrix mutex poisoned");
        let ix = self.sync(&mut slot, db, emb.name())?;
        if ix.meta.is_empty() || ix.dim != q.len() {
            return Ok(vec![]);
        }
        // path_glob as SQLite GLOB in lexical/symbol: '*' crosses '/', case-sensitive
        let mut scored: Vec<(f32, usize)> = ix
            .meta
            .iter()
            .enumerate()
            .filter(|(_, m)| {
                (repos.is_empty() || repos.contains(&m.repo))
                    && (langs.is_empty() || m.lang.as_ref().is_some_and(|l| langs.contains(l)))
                    && kind.is_none_or(|k| m.kind == k)
                    && path_glob.is_none_or(|g| fnmatchcase(&m.path, g))
            })
            .map(|(i, _)| {
                let row = &ix.m[i * ix.dim..(i + 1) * ix.dim];
                (row.iter().zip(&q).map(|(a, b)| a * b).sum(), i)
            })
            .collect();
        // equal scores keep the fixed (repo, path, line) row order
        scored.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
        Ok(scored
            .into_iter()
            .take(VEC_CANDIDATES)
            .map(|(_, i)| {
                let m = &ix.meta[i];
                Hit {
                    repo: m.repo.clone(),
                    path: m.path.clone(),
                    start_line: m.start_line,
                    end_line: m.end_line,
                    symbol: m.symbol.clone(),
                    kind: m.kind.clone(),
                    ..Hit::default()
                }
            })
            .collect())
    }

    /// (key -> row, matrix, dim) as held now; tests check the matrix is updated incrementally.
    pub fn snapshot(&self) -> Option<(HashMap<String, usize>, Vec<f32>, usize)> {
        let s = self.ix.lock().expect("matrix mutex poisoned");
        s.as_ref().map(|i| (i.rows.clone(), i.m.clone(), i.dim))
    }
}

impl Default for Semantic {
    fn default() -> Self {
        Self::new()
    }
}

/// What search and `index_status` need from the vector side; the daemon uses `Daemon`, tests `Off` or their own.
pub trait Vectors {
    /// `unavailable` | `building` | `ready`
    fn status(&self, db: &Connection) -> Result<&'static str>;
    /// repo -> number of chunks that have a vector.
    fn embedded(&self, db: &Connection) -> Result<HashMap<String, i64>>;
    #[allow(clippy::too_many_arguments)] // the search filters, as `fusion::search` passes them
    fn hits(
        &self,
        db: &Connection,
        query: &str,
        keywords: &[String],
        repos: &[String],
        langs: &[String],
        path_glob: Option<&str>,
        kind: Option<&str>,
    ) -> Result<Vec<Hit>>;
}

/// The configured model of the real home (config.toml, embed-cache.db) on the process-wide matrix. Only the daemon's
/// tool calls use it: anything else would open the real home's cache.
pub struct Daemon;

impl Vectors for Daemon {
    fn status(&self, db: &Connection) -> Result<&'static str> {
        let model = config::load()?.model;
        SEMANTIC.status_for(db, &model, embedding::available(&model))
    }

    fn embedded(&self, db: &Connection) -> Result<HashMap<String, i64>> {
        let model = config::load()?.model;
        SEMANTIC.embedded_for(db, &model, embedding::available(&model))
    }

    fn hits(
        &self,
        db: &Connection,
        query: &str,
        keywords: &[String],
        repos: &[String],
        langs: &[String],
        path_glob: Option<&str>,
        kind: Option<&str>,
    ) -> Result<Vec<Hit>> {
        match embedding::get()? {
            Some(e) => SEMANTIC.hits_with(db, &*e, query, keywords, repos, langs, path_glob, kind),
            None => Ok(vec![]),
        }
    }
}

/// No model at all: status `unavailable`, no hits (BM25-only search).
pub struct Off;

impl Vectors for Off {
    fn status(&self, _: &Connection) -> Result<&'static str> {
        Ok("unavailable")
    }

    fn embedded(&self, _: &Connection) -> Result<HashMap<String, i64>> {
        Ok(HashMap::new())
    }

    fn hits(
        &self,
        _: &Connection,
        _: &str,
        _: &[String],
        _: &[String],
        _: &[String],
        _: Option<&str>,
        _: Option<&str>,
    ) -> Result<Vec<Hit>> {
        Ok(vec![])
    }
}
