"""Code graph extraction (design D11), run per file inside the file's index transaction.

Java: definitions + call / inherit references from the grammar's tags query (tree-sitter-language-pack ships it), import edges,
string constants, JAX-RS server routes (class @Path + verb annotation + method @Path) and client path literals.
OpenAPI: one server route per operation chunk. Route paths written with constants (`@Path(Cls.ROOT + "/x")`) are stored as
expressions and resolved by `resolve_routes` once the whole repo is indexed (a constant may live in a file indexed later).
HTTP edges are not stored: `retrieve.related` joins client and server routes on the normalised path, so they are always current."""
from typing import NamedTuple
import tree_sitter as ts
import tree_sitter_language_pack as pack
from functools import lru_cache
from .. import config, store
from ..text import route_norm
from .chunk import code

class Rows(NamedTuple):
    symbols: list  # (name, qual, kind, start, end)
    edges: list  # (kind, src, dst, hint, line)
    routes: list  # (role, method, base, expr, path, norm, symbol, line)
    consts: list  # (name, expr)


@lru_cache(maxsize=None)
def _tags(grammar: str):
    lang = pack.get_language(grammar)
    return lang, ts.Query(lang, pack.get_tags_query(grammar))


def _text(n) -> str:
    return n.text.decode("utf-8", "replace")


def _qual(n) -> str | None:
    """Qualified name of the declaration enclosing (or being) node n: Outer.Inner.method."""
    names = []
    while n is not None:
        if n.type in config.JAVA_DECLS and (x := n.child_by_field_name("name")) is not None:
            names.append(_text(x))
        n = n.parent
    return ".".join(reversed(names)) or None


def _skip(name: str) -> bool:
    return len(name) < config.MIN_SYMBOL or name.lower() in config.STOP_NAMES


def _anns(decl):
    """(simple name, argument expression node or None) of every annotation of a declaration."""
    mods = next((c for c in decl.children if c.type == "modifiers"), None)
    for a in mods.children if mods else []:
        if a.type not in ("annotation", "marker_annotation"):
            continue
        name = a.child_by_field_name("name")
        args = a.child_by_field_name("arguments")
        arg = None
        for c in args.named_children if args else []:
            arg = c.child_by_field_name("value") if c.type == "element_value_pair" and _text(c.child_by_field_name("key")) == "value" else (
                arg or (c if c.type != "element_value_pair" else None))
        yield _text(name).rsplit(".", 1)[-1], arg


def _tag_rows(root) -> tuple[list, list]:
    lang, q = _tags("java")
    symbols, edges = [], []
    for _, caps in ts.QueryCursor(q).matches(root):
        name_n = caps["name"][0]
        name, line = _text(name_n), name_n.start_point.row + 1
        for cap, nodes in caps.items():
            n = nodes[0]
            if cap.startswith("definition."):
                if not _skip(name):
                    symbols.append((name, _qual(n), cap.split(".")[1], n.start_point.row + 1, n.end_point.row + 1))
            elif _skip(name):
                continue
            elif cap == "reference.call":  # name_n is the method; its parent is the invocation
                obj = name_n.parent.child_by_field_name("object")  # receiver: `refundService.create()` / `this.refundService.create()` -> refundService
                if obj is not None and obj.type == "field_access":
                    obj = obj.child_by_field_name("field")
                hint = _text(obj) if obj is not None and obj.type == "identifier" else None
                edges.append(("call", _qual(name_n), name, hint, line))
            elif cap == "reference.class":
                edges.append(("inherit" if n.type == "superclass" else "call", _qual(name_n), name, None, line))
            elif cap == "reference.implementation":
                edges.append(("inherit", _qual(name_n), name, None, line))
    return symbols, edges


def _imports(root) -> list:
    out = []
    for c in root.children:
        if c.type == "import_declaration":
            sc = next((x for x in c.named_children if x.type == "scoped_identifier"), None)  # `a.b.*` has an asterisk sibling, not matched
            if sc is None or c.children[-2].type == "asterisk":
                continue
            fqn = _text(sc)
            name = fqn.rsplit(".", 1)[-1]
            if not _skip(name) and not fqn.startswith(("java.", "javax.")):
                out.append(("import", None, name, fqn, c.start_point.row + 1))
    return out


def _is_const(field) -> bool:
    mods = next((c for c in field.children if c.type == "modifiers"), None)
    words = set(_text(mods).split()) if mods else set()
    return field.parent.type == "interface_body" or {"static", "final"} <= words


def _verb(call) -> str | None:
    """HTTP verb of a client call: an `HttpMethod.X` argument, else the verb in the method name (`getMono` -> GET)."""
    args = call.child_by_field_name("arguments")
    for a in args.named_children if args else []:
        if a.type == "field_access" and _text(a.child_by_field_name("object")) == "HttpMethod":
            v = _text(a.child_by_field_name("field")).upper()
            if v in config.JAXRS:
                return v
    m = config.VERB_CALL.match(_text(call.child_by_field_name("name")))
    return m[1].upper() if m else None


def _decl_name(n) -> str | None:
    """Name of the variable (field or local) that a literal initialises, else None."""
    while n is not None and n.type not in ("method_declaration", "class_body", "constructor_declaration"):
        if n.type in ("variable_declarator", "field_declaration"):
            d = n if n.type == "variable_declarator" else next((c for c in n.children if c.type == "variable_declarator"), None)
            return _text(d.child_by_field_name("name")) if d is not None else None
        n = n.parent
    return None


def _verb_uses(calls) -> dict:
    """What verb-named calls receive: identifier text and string-literal start byte -> {verbs}, over all descendants of their arguments."""
    uses: dict = {}
    for call, verb in calls:
        stack = list(call.child_by_field_name("arguments").children)
        while stack:
            x = stack.pop()
            if x.type == "identifier":
                uses.setdefault(_text(x), set()).add(verb)
            elif x.type == "string_literal":
                uses.setdefault(x.start_byte, set()).add(verb)
            stack.extend(x.children)
    return uses


def _walk(n, routes, consts, clients, calls) -> None:
    """One pass over the tree: routes of classes, constants, client string literals (node, text, symbol) and verb-named calls."""
    t = n.type
    if t in ("class_declaration", "interface_declaration"):
        base = next((a for k, a in _anns(n) if k == "Path"), None)
        body = n.child_by_field_name("body")
        for m in body.children if body else []:
            if m.type != "method_declaration":
                continue
            ann = list(_anns(m))
            for verb in (k for k, _ in ann if k in config.JAXRS):
                expr = next((a for k, a in ann if k == "Path"), None)
                routes.append(("server", verb, _text(base) if base is not None else "", _text(expr) if expr is not None else "", None, None,
                               _qual(m), m.start_point.row + 1))
    elif t == "field_declaration":
        if _is_const(n):
            for d in (c for c in n.children if c.type == "variable_declarator"):
                v = d.child_by_field_name("value")
                if v is not None:
                    consts.append((_text(d.child_by_field_name("name")), _text(v)))
            return  # constants define paths, they do not call them
    elif t == "annotation" and _text(n.child_by_field_name("name")).rsplit(".", 1)[-1] == "Path":
        return
    elif t == "string_literal":
        s = _text(n)[1:-1]
        if not s.startswith('""') and config.CLIENT_LITERAL.match(s):
            clients.append((n, s))
        return
    elif t == "method_invocation" and (v := _verb(n)):
        calls.append((n, v))
    for c in n.children:
        _walk(c, routes, consts, clients, calls)


def _client_rows(clients, calls) -> list:
    """One row per (literal, verb): the verbs of the calls receiving the literal directly or through the variable it initialises
    (same file); no such call -> one row with unknown method."""
    uses, out = _verb_uses(calls), []
    for n, s in clients:
        var = _decl_name(n)
        sym = _qual(n)
        sym = f"{sym}.{var}" if sym and var and any(a.type == "field_declaration" for a in _ancestors(n)) else sym
        verbs = uses.get(n.start_byte) or (uses.get(var) if var else None) or {None}
        out += [("client", v, None, None, s, route_norm(s), sym, n.start_point.row + 1) for v in sorted(verbs, key=str)]
    return out


def _ancestors(n):
    n = n.parent
    while n is not None:
        yield n
        n = n.parent


def extract(lang: str, kind: str, text: str, chunks: list) -> Rows:
    """Graph rows of one file (empty for languages without a tags query)."""
    if lang in config.TS_LANGS:
        root = code.parser(config.TS_LANGS[lang]).parse(text.encode("utf-8")).root_node
        symbols, edges = _tag_rows(root)
        routes, consts, clients, calls = [], [], [], []
        _walk(root, routes, consts, clients, calls)
        return Rows(symbols, edges + _imports(root), routes + _client_rows(clients, calls), consts)
    if lang in ("yaml", "json"):  # OpenAPI operation chunks are `METHOD /path`
        routes = []
        for c in chunks:
            m, _, path = (c.symbol or "").partition(" ")
            if c.kind == "api" and path:
                routes.append(("server", m.upper(), None, None, path, route_norm(path), c.symbol, c.start))
        return Rows([], [], routes, [])
    return Rows([], [], [], [])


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


def resolve_routes(db) -> None:
    """Fill path / norm of server routes written with constants (caller commits). Run after files change: a constant in one file
    (or repo) can change the path of a route in another."""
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
