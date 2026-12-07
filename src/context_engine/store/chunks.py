"""`chunks` + `chunks_fts` tables: BM25-ranked full-text search with repo / lang / kind / path filters."""


def fts_search(db, toks, repos, langs, path_glob, kind, k) -> list:
    """bm25-ranked rows (repo, path, lang, kind, score); lower score = better."""
    sql = ("SELECT f.repo,f.path,f.lang,f.kind,bm25(chunks_fts,2.0,1.0,0.5) s FROM chunks_fts "
           "JOIN chunks c ON c.id=chunks_fts.rowid JOIN files f ON f.id=c.file_id WHERE chunks_fts MATCH ?")
    args: list = [" OR ".join(f'"{t}"' for t in toks)]
    for col, vals in (("f.repo", repos), ("f.lang", langs)):
        if vals:
            sql += f" AND {col} IN ({','.join('?' * len(vals))})"
            args += vals
    if kind:
        sql += " AND f.kind=?"; args.append(kind)
    if path_glob:  # shortcut: SQLite GLOB, '*' also crosses '/', so '**' == '*'; fine for filtering
        sql += " AND f.path GLOB ?"; args.append(path_glob)
    return db.execute(sql + " ORDER BY s LIMIT ?", args + [k]).fetchall()
