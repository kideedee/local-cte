"""HTTP routes of the code graph (design D11), run per file inside the file's index transaction.

Java: JAX-RS server routes (class @Path + verb annotation + method @Path), string constants, and client paths: whole literals,
and `+` concatenations stored as templates (literal / name / unknown parts). Paths written with constants are completed later
by resolve.py, once the constants of every file are known.
OpenAPI: one server route per operation chunk. HTTP edges are not stored: `retrieve.related` joins client and server routes
on the normalised path, so they are always current. Also holds the tree helpers shared with graph.py."""
import json
from .. import config
from ..text import route_norm


def node_text(n) -> str:
    return n.text.decode("utf-8", "replace")


def qual_name(n) -> str | None:
    """Qualified name of the declaration enclosing (or being) node n: Outer.Inner.method."""
    names = []
    while n is not None:
        if n.type in config.JAVA_DECLS and (x := n.child_by_field_name("name")) is not None:
            names.append(node_text(x))
        n = n.parent
    return ".".join(reversed(names)) or None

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
            arg = c.child_by_field_name("value") if c.type == "element_value_pair" and node_text(c.child_by_field_name("key")) == "value" else (
                arg or (c if c.type != "element_value_pair" else None))
        yield node_text(name).rsplit(".", 1)[-1], arg

def _is_const(field) -> bool:
    mods = next((c for c in field.children if c.type == "modifiers"), None)
    words = set(node_text(mods).split()) if mods else set()
    return field.parent.type == "interface_body" or {"static", "final"} <= words


def _verb(call) -> str | None:
    """HTTP verb of a client call: an `HttpMethod.X` argument, else the verb in the method name (`getMono` -> GET)."""
    args = call.child_by_field_name("arguments")
    for a in args.named_children if args else []:
        if a.type == "field_access" and node_text(a.child_by_field_name("object")) == "HttpMethod":
            v = node_text(a.child_by_field_name("field")).upper()
            if v in config.JAXRS:
                return v
    m = config.VERB_CALL.match(node_text(call.child_by_field_name("name")))
    return m[1].upper() if m else None


def _scope(n) -> int | None:
    """Start byte of the method / constructor around n, None at class level."""
    while n is not None and n.type not in ("class_body", "interface_body"):
        if n.type in ("method_declaration", "constructor_declaration"):
            return n.start_byte
        n = n.parent
    return None


def _decl_name(n):
    """Lookup key of the variable a path initialises: (method, name) for a local, name for a field, else None."""
    while n is not None and n.type not in ("method_declaration", "class_body", "constructor_declaration"):
        if n.type in ("variable_declarator", "field_declaration"):
            d = n if n.type == "variable_declarator" else next((c for c in n.children if c.type == "variable_declarator"), None)
            if d is None:
                return None
            name, scope = node_text(d.child_by_field_name("name")), _scope(d)
            return (scope, name) if scope is not None else name
        n = n.parent
    return None


def _verb_uses(calls) -> dict:
    """What verb-named calls receive: identifier text and string-literal start byte -> {verbs}, over all descendants of their arguments."""
    uses: dict = {}
    for call, verb in calls:
        stack = list(call.child_by_field_name("arguments").children)
        while stack:
            x = stack.pop()
            if x.type == "identifier":  # fields: by name in the whole file; locals: only inside the calling method
                uses.setdefault(node_text(x), set()).add(verb)
                uses.setdefault((_scope(call), node_text(x)), set()).add(verb)
            elif x.type in ("string_literal", "binary_expression"):
                uses.setdefault(x.start_byte, set()).add(verb)
            stack.extend(x.children)
    return uses


def _parts(n) -> list:
    """Template of a string expression: ("lit", text) / ("name", Cls.CONST or CONST) / ("unk", None) parts, in order."""
    t = n.type
    if t == "string_literal":
        return [("lit", node_text(n)[1:-1])]
    if t == "binary_expression" and node_text(n.child_by_field_name("operator")) == "+":
        return _parts(n.child_by_field_name("left")) + _parts(n.child_by_field_name("right"))
    if t == "parenthesized_expression" and n.named_children:
        return _parts(n.named_children[0])
    if t in ("identifier", "field_access"):
        return [("name", node_text(n))]
    if t == "method_invocation" and node_text(n.child_by_field_name("name")) in config.PATH_KEEPING_CALLS and n.child_by_field_name("object"):
        return _parts(n.child_by_field_name("object"))  # `Uri.X.replace("{id}", id)` is still route X
    return [("unk", None)]


def _walk(n, routes, consts, clients, calls) -> None:
    """One pass over the tree: routes of classes, constants, client paths ((node, text) for literals, (node, parts) for `+`
    templates) and verb-named calls."""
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
                routes.append(("server", verb, node_text(base) if base is not None else "", node_text(expr) if expr is not None else "", None, None,
                               qual_name(m), m.start_point.row + 1))
    elif t in ("field_declaration", "constant_declaration"):  # constant_declaration = field of an interface (always constant)
        if t == "constant_declaration" or _is_const(n):
            for d in (c for c in n.children if c.type == "variable_declarator"):
                v = d.child_by_field_name("value")
                if v is not None:
                    consts.append((node_text(d.child_by_field_name("name")), node_text(v)))
            return  # constants define paths, they do not call them
    elif t == "annotation" and node_text(n.child_by_field_name("name")).rsplit(".", 1)[-1] == "Path":
        return
    elif t == "binary_expression" and node_text(n.child_by_field_name("operator")) == "+":
        parts = _parts(n)
        if any(k == "lit" and "/" in v for k, v in parts) or any(k == "name" and config.CONST_NAME.match(v) for k, v in parts):
            clients.append((n, parts))
            return  # its literals are part of the template, not clients of their own
    elif t == "string_literal":
        s = node_text(n)[1:-1]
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
        sym = qual_name(n)
        sym = f"{sym}.{var}" if sym and isinstance(var, str) and any(a.type == "field_declaration" for a in _ancestors(n)) else sym
        verbs = uses.get(n.start_byte) or (uses.get(var) if var else None) or {None}
        if isinstance(s, str):
            out += [("client", v, None, None, s, route_norm(s), sym, n.start_point.row + 1) for v in sorted(verbs, key=str)]
        else:  # template: path filled in by resolve_routes
            out += [("client", v, None, json.dumps(s), None, None, sym, n.start_point.row + 1) for v in sorted(verbs, key=str)]
    return out


def _ancestors(n):
    n = n.parent
    while n is not None:
        yield n
        n = n.parent

def java_routes(root) -> tuple[list, list]:
    """(routes, consts) of one parsed Java file."""
    routes, consts, clients, calls = [], [], [], []
    _walk(root, routes, consts, clients, calls)
    return routes + _client_rows(clients, calls), consts


def openapi_routes(chunks) -> list:
    """Server routes of OpenAPI operation chunks (`METHOD /path`)."""
    out = []
    for c in chunks:
        m, _, path = (c.symbol or "").partition(" ")
        if c.kind == "api" and path:
            out.append(("server", m.upper(), None, None, path, route_norm(path), c.symbol, c.start))
    return out
