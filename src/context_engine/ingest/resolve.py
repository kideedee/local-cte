"""Route paths written with constants (design D11): server `@Path(Cls.ROOT + "/x")` expressions and client `+` templates are
evaluated with the string constants of every indexed file (same file > same repo > any repo). Runs after files change, since a
constant in one file can change a route in another; in a client template a leading unknown part is the base URL and is dropped,
a later one becomes `{}`."""
import json
from .. import config, store
from ..text import route_norm


def _eval(expr: str, file_id: int, repo: str, consts: dict, depth: int = 0) -> str:
    """Value of a Java string-constant expression (literals, `+`, parentheses, constant names); ValueError when unknown."""
    if config.ROUTE_TOKEN.sub("", expr).strip() or depth > 8:
        raise ValueError(expr)
    toks, i = config.ROUTE_TOKEN.findall(expr), 0

    def seq() -> str:
        nonlocal i
        out = ""
        while True:
            if i >= len(toks):
                raise ValueError(expr)
            tok = toks[i]; i += 1
            if tok == "(":
                out += seq()
                if i >= len(toks) or toks[i] != ")":
                    raise ValueError(expr)
                i += 1
            elif tok[0] == '"':
                out += tok[1:-1].replace('\\"', '"')
            elif tok[0] not in "+)":
                cands = consts.get(tok.rsplit(".", 1)[-1], [])
                pick = next((c for pred in (lambda c: c[0] == file_id, lambda c: c[1] == repo, lambda c: True) for c in cands if pred(c)), None)
                if pick is None:
                    raise ValueError(tok)
                out += _eval(pick[2], pick[0], pick[1], consts, depth + 1)
            else:
                raise ValueError(expr)
            if i < len(toks) and toks[i] == "+":
                i += 1
                continue
            return out
    return seq()


def _template_path(parts: list, fid: int, repo: str, consts: dict) -> str | None:
    """Path of a client template: constants resolved, leading unknown parts (base URL) dropped, other unknowns -> `{}`;
    None unless the result looks like a path."""
    vals = []
    for kind, v in parts:
        if kind == "lit":
            vals.append(v)
        elif kind == "name":
            try:
                vals.append(_eval(v, fid, repo, consts))
            except ValueError:
                vals.append(None)
        else:
            vals.append(None)
    while vals and vals[0] is None:
        vals.pop(0)
    path = "".join("{}" if v is None else v for v in vals)
    return path if config.CLIENT_LITERAL.match(path) else None


def resolve_routes(db) -> None:
    """Fill path / norm of server routes written with constants and of client templates (caller commits). Run after files change:
    a constant in one file (or repo) can change the path of a route in another."""
    consts: dict = {}
    for fid, repo, name, expr in store.all_consts(db):
        consts.setdefault(name, []).append((fid, repo, expr))
    for rid, fid, repo, base, expr, old in store.server_route_exprs(db):
        try:
            path = _eval(base, fid, repo, consts).rstrip("/") + "/" + _eval(expr or '""', fid, repo, consts).lstrip("/") if base else _eval(expr or '""', fid, repo, consts)
        except ValueError:
            path = None
        norm = route_norm(path) if path is not None else None
        if norm != old:
            store.set_route_path(db, rid, path, norm)
    for rid, fid, repo, expr, old in store.client_route_templates(db):
        path = _template_path(json.loads(expr), fid, repo, consts)
        norm = route_norm(path) if path is not None else None
        if norm != old:
            store.set_route_path(db, rid, path, norm)
