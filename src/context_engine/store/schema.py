"""Table definitions and the schema version check: on version mismatch drop everything and rebuild (index data is derived)."""
import sqlite3

SCHEMA_VERSION = "10"  # 10: call hints of variables replaced by their declared class; 9: unused `repos` table dropped; 8: client path templates (`+` concatenations, constants), getUni/postUni verbs; 7: regular FTS5 table (contentless_delete never decremented the BM25 row/token totals on delete); 6: client route methods; 5: code graph tables; 4: Vietnamese words dropped from indexed text
CACHE_VERSION = 1  # embed-cache.db (PRAGMA user_version); separate from index.db so rebuilds never drop vectors
SCHEMA = """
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
"""


def _version(db: sqlite3.Connection):
    try:
        return (db.execute("SELECT value FROM meta WHERE key='schema_version'").fetchone() or [None])[0]
    except sqlite3.OperationalError:
        return None


def ensure_schema(db: sqlite3.Connection, rebuild: bool = True) -> None:
    """Rebuild on version mismatch, in one write transaction: the indexer and embedder threads connect at the same time, the second
    waits for the first and then finds the schema current. rebuild=False raises ValueError instead (a running daemon of another
    version owns the index: dropping its tables under it would make the two rebuild each other's index forever)."""
    if (v := _version(db)) == SCHEMA_VERSION:
        return
    if not rebuild:
        raise ValueError(f"the index has schema {v}, this version of context-engine needs {SCHEMA_VERSION}, and a daemon is "
                         "running: stop it, start `context-engine serve` from this version, then run this command again")
    db.execute("BEGIN IMMEDIATE")
    try:
        if _version(db) != SCHEMA_VERSION:
            for (n,) in db.execute("SELECT name FROM sqlite_master WHERE type='table' AND name NOT LIKE 'sqlite_%' AND name NOT LIKE 'chunks_fts_%'").fetchall():
                db.execute(f'DROP TABLE IF EXISTS "{n}"')  # virtual table drop also removes its shadow tables
            for stmt in SCHEMA.split(";"):
                if stmt.strip():
                    db.execute(stmt)
            db.execute("INSERT INTO meta VALUES('schema_version', ?)", (SCHEMA_VERSION,))
        db.commit()
    except BaseException:
        db.rollback()
        raise


def ensure_cache_schema(db: sqlite3.Connection) -> None:
    """Empty the cache on version mismatch, in one write transaction with a re-check (the embedder thread and a search can
    open it at the same time, as in ensure_schema)."""
    version = lambda: db.execute("PRAGMA user_version").fetchone()[0]
    if version() == CACHE_VERSION:
        return
    db.execute("BEGIN IMMEDIATE")
    try:
        if version() != CACHE_VERSION:
            db.execute("DROP TABLE IF EXISTS vectors")
            db.execute("CREATE TABLE vectors(hash TEXT PRIMARY KEY, vec BLOB NOT NULL, last_used TEXT NOT NULL) WITHOUT ROWID")
            db.execute(f"PRAGMA user_version={CACHE_VERSION}")
        db.commit()
    except BaseException:
        db.rollback()
        raise
