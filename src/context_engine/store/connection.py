"""Open the SQLite connection (WAL, synchronous=NORMAL) and make sure the schema is current."""
import sqlite3
from .. import config
from . import schema


def connect() -> sqlite3.Connection:
    config.HOME.mkdir(parents=True, exist_ok=True)
    db = sqlite3.connect(config.DB, timeout=30)
    db.execute("PRAGMA journal_mode=WAL")
    db.execute("PRAGMA synchronous=NORMAL")
    schema.ensure_schema(db)
    return db
