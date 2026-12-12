//! Per-repo rows: delete a whole repo, record / read the last scan time, count a repo's files and chunks.
use crate::config;
use anyhow::Result;
use rusqlite::{Connection, OptionalExtension, params};

/// Remove all rows of a repo (caller commits).
pub fn delete_repo(db: &Connection, repo: &str) -> Result<()> {
    let ids = db
        .prepare("SELECT c.id FROM chunks c JOIN files f ON f.id=c.file_id WHERE f.repo=?")?
        .query_map([repo], |r| r.get::<_, i64>(0))?
        .collect::<Result<Vec<_>, _>>()?;
    let mut del = db.prepare("DELETE FROM chunks_fts WHERE rowid=?")?;
    for i in ids {
        del.execute([i])?;
    }
    for t in config::GRAPH_TABLES {
        db.execute(
            &format!("DELETE FROM {t} WHERE file_id IN (SELECT id FROM files WHERE repo=?)"),
            [repo],
        )?;
    }
    db.execute(
        "DELETE FROM chunks WHERE file_id IN (SELECT id FROM files WHERE repo=?)",
        [repo],
    )?;
    db.execute("DELETE FROM files WHERE repo=?", [repo])?;
    db.execute("DELETE FROM meta WHERE key=?", [format!("scan:{repo}")])?;
    Ok(())
}

pub fn set_scan_time(db: &Connection, repo: &str, ts: &str) -> Result<()> {
    db.execute(
        "INSERT OR REPLACE INTO meta VALUES(?,?)",
        params![format!("scan:{repo}"), ts],
    )?;
    Ok(())
}

pub fn last_scan(db: &Connection, repo: &str) -> Result<Option<String>> {
    Ok(db
        .query_row(
            "SELECT value FROM meta WHERE key=?",
            [format!("scan:{repo}")],
            |r| r.get(0),
        )
        .optional()?)
}

pub fn last_scan_any(db: &Connection) -> Result<Option<String>> {
    Ok(db.query_row(
        "SELECT max(value) FROM meta WHERE key LIKE 'scan:%'",
        [],
        |r| r.get(0),
    )?)
}

/// (files, chunks) for one repo.
pub fn repo_stats(db: &Connection, repo: &str) -> Result<(i64, i64)> {
    Ok(db.query_row(
        "SELECT count(DISTINCT f.id), count(c.id) FROM files f LEFT JOIN chunks c ON c.file_id=f.id WHERE f.repo=?",
        [repo],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?)
}

/// Local time as `2026-12-12T09:30:00`, the form of `files.indexed_at` and the scan times (Python's `time.strftime`).
pub fn now_local(db: &Connection) -> Result<String> {
    Ok(db.query_row(
        "SELECT strftime('%Y-%m-%dT%H:%M:%S','now','localtime')",
        [],
        |r| r.get(0),
    )?)
}
