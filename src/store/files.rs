//! `files` table: insert / delete / touch one file row, list a repo's files, count files.
use super::graph::delete_graph;
use anyhow::Result;
use rusqlite::{Connection, params};
use std::collections::HashMap;

/// One files row; returns its id (caller commits).
#[allow(clippy::too_many_arguments)] // mirrors the files columns
pub fn insert_file(
    db: &Connection,
    repo: &str,
    rel: &str,
    size: i64,
    mtime_ns: i64,
    sha1: &str,
    lang: Option<&str>,
    kind: &str,
    indexed_at: &str,
) -> Result<i64> {
    db.execute(
        "INSERT INTO files(repo,path,size,mtime_ns,sha1,lang,kind,indexed_at) VALUES(?,?,?,?,?,?,?,?)",
        params![repo, rel, size, mtime_ns, sha1, lang, kind, indexed_at],
    )?;
    Ok(db.last_insert_rowid())
}

/// Files across all repos.
pub fn file_count(db: &Connection) -> Result<i64> {
    Ok(db.query_row("SELECT count(*) FROM files", [], |r| r.get(0))?)
}

/// (id, size, mtime_ns, sha1) of an indexed file
#[derive(Debug, Clone, PartialEq)]
pub struct FileState {
    pub id: i64,
    pub size: Option<i64>,
    pub mtime_ns: Option<i64>,
    pub sha1: Option<String>,
}

/// path -> state for every indexed file of a repo.
pub fn repo_files(db: &Connection, repo: &str) -> Result<HashMap<String, FileState>> {
    let mut st = db.prepare("SELECT id,path,size,mtime_ns,sha1 FROM files WHERE repo=?")?;
    let rows = st.query_map([repo], |r| {
        Ok((
            r.get::<_, String>(1)?,
            FileState {
                id: r.get(0)?,
                size: r.get(2)?,
                mtime_ns: r.get(3)?,
                sha1: r.get(4)?,
            },
        ))
    })?;
    Ok(rows.collect::<Result<_, _>>()?)
}

/// Remove a file with its chunks and FTS rows (caller commits).
pub fn delete_file(db: &Connection, file_id: i64) -> Result<()> {
    let ids = db
        .prepare("SELECT id FROM chunks WHERE file_id=?")?
        .query_map([file_id], |r| r.get::<_, i64>(0))?
        .collect::<Result<Vec<_>, _>>()?;
    let mut del = db.prepare("DELETE FROM chunks_fts WHERE rowid=?")?;
    for i in ids {
        del.execute([i])?;
    }
    db.execute("DELETE FROM chunks WHERE file_id=?", [file_id])?;
    delete_graph(db, file_id)?;
    db.execute("DELETE FROM files WHERE id=?", [file_id])?;
    Ok(())
}

/// Content unchanged: just record the new stat (caller commits).
pub fn touch_file(db: &Connection, file_id: i64, size: i64, mtime_ns: i64) -> Result<()> {
    db.execute(
        "UPDATE files SET size=?, mtime_ns=? WHERE id=?",
        params![size, mtime_ns, file_id],
    )?;
    Ok(())
}
