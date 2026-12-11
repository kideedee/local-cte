"""Open the SQLite connection (WAL, synchronous=NORMAL) and make sure the schema is current."""
import sqlite3
from .. import config
from . import schema


def connect(rebuild: bool = True) -> sqlite3.Connection:
    """rebuild=False: raise ValueError instead of rebuilding an index of another schema version (see schema.ensure_schema)."""
    config.HOME.mkdir(parents=True, exist_ok=True)
    db = sqlite3.connect(config.DB, timeout=30)
    db.execute("PRAGMA journal_mode=WAL")
    db.execute("PRAGMA synchronous=NORMAL")
    try:
        schema.ensure_schema(db, rebuild)
    except ValueError:
        db.close()
        raise
    return db


def connect_cache() -> sqlite3.Connection:
    """The vector cache (embed-cache.db), a second database next to index.db."""
    config.HOME.mkdir(parents=True, exist_ok=True)
    db = sqlite3.connect(config.CACHE_DB, timeout=30)
    db.execute("PRAGMA journal_mode=WAL")
    db.execute("PRAGMA synchronous=NORMAL")
    schema.ensure_cache_schema(db)
    return db
