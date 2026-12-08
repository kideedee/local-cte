"""Source code chunking with tree-sitter (cAST style): a node of <= 150 lines is one unit, bigger nodes are split
recursively by children, adjacent units are merged up to 150 lines. Each chunk gets a qualified symbol."""
from functools import lru_cache
import tree_sitter as ts
import tree_sitter_language_pack as pack
from ... import config
from .base import Chunk, split_lines


@lru_cache(maxsize=None)
def _parser(grammar: str) -> ts.Parser:
    return ts.Parser(pack.get_language(grammar))


def prefetch() -> None:
    """Load every configured grammar once; tree-sitter-language-pack downloads a missing one on first use (cached afterwards)."""
    for g in config.TS_LANGS.values():
        _parser(g)


def _rows(n) -> tuple[int, int]:
    e = n.end_point.row - (1 if n.end_point.column == 0 and n.end_point.row > n.start_point.row else 0)
    return n.start_point.row, e


def _name(n) -> str | None:
    """Defined name of a declaration / definition node (class, method, ...), else None."""
    if n.type.endswith(("_declaration", "_definition", "_item")):
        x = n.child_by_field_name("name")
        return x.text.decode("utf-8", "replace") if x is not None else None


def _error_lines(n, acc: set) -> None:
    if n.type == "ERROR" or n.is_missing:
        acc.update(range(n.start_point.row, n.end_point.row + 1))
    elif n.has_error:
        for c in n.children:
            _error_lines(c, acc)


def _atoms(node, stack: list, inherit, out: list) -> None:
    """Flatten to (start_row, end_row, symbol, is_comment) units of <= CHUNK_MAX lines, in file order."""
    for c in node.children:
        s, e = _rows(c)
        name = _name(c)
        sym = ".".join(stack + [name]) if name else inherit
        if e - s + 1 <= config.CHUNK_MAX:
            out.append((s, e, sym, "comment" in c.type))
        elif c.child_count:
            _atoms(c, stack + [name] if name else stack, sym, out)
        else:  # shortcut: a single huge token (string / comment) is cut at 150 lines
            out += [(a, min(a + config.CHUNK_MAX - 1, e), sym, False) for a in range(s, e + 1, config.CHUNK_MAX)]


def _glue_comments(atoms: list) -> list:
    """Attach a comment (javadoc) to the declaration right after it, when the pair still fits."""
    out, i = [], 0
    while i < len(atoms):
        s, e, sym, com = atoms[i]
        if com and i + 1 < len(atoms) and atoms[i + 1][0] <= e + 1 and atoms[i + 1][1] - s + 1 <= config.CHUNK_MAX:
            atoms[i + 1] = (s, atoms[i + 1][1], atoms[i + 1][2], atoms[i + 1][3])
        else:
            out.append((s, e, sym, com))
        i += 1
    return out


def chunk(text: str, grammar: str, kind: str) -> list[Chunk] | None:
    """Chunks, or None when the parse is too broken (caller falls back to line windows)."""
    root = _parser(grammar).parse(text.encode("utf-8")).root_node
    lines = split_lines(text)
    if root.has_error:
        bad: set = set()
        _error_lines(root, bad)
        if len(bad) > config.ERR_RATIO * len(lines):
            return None
    atoms: list = []
    _atoms(root, [], None, atoms)
    out, cur = [], None  # cur = [start, end, symbol]
    for s, e, sym, _ in _glue_comments(atoms):
        if cur and e - cur[0] + 1 > config.CHUNK_MAX:
            out.append(cur); cur = None
        if cur:
            cur[1], cur[2] = e, cur[2] or sym
        else:
            cur = [s, e, sym]
    if cur:
        out.append(cur)
    return [Chunk(s + 1, e + 1, kind, sym, "\n".join(lines[s:e + 1])) for s, e, sym in out] or None
