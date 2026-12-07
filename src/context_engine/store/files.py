"""`files` table: insert one file (with its single whole-file chunk and FTS row until phase 2 chunking), count files."""


def insert_file(db, repo, rel, size, mtime_ns, lang, kind, indexed_at, end_line, path_words, body, idents) -> None:
    """One files row + one whole-file chunk + its FTS row (caller commits)."""
    fid = db.execute("INSERT INTO files(repo,path,size,mtime_ns,lang,kind,indexed_at) VALUES(?,?,?,?,?,?,?)",
                     (repo, rel, size, mtime_ns, lang, kind, indexed_at)).lastrowid
    cid = db.execute("INSERT INTO chunks(file_id,start_line,end_line,kind) VALUES(?,?,?,?)",
                     (fid, 1, end_line, kind)).lastrowid
    db.execute("INSERT INTO chunks_fts(rowid,path,body,idents) VALUES(?,?,?,?)", (cid, path_words, body, idents))


def file_count(db) -> int:
    """Files across all repos."""
    return db.execute("SELECT count(*) FROM files").fetchone()[0]
