"""`chunks` + `chunks_fts` tables: insert chunks of a file, BM25-ranked chunk search with repo / lang / kind / path filters."""
from .. import config


def insert_chunks(db, file_id, path_words, chunks) -> None:
    """chunks: (start_line, end_line, kind, symbol, body, idents, hash) tuples; one chunks row + one FTS row each (caller commits)."""
    for a, b, kind, sym, body, ids, h in chunks:
        cid = db.execute("INSERT INTO chunks(file_id,start_line,end_line,kind,symbol,hash) VALUES(?,?,?,?,?,?)",
                         (file_id, a, b, kind, sym, h)).lastrowid
        db.execute("INSERT INTO chunks_fts(rowid,path,body,idents) VALUES(?,?,?,?)", (cid, path_words, body, ids))


def fts_search(db, toks, repos, langs, path_glob, kind, k) -> list:
    """bm25-ranked chunk rows (repo, path, lang, kind, score, start_line, end_line, symbol); lower score = better."""
    w = config.BM25_WEIGHTS
    sql = (f"SELECT f.repo,f.path,f.lang,c.kind,bm25(chunks_fts,{w[0]},{w[1]},{w[2]}) s,c.start_line,c.end_line,c.symbol FROM chunks_fts "
           "JOIN chunks c ON c.id=chunks_fts.rowid JOIN files f ON f.id=c.file_id WHERE chunks_fts MATCH ?")
    args: list = [" OR ".join(f'"{t}"' for t in toks)]
    for col, vals in (("f.repo", repos), ("f.lang", langs)):
        if vals:
            sql += f" AND {col} IN ({','.join('?' * len(vals))})"
            args += vals
    if kind:
        sql += " AND c.kind=?"; args.append(kind)
    if path_glob:  # shortcut: SQLite GLOB, '*' also crosses '/', so '**' == '*'; fine for filtering
        sql += " AND f.path GLOB ?"; args.append(path_glob)
    # ties in fixed location order, so a rebuilt index ranks the same
    return db.execute(sql + " ORDER BY s, f.repo, f.path, c.start_line LIMIT ?", args + [k]).fetchall()


def chunk_rows(db) -> list:
    """Every chunk: (id, repo, path, lang, kind, start_line, end_line, symbol, hash)."""
    return db.execute("SELECT c.id,f.repo,f.path,f.lang,c.kind,c.start_line,c.end_line,c.symbol,c.hash FROM chunks c JOIN files f ON f.id=c.file_id "
                      "ORDER BY f.repo, f.path, c.start_line").fetchall()  # fixed row order: same matrix on every rebuild


def chunk_sig(db) -> tuple:
    """(count, max id) of chunks: changes whenever chunks are added or removed (a re-indexed file gets new ids)."""
    return db.execute("SELECT count(*), coalesce(max(id),0) FROM chunks").fetchone()
