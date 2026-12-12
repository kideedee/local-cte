//! Table definitions and the schema version check: on version mismatch drop everything and rebuild (index data is derived).
use anyhow::{Result, bail};
use rusqlite::{Connection, OptionalExtension};

/// Python writes "10"; any other value is rebuilt.
pub const SCHEMA_VERSION: &str = "rust-1";
/// embed-cache.db `PRAGMA user_version` (Python: 1); separate from index.db so rebuilds never drop vectors
pub const CACHE_VERSION: i64 = 1001;
const SCHEMA: &str = "
CREATE TABLE files(id INTEGER PRIMARY KEY, repo TEXT NOT NULL, path TEXT NOT NULL, size INT, mtime_ns INT,
  sha1 TEXT, lang TEXT, kind TEXT, indexed_at TEXT, UNIQUE(repo, path));
CREATE TABLE chunks(id INTEGER PRIMARY KEY, file_id INT NOT NULL REFERENCES files(id), start_line INT, end_line INT, kind TEXT, symbol TEXT, hash TEXT);
CREATE INDEX chunks_file ON chunks(file_id);
CREATE VIRTUAL TABLE chunks_fts USING fts5(path, body, idents,
  tokenize='unicode61 remove_diacritics 2');
CREATE TABLE symbols(id INTEGER PRIMARY KEY, file_id INT NOT NULL, name TEXT, lname TEXT, qual TEXT, kind TEXT, start_line INT, end_line INT);
CREATE INDEX symbols_file ON symbols(file_id);
CREATE INDEX symbols_lname ON symbols(lname);
CREATE TABLE edges(file_id INT NOT NULL, kind TEXT, src TEXT, dst TEXT, hint TEXT, line INT);
CREATE INDEX edges_file ON edges(file_id);
CREATE INDEX edges_dst ON edges(dst);
CREATE TABLE routes(id INTEGER PRIMARY KEY, file_id INT NOT NULL, role TEXT, method TEXT, base TEXT, expr TEXT, path TEXT, norm TEXT, symbol TEXT, line INT);
CREATE INDEX routes_file ON routes(file_id);
CREATE INDEX routes_norm ON routes(norm);
CREATE TABLE consts(file_id INT NOT NULL, name TEXT, expr TEXT);
CREATE INDEX consts_file ON consts(file_id);
CREATE INDEX consts_name ON consts(name);
CREATE TABLE meta(key TEXT PRIMARY KEY, value TEXT);
";

fn version(db: &Connection) -> Option<String> {
    // no meta table (fresh or foreign db) reads as no version, as in Python
    db.query_row(
        "SELECT value FROM meta WHERE key='schema_version'",
        [],
        |r| r.get(0),
    )
    .optional()
    .ok()
    .flatten()
}

/// Rebuild on version mismatch, in one write transaction: the indexer and embedder threads connect at the same time, the second
/// waits for the first and then finds the schema current. `rebuild=false` errors instead (a running daemon of another
/// version owns the index: dropping its tables under it would make the two rebuild each other's index forever).
pub fn ensure_schema(db: &Connection, rebuild: bool) -> Result<()> {
    let v = version(db);
    if v.as_deref() == Some(SCHEMA_VERSION) {
        return Ok(());
    }
    if !rebuild {
        bail!(
            "the index has schema {}, this version of context-engine needs {SCHEMA_VERSION}, and a daemon is running: stop it, start `context-engine serve` from this version, then run this command again",
            v.as_deref().unwrap_or("None")
        );
    }
    db.execute_batch("BEGIN IMMEDIATE")?;
    let run = || -> Result<()> {
        if version(db).as_deref() != Some(SCHEMA_VERSION) {
            let mut st = db.prepare("SELECT name FROM sqlite_master WHERE type='table' AND name NOT LIKE 'sqlite_%' AND name NOT LIKE 'chunks_fts_%'")?;
            let names = st
                .query_map([], |r| r.get::<_, String>(0))?
                .collect::<Result<Vec<_>, _>>()?;
            for n in names {
                db.execute_batch(&format!("DROP TABLE IF EXISTS \"{n}\""))?; // virtual table drop also removes its shadow tables
            }
            db.execute_batch(SCHEMA)?;
            db.execute(
                "INSERT INTO meta VALUES('schema_version', ?)",
                [SCHEMA_VERSION],
            )?;
        }
        Ok(())
    };
    match run() {
        Ok(()) => Ok(db.execute_batch("COMMIT")?),
        Err(e) => {
            let _ = db.execute_batch("ROLLBACK");
            Err(e)
        }
    }
}

/// Empty the cache on version mismatch, in one write transaction with a re-check (the embedder thread and a search can
/// open it at the same time, as in `ensure_schema`).
pub fn ensure_cache_schema(db: &Connection) -> Result<()> {
    let version = || -> Result<i64> { Ok(db.query_row("PRAGMA user_version", [], |r| r.get(0))?) };
    if version()? == CACHE_VERSION {
        return Ok(());
    }
    db.execute_batch("BEGIN IMMEDIATE")?;
    let run = || -> Result<()> {
        if version()? != CACHE_VERSION {
            db.execute_batch("DROP TABLE IF EXISTS vectors")?;
            db.execute_batch("CREATE TABLE vectors(hash TEXT PRIMARY KEY, vec BLOB NOT NULL, last_used TEXT NOT NULL) WITHOUT ROWID")?;
            db.execute_batch(&format!("PRAGMA user_version={CACHE_VERSION}"))?;
        }
        Ok(())
    };
    match run() {
        Ok(()) => Ok(db.execute_batch("COMMIT")?),
        Err(e) => {
            let _ = db.execute_batch("ROLLBACK");
            Err(e)
        }
    }
}
