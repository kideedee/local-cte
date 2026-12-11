"""Graph questions (design D11): who calls / is called by a symbol, and who serves / calls an HTTP route.

Edges are stored by target *name*, so they are resolved here: among the definitions with that name the best are those whose
class matches the receiver hint (`refundService.create` -> RefundService), then same file, then same repo, then other repos.
A capitalised hint is a class name (static call `Tuple.from(...)`, or a variable whose declared type ingest found:
`List<X> items; items.add(...)` -> List): when no candidate's class matches it, the callee is outside the index and the edge
resolves to nothing. A lower-case hint (a variable of unknown type, e.g. `var`) that matches nothing still falls back to file/repo.
HTTP edges are a join on the normalised path: server routes of `repo` vs client literals of every repo (a client whose method
is unknown matches any method; one with a known method matches only that method, or any when the question names none)."""
from .. import config, store
from ..text import route_norm


def _owner(qual: str, kind: str) -> str:
    return qual if kind != "method" else qual.rsplit(".", 1)[0] if "." in qual else ""


def _best(cands: list, file_id: int, repo: str, hint: str | None) -> list:
    """The definitions (symbols_named rows) an edge written in (file_id, repo) most likely refers to."""
    def tier(d):
        o = _owner(d[5], d[6]).rsplit(".", 1)[-1].lower()
        return (not (hint and o.startswith(hint.lower())), d[1] != file_id, d[2] != repo)
    if not cands:
        return []
    if hint and hint[0].isupper() and all(tier(d)[0] for d in cands):
        return []
    top = min(tier(d) for d in cands)
    return [d for d in cands if tier(d) == top]


def _loc(repo, path, line, symbol, **kw) -> dict:
    return {"repo": repo, "path": path, "line": line, "symbol": symbol, **kw}


def symbol(db, repo: str, name: str) -> dict:
    """Definitions of `name` (`method`, `Class` or `Class.method`) in repo, with callers, callees, subtypes and importers."""
    short = name.rsplit(".", 1)[-1]
    same = store.symbols_named(db, short.lower())
    defs = [d for d in same if d[2] == repo and d[4] == short and (d[5] == name or d[5].endswith("." + name))]
    out = {"found": bool(defs), "definitions": [_loc(d[2], d[3], d[7], d[5], kind=d[6]) for d in defs],
           "callers": [], "callees": [], "inherited_by": [], "imported_by": []}
    seen: dict = {k: set() for k in ("callers", "inherited_by", "imported_by")}
    for d in defs:
        for key, kind in (("callers", "call"), ("inherited_by", "inherit")):
            for fid, r, path, src, hint, line in store.edges_to(db, kind, d[4]):
                if d in _best(same, fid, r, hint) and (r, path, src) not in seen[key]:
                    seen[key].add((r, path, src))
                    out[key].append(_loc(r, path, line, src))
        if d[6] != "method":
            for fid, r, path, src, fqn, line in store.edges_to(db, "import", d[4]):
                if d[3].endswith(fqn.replace(".", "/") + ".java") and (r, path) not in seen["imported_by"]:
                    seen["imported_by"].add((r, path))
                    out["imported_by"].append(_loc(r, path, line, None))
        seen_c = set()
        for dst, hint, line in store.edges_from(db, "call", d[1], d[5]):
            for c in _best([x for x in store.symbols_named(db, dst.lower()) if x[4] == dst], d[1], d[2], hint):
                if c[0] not in seen_c:
                    seen_c.add(c[0])
                    out["callees"].append(_loc(c[2], c[3], c[7], c[5]))
    return {k: v[:config.RELATED_LIMIT] if isinstance(v, list) else v for k, v in out.items()}


def route(db, repo: str, spec: str) -> dict:
    """Server handlers of `[METHOD] /path` in repo and the client literals (all repos) whose normalised path equals it."""
    head, _, rest = spec.strip().partition(" ")
    method, path = (head.upper(), rest) if rest and head.upper() in config.JAXRS else (None, spec)
    norm = route_norm(path)
    handlers = [_loc(r, p, line, sym, method=m, route=raw) for r, p, line, sym, m, raw in store.route_rows(db, "server", norm, repo)
                if not method or m == method]
    clients = [_loc(r, p, line, sym, method=m, literal=raw) for r, p, line, sym, m, raw in store.route_rows(db, "client", norm)
               if not method or m in (None, method)]
    return {"found": bool(handlers), "route": norm, "handlers": handlers[:config.RELATED_LIMIT], "clients": clients[:config.RELATED_LIMIT]}
