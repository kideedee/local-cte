//! `chunks` + `chunks_fts` tables: insert chunks of a file, BM25-ranked chunk search with repo / lang / kind / path filters.
use super::marks;
use crate::config;
use anyhow::Result;
use rusqlite::types::Value;
use rusqlite::{Connection, params, params_from_iter};

/// One chunk to insert: one chunks row + one FTS row.
pub struct ChunkIn {
    pub start_line: i64,
    pub end_line: i64,
    pub kind: String,
    pub symbol: Option<String>,
    pub body: String,
    pub idents: String,
    pub hash: String,
}

pub fn insert_chunks(
    db: &Connection,
    file_id: i64,
    path_words: &str,
    chunks: &[ChunkIn],
) -> Result<()> {
    for c in chunks {
        db.execute(
            "INSERT INTO chunks(file_id,start_line,end_line,kind,symbol,hash) VALUES(?,?,?,?,?,?)",
            params![file_id, c.start_line, c.end_line, c.kind, c.symbol, c.hash],
        )?;
        let cid = db.last_insert_rowid();
        db.execute(
            "INSERT INTO chunks_fts(rowid,path,body,idents) VALUES(?,?,?,?)",
            params![cid, path_words, c.body, c.idents],
        )?;
    }
    Ok(())
}

/// (repo, path, lang, kind, score, start_line, end_line, symbol); lower score = better
#[derive(Debug, Clone, PartialEq)]
pub struct FtsHit {
    pub repo: String,
    pub path: String,
    pub lang: Option<String>,
    pub kind: String,
    pub score: f64,
    pub start_line: i64,
    pub end_line: i64,
    pub symbol: Option<String>,
}

/// bm25-ranked chunk rows.
pub fn fts_search(
    db: &Connection,
    toks: &[String],
    repos: &[String],
    langs: &[String],
    path_glob: Option<&str>,
    kind: Option<&str>,
    k: usize,
) -> Result<Vec<FtsHit>> {
    let w = config::BM25_WEIGHTS;
    let mut sql = format!(
        "SELECT f.repo,f.path,f.lang,c.kind,bm25(chunks_fts,{:?},{:?},{:?}) s,c.start_line,c.end_line,c.symbol FROM chunks_fts \
         JOIN chunks c ON c.id=chunks_fts.rowid JOIN files f ON f.id=c.file_id WHERE chunks_fts MATCH ?",
        w.0, w.1, w.2
    );
    let mut args: Vec<Value> = vec![
        toks.iter()
            .map(|t| format!("\"{t}\""))
            .collect::<Vec<_>>()
            .join(" OR ")
            .into(),
    ];
    for (col, vals) in [("f.repo", repos), ("f.lang", langs)] {
        if !vals.is_empty() {
            sql += &format!(" AND {col} IN ({})", marks(vals.len()));
            args.extend(vals.iter().map(|v| Value::from(v.clone())));
        }
    }
    if let Some(kind) = kind.filter(|s| !s.is_empty()) {
        sql += " AND c.kind=?";
        args.push(kind.to_string().into());
    }
    if let Some(g) = path_glob.filter(|s| !s.is_empty()) {
        // shortcut: SQLite GLOB, '*' also crosses '/', so '**' == '*'; fine for filtering
        sql += " AND f.path GLOB ?";
        args.push(g.to_string().into());
    }
    // ties in fixed location order, so a rebuilt index ranks the same
    sql += " ORDER BY s, f.repo, f.path, c.start_line LIMIT ?";
    args.push((k as i64).into());
    let mut st = db.prepare(&sql)?;
    let rows = st.query_map(params_from_iter(args), |r| {
        Ok(FtsHit {
            repo: r.get(0)?,
            path: r.get(1)?,
            lang: r.get(2)?,
            kind: r.get(3)?,
            score: r.get(4)?,
            start_line: r.get(5)?,
            end_line: r.get(6)?,
            symbol: r.get(7)?,
        })
    })?;
    Ok(rows.collect::<Result<_, _>>()?)
}

/// (id, repo, path, lang, kind, start_line, end_line, symbol, hash)
#[derive(Debug, Clone, PartialEq)]
pub struct ChunkRow {
    pub id: i64,
    pub repo: String,
    pub path: String,
    pub lang: Option<String>,
    pub kind: String,
    pub start_line: i64,
    pub end_line: i64,
    pub symbol: Option<String>,
    pub hash: String,
}

/// Every chunk, in fixed row order: same matrix on every rebuild.
pub fn chunk_rows(db: &Connection) -> Result<Vec<ChunkRow>> {
    let mut st = db.prepare(
        "SELECT c.id,f.repo,f.path,f.lang,c.kind,c.start_line,c.end_line,c.symbol,c.hash FROM chunks c JOIN files f ON f.id=c.file_id \
         ORDER BY f.repo, f.path, c.start_line",
    )?;
    let rows = st.query_map([], |r| {
        Ok(ChunkRow {
            id: r.get(0)?,
            repo: r.get(1)?,
            path: r.get(2)?,
            lang: r.get(3)?,
            kind: r.get(4)?,
            start_line: r.get(5)?,
            end_line: r.get(6)?,
            symbol: r.get(7)?,
            hash: r.get(8)?,
        })
    })?;
    Ok(rows.collect::<Result<_, _>>()?)
}

/// (count, max id) of chunks: changes whenever chunks are added or removed (a re-indexed file gets new ids).
pub fn chunk_sig(db: &Connection) -> Result<(i64, i64)> {
    Ok(db.query_row(
        "SELECT count(*), coalesce(max(id),0) FROM chunks",
        [],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?)
}
