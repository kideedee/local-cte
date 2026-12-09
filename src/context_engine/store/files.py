"""`files` table: insert / delete / touch one file row, list a repo's files, count files."""
from .graph import delete_graph


def insert_file(db, repo, rel, size, mtime_ns, sha1, lang, kind, indexed_at) -> int:
    """One files row; returns its id (caller commits)."""
    return db.execute("INSERT INTO files(repo,path,size,mtime_ns,sha1,lang,kind,indexed_at) VALUES(?,?,?,?,?,?,?,?)",
                      (repo, rel, size, mtime_ns, sha1, lang, kind, indexed_at)).lastrowid


def file_count(db) -> int:
    """Files across all repos."""
    return db.execute("SELECT count(*) FROM files").fetchone()[0]


def repo_files(db, repo: str) -> dict:
    """path -> (id, size, mtime_ns, sha1) for every indexed file of a repo."""
    return {r[1]: (r[0], r[2], r[3], r[4]) for r in db.execute("SELECT id,path,size,mtime_ns,sha1 FROM files WHERE repo=?", (repo,))}


def delete_file(db, file_id: int) -> None:
    """Remove a file with its chunks and FTS rows (caller commits)."""
    db.executemany("DELETE FROM chunks_fts WHERE rowid=?", db.execute("SELECT id FROM chunks WHERE file_id=?", (file_id,)).fetchall())
    db.execute("DELETE FROM chunks WHERE file_id=?", (file_id,))
    delete_graph(db, file_id)
    db.execute("DELETE FROM files WHERE id=?", (file_id,))


def touch_file(db, file_id: int, size: int, mtime_ns: int) -> None:
    """Content unchanged: just record the new stat (caller commits)."""
    db.execute("UPDATE files SET size=?, mtime_ns=? WHERE id=?", (size, mtime_ns, file_id))
