"""Table definitions and the schema version check: on version mismatch drop everything and rebuild (index data is derived)."""
import sqlite3

SCHEMA_VERSION = "4"  # 4: Vietnamese words dropped from indexed text
CACHE_VERSION = 1  # embed-cache.db (PRAGMA user_version); separate from index.db so rebuilds never drop vectors
SCHEMA = """
CREATE TABLE repos(name TEXT PRIMARY KEY, path TEXT NOT NULL, added_at TEXT);
CREATE TABLE files(id INTEGER PRIMARY KEY, repo TEXT NOT NULL, path TEXT NOT NULL, size INT, mtime_ns INT,
  sha1 TEXT, lang TEXT, kind TEXT, indexed_at TEXT, UNIQUE(repo, path));
CREATE TABLE chunks(id INTEGER PRIMARY KEY, file_id INT NOT NULL REFERENCES files(id), start_line INT, end_line INT, kind TEXT, symbol TEXT, hash TEXT);
CREATE INDEX chunks_file ON chunks(file_id);
CREATE VIRTUAL TABLE chunks_fts USING fts5(path, body, idents, content='', contentless_delete=1,
  tokenize='unicode61 remove_diacritics 2');
CREATE TABLE meta(key TEXT PRIMARY KEY, value TEXT);
"""


def ensure_schema(db: sqlite3.Connection) -> None:
    ver = None
    try:
        ver = (db.execute("SELECT value FROM meta WHERE key='schema_version'").fetchone() or [None])[0]
    except sqlite3.OperationalError:
        pass
    if ver != SCHEMA_VERSION:
        for (n,) in db.execute("SELECT name FROM sqlite_master WHERE type='table' AND name NOT LIKE 'sqlite_%' AND name NOT LIKE 'chunks_fts_%'").fetchall():
            db.execute(f'DROP TABLE IF EXISTS "{n}"')  # virtual table drop also removes its shadow tables
        db.executescript(SCHEMA)
        db.execute("INSERT INTO meta VALUES('schema_version', ?)", (SCHEMA_VERSION,))
        db.commit()


def ensure_cache_schema(db: sqlite3.Connection) -> None:
    if db.execute("PRAGMA user_version").fetchone()[0] != CACHE_VERSION:
        db.execute("DROP TABLE IF EXISTS vectors")
        db.execute("CREATE TABLE vectors(hash TEXT PRIMARY KEY, vec BLOB NOT NULL, last_used TEXT NOT NULL) WITHOUT ROWID")
        db.execute(f"PRAGMA user_version={CACHE_VERSION}")
        db.commit()
