"""Code graph extraction (design D11), run per file inside the file's index transaction.

Java: definitions + call / inherit references from the grammar's tags query (tree-sitter-language-pack ships it) and import
edges; routes and constants come from routes.py. OpenAPI: routes only."""
from typing import NamedTuple
import tree_sitter as ts
import tree_sitter_language_pack as pack
from functools import lru_cache
from .. import config
from .chunk import code
from .routes import java_routes, node_text, openapi_routes, qual_name

class Rows(NamedTuple):
    symbols: list  # (name, qual, kind, start, end)
    edges: list  # (kind, src, dst, hint, line)
    routes: list  # (role, method, base, expr, path, norm, symbol, line)
    consts: list  # (name, expr)


@lru_cache(maxsize=None)
def _tags(grammar: str):
    lang = pack.get_language(grammar)
    return lang, ts.Query(lang, pack.get_tags_query(grammar))

def _skip(name: str) -> bool:
    return len(name) < config.MIN_SYMBOL or name.lower() in config.STOP_NAMES

def _var_types(root) -> dict:
    """Declared type of each variable, parameter and field name in the file (`RefundService svc` -> svc: RefundService), so a call
    hint `svc.create()` can name the receiver's class. shortcut: one map per file, not per scope: a name declared with two
    different types (or as `var`) is dropped and its calls keep the variable name as hint; scope it if that proves common."""
    types: dict = {}
    stack = [root]
    while stack:
        n = stack.pop()
        stack.extend(n.named_children)
        t = n.child_by_field_name("type")
        if t is None or n.type not in ("field_declaration", "local_variable_declaration", "formal_parameter",
                                       "catch_formal_parameter", "enhanced_for_statement", "resource"):
            continue
        tname = node_text(t).split("<")[0].split("[")[0].rsplit(".", 1)[-1].strip()
        names = [d.child_by_field_name("name") for d in n.named_children if d.type == "variable_declarator"] or [n.child_by_field_name("name")]
        for nm in filter(None, names):
            v = node_text(nm)
            types[v] = tname if types.get(v, tname) == tname and tname != "var" else None
    return {k: v for k, v in types.items() if v}


def _tag_rows(root) -> tuple[list, list]:
    lang, q = _tags("java")
    symbols, edges = [], []
    types = _var_types(root)
    for _, caps in ts.QueryCursor(q).matches(root):
        name_n = caps["name"][0]
        name, line = node_text(name_n), name_n.start_point.row + 1
        for cap, nodes in caps.items():
            n = nodes[0]
            if cap.startswith("definition."):
                if not _skip(name):
                    symbols.append((name, qual_name(n), cap.split(".")[1], n.start_point.row + 1, n.end_point.row + 1))
            elif _skip(name):
                continue
            elif cap == "reference.call":  # name_n is the method; its parent is the invocation
                obj = name_n.parent.child_by_field_name("object")  # receiver: `refundService.create()` / `this.refundService.create()` -> refundService
                if obj is not None and obj.type == "field_access":
                    obj = obj.child_by_field_name("field")
                hint = node_text(obj) if obj is not None and obj.type == "identifier" else None
                hint = types.get(hint, hint) if hint and hint[0].islower() else hint  # variable -> its declared class
                edges.append(("call", qual_name(name_n), name, hint, line))
            elif cap == "reference.class":
                edges.append(("inherit" if n.type == "superclass" else "call", qual_name(name_n), name, None, line))
            elif cap == "reference.implementation":
                edges.append(("inherit", qual_name(name_n), name, None, line))
    return symbols, edges


def _imports(root) -> list:
    out = []
    for c in root.children:
        if c.type == "import_declaration":
            sc = next((x for x in c.named_children if x.type == "scoped_identifier"), None)  # `a.b.*` has an asterisk sibling, not matched
            if sc is None or c.children[-2].type == "asterisk":
                continue
            fqn = node_text(sc)
            name = fqn.rsplit(".", 1)[-1]
            if not _skip(name) and not fqn.startswith(("java.", "javax.")):
                out.append(("import", None, name, fqn, c.start_point.row + 1))
    return out

def extract(lang: str, kind: str, text: str, chunks: list) -> Rows:
    """Graph rows of one file (empty for languages without a tags query)."""
    if lang in config.TS_LANGS:
        root = code.parser(config.TS_LANGS[lang]).parse(text.encode("utf-8")).root_node
        symbols, edges = _tag_rows(root)
        routes, consts = java_routes(root)
        return Rows(symbols, edges + _imports(root), routes, consts)
    if lang in ("yaml", "json"):
        return Rows([], [], openapi_routes(chunks), [])
    return Rows([], [], [], [])
