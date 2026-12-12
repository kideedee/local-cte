//! `vectors` table of embed-cache.db: int8 vectors keyed by sha1(model_id + chunk hash), with last_used for pruning.
use super::marks;
use crate::config;
use anyhow::Result;
use rusqlite::{Connection, params, params_from_iter};
use std::collections::{HashMap, HashSet};

// local date, as Python's time.strftime("%Y-%m-%d")
fn today(db: &Connection) -> Result<String> {
    Ok(db.query_row("SELECT date('now','localtime')", [], |r| r.get(0))?)
}

pub fn cached_keys(cache: &Connection) -> Result<HashSet<String>> {
    let mut st = cache.prepare("SELECT hash FROM vectors")?;
    Ok(st.query_map([], |r| r.get(0))?.collect::<Result<_, _>>()?)
}

/// key -> int8 blob for the keys that exist.
pub fn get_vectors(cache: &Connection, keys: &[String]) -> Result<HashMap<String, Vec<u8>>> {
    let mut out = HashMap::new();
    for part in keys.chunks(config::KEY_BATCH) {
        let mut st = cache.prepare(&format!(
            "SELECT hash,vec FROM vectors WHERE hash IN ({})",
            marks(part.len())
        ))?;
        for row in st.query_map(params_from_iter(part), |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, Vec<u8>>(1)?))
        })? {
            let (k, v) = row?;
            out.insert(k, v);
        }
    }
    Ok(out)
}

/// rows: (key, blob) pairs; existing keys are kept (caller commits).
pub fn put_vectors(cache: &Connection, rows: &[(String, Vec<u8>)]) -> Result<()> {
    let day = today(cache)?;
    let mut st =
        cache.prepare("INSERT OR IGNORE INTO vectors(hash,vec,last_used) VALUES(?,?,?)")?;
    for (k, v) in rows {
        st.execute(params![k, v, day])?;
    }
    Ok(())
}

pub fn touch_vectors(cache: &Connection, keys: &[String]) -> Result<()> {
    let day = today(cache)?;
    let mut st = cache.prepare("UPDATE vectors SET last_used=? WHERE hash=? AND last_used<?")?;
    for k in keys {
        st.execute(params![day, k, day])?;
    }
    Ok(())
}

/// Delete vectors unused for more than `days` days; returns how many.
pub fn prune_vectors(cache: &Connection, days: u64) -> Result<usize> {
    let cut: String = cache.query_row(
        "SELECT date('now','localtime',?)",
        [format!("-{days} days")],
        |r| r.get(0),
    )?;
    Ok(cache.execute("DELETE FROM vectors WHERE last_used<?", [cut])?)
}

pub fn vector_count(cache: &Connection) -> Result<i64> {
    Ok(cache.query_row("SELECT count(*) FROM vectors", [], |r| r.get(0))?)
}
