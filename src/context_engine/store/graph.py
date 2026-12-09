"""Code graph tables (design D11): `symbols`, `edges`, `routes` (server and client), `consts`; all rows belong to a file and
are replaced with it. Name resolution and route matching are done by the callers (retrieve/related.py, ingest/graph.py)."""
from .. import config


def insert_graph(db, file_id, symbols, edges, routes, consts) -> None:
    """symbols: (name, qual, kind, start, end); edges: (kind, src, dst, hint, line); routes: (role, method, base, expr, path, norm, symbol, line);
    consts: (name, expr). Caller commits."""
    db.executemany("INSERT INTO symbols(file_id,name,lname,qual,kind,start_line,end_line) VALUES(?,?,?,?,?,?,?)",
                   [(file_id, n, n.lower(), q, k, a, b) for n, q, k, a, b in symbols])
    db.executemany("INSERT INTO edges VALUES(?,?,?,?,?,?)", [(file_id, *e) for e in edges])
    db.executemany("INSERT INTO routes(file_id,role,method,base,expr,path,norm,symbol,line) VALUES(?,?,?,?,?,?,?,?,?)", [(file_id, *r) for r in routes])
    db.executemany("INSERT INTO consts VALUES(?,?,?)", [(file_id, *c) for c in consts])


def delete_graph(db, file_id) -> None:
    for t in config.GRAPH_TABLES:
        db.execute(f"DELETE FROM {t} WHERE file_id=?", (file_id,))


def symbol_chunks(db, exact, prefixes, repos, langs, path_glob, kind, k) -> list:
    """Chunks (repo, path, start_line, end_line, symbol, kind) containing a symbol whose lower-cased name is in `exact` or starts with
    one of `prefixes`; exact matches first, then shorter names."""
    sql = ("SELECT f.repo,f.path,c.start_line,c.end_line,c.symbol,c.kind FROM symbols s JOIN files f ON f.id=s.file_id "
           "JOIN chunks c ON c.file_id=f.id AND s.start_line BETWEEN c.start_line AND c.end_line WHERE ")
    conds, args = [], []
    if exact:
        conds.append(f"s.lname IN ({','.join('?' * len(exact))})"); args += exact
    for p in prefixes:  # terms are [a-z0-9_] only (caller), so no LIKE escaping
        conds.append("s.lname LIKE ?"); args.append(p + "%")
    if not conds:
        return []
    sql += "(" + " OR ".join(conds) + ")"
    for col, vals in (("f.repo", repos), ("f.lang", langs)):
        if vals:
            sql += f" AND {col} IN ({','.join('?' * len(vals))})"; args += vals
    if kind:
        sql += " AND c.kind=?"; args.append(kind)
    if path_glob:
        sql += " AND f.path GLOB ?"; args.append(path_glob)
    order = f"s.lname IN ({','.join('?' * len(exact))}) DESC," if exact else ""
    return db.execute(sql + f" ORDER BY {order} length(s.name), f.repo, f.path, s.start_line LIMIT ?", args + exact + [k]).fetchall()


def symbols_named(db, lname) -> list:
    """Definitions with this lower-cased simple name: (id, file_id, repo, path, name, qual, kind, start_line, end_line)."""
    return db.execute("SELECT s.id,s.file_id,f.repo,f.path,s.name,s.qual,s.kind,s.start_line,s.end_line FROM symbols s "
                      "JOIN files f ON f.id=s.file_id WHERE s.lname=?", (lname,)).fetchall()


def edges_to(db, kind, dst) -> list:
    """Edges of a kind whose target name is `dst`: (file_id, repo, path, src, hint, line)."""
    return db.execute("SELECT e.file_id,f.repo,f.path,e.src,e.hint,e.line FROM edges e JOIN files f ON f.id=e.file_id "
                      "WHERE e.kind=? AND e.dst=?", (kind, dst)).fetchall()


def edges_from(db, kind, file_id, src) -> list:
    """Edges of a kind written inside symbol `src` of a file: (dst, hint, line)."""
    return db.execute("SELECT dst,hint,line FROM edges WHERE kind=? AND file_id=? AND src=?", (kind, file_id, src)).fetchall()


def route_rows(db, role, norm, repo=None) -> list:
    """Routes of a role with this normalised path: (repo, path, line, symbol, method, raw path)."""
    sql = ("SELECT f.repo,f.path,r.line,r.symbol,r.method,r.path FROM routes r JOIN files f ON f.id=r.file_id "
           "WHERE r.role=? AND r.norm=?")
    args = [role, norm]
    if repo:
        sql += " AND f.repo=?"; args.append(repo)
    return db.execute(sql + " ORDER BY f.repo,f.path,r.line", args).fetchall()


def server_route_exprs(db) -> list:
    """Server routes written with constant expressions: (id, file_id, repo, base, expr, path)."""
    return db.execute("SELECT r.id,r.file_id,f.repo,r.base,r.expr,r.norm FROM routes r JOIN files f ON f.id=r.file_id "
                      "WHERE r.role='server' AND r.expr IS NOT NULL").fetchall()


def client_route_templates(db) -> list:
    """Client routes written as `+` templates: (id, file_id, repo, expr, norm)."""
    return db.execute("SELECT r.id,r.file_id,f.repo,r.expr,r.norm FROM routes r JOIN files f ON f.id=r.file_id "
                      "WHERE r.role='client' AND r.expr IS NOT NULL").fetchall()


def all_consts(db) -> list:
    """Every string constant: (file_id, repo, name, expr)."""
    return db.execute("SELECT c.file_id,f.repo,c.name,c.expr FROM consts c JOIN files f ON f.id=c.file_id").fetchall()


def set_route_path(db, route_id, path, norm) -> None:
    db.execute("UPDATE routes SET path=?, norm=? WHERE id=?", (path, norm, route_id))
