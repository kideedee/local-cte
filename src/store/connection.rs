//! Open the SQLite connection (WAL, synchronous=NORMAL) and make sure the schema is current.
use super::schema;
use crate::config;
use anyhow::{Context, Result};
use rusqlite::Connection;
use std::path::Path;
use std::time::Duration;

fn open(path: &Path) -> Result<Connection> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).with_context(|| format!("create {}", dir.display()))?; // HOME
    }
    let db = Connection::open(path).with_context(|| format!("open {}", path.display()))?;
    db.busy_timeout(Duration::from_secs(30))?;
    db.query_row("PRAGMA journal_mode=WAL", [], |_| Ok(()))?;
    // bundled SQLite enables FKs by default; Python never does, and the rebuild drops `files` before `chunks`
    db.execute_batch("PRAGMA synchronous=NORMAL; PRAGMA foreign_keys=OFF")?;
    Ok(db)
}

/// `rebuild=false`: error instead of rebuilding an index of another schema version (see `schema::ensure_schema`).
pub fn connect_at(path: &Path, rebuild: bool) -> Result<Connection> {
    let db = open(path)?;
    schema::ensure_schema(&db, rebuild)?;
    Ok(db)
}

pub fn connect(rebuild: bool) -> Result<Connection> {
    connect_at(&config::db_path(), rebuild)
}

/// The vector cache (embed-cache.db), a second database next to index.db.
pub fn connect_cache_at(path: &Path) -> Result<Connection> {
    let db = open(path)?;
    schema::ensure_cache_schema(&db)?;
    Ok(db)
}

pub fn connect_cache() -> Result<Connection> {
    connect_cache_at(&config::cache_db_path())
}

/// Open a write transaction unless one is open (Python's sqlite3 does this implicitly on the first write).
/// IMMEDIATE: the index lock makes this process the only writer, and a deferred upgrade could fail without waiting.
pub fn begin(db: &Connection) -> Result<()> {
    if db.is_autocommit() {
        db.execute_batch("BEGIN IMMEDIATE")?;
    }
    Ok(())
}

/// Commit the open transaction, if any.
pub fn commit(db: &Connection) -> Result<()> {
    if !db.is_autocommit() {
        db.execute_batch("COMMIT")?;
    }
    Ok(())
}

/// Roll the open transaction back, if any.
pub fn rollback(db: &Connection) -> Result<()> {
    if !db.is_autocommit() {
        db.execute_batch("ROLLBACK")?;
    }
    Ok(())
}
