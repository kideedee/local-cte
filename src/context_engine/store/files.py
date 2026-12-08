"""`files` table: insert one file row, count files."""


def insert_file(db, repo, rel, size, mtime_ns, lang, kind, indexed_at) -> int:
    """One files row; returns its id (caller commits)."""
    return db.execute("INSERT INTO files(repo,path,size,mtime_ns,lang,kind,indexed_at) VALUES(?,?,?,?,?,?,?)",
                      (repo, rel, size, mtime_ns, lang, kind, indexed_at)).lastrowid


def file_count(db) -> int:
    """Files across all repos."""
    return db.execute("SELECT count(*) FROM files").fetchone()[0]
