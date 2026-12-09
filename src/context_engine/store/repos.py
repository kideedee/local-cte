"""Per-repo rows: delete a whole repo, record / read the last scan time, count a repo's files and chunks."""
from .. import config


def delete_repo(db, repo: str) -> None:
    """Remove all rows of a repo in one transaction (caller commits)."""
    ids = [r[0] for r in db.execute("SELECT c.id FROM chunks c JOIN files f ON f.id=c.file_id WHERE f.repo=?", (repo,))]
    db.executemany("DELETE FROM chunks_fts WHERE rowid=?", [(i,) for i in ids])
    for t in config.GRAPH_TABLES:
        db.execute(f"DELETE FROM {t} WHERE file_id IN (SELECT id FROM files WHERE repo=?)", (repo,))
    db.execute("DELETE FROM chunks WHERE file_id IN (SELECT id FROM files WHERE repo=?)", (repo,))
    db.execute("DELETE FROM files WHERE repo=?", (repo,))
    db.execute("DELETE FROM meta WHERE key=?", (f"scan:{repo}",))


def set_scan_time(db, repo: str, ts: str) -> None:
    db.execute("INSERT OR REPLACE INTO meta VALUES(?,?)", (f"scan:{repo}", ts))


def last_scan(db, repo: str):
    r = db.execute("SELECT value FROM meta WHERE key=?", (f"scan:{repo}",)).fetchone()
    return r[0] if r else None


def last_scan_any(db):
    return db.execute("SELECT max(value) FROM meta WHERE key LIKE 'scan:%'").fetchone()[0]


def repo_stats(db, repo: str) -> tuple[int, int]:
    """(files, chunks) for one repo."""
    return db.execute("SELECT count(DISTINCT f.id), count(c.id) FROM files f LEFT JOIN chunks c ON c.file_id=f.id WHERE f.repo=?", (repo,)).fetchone()
