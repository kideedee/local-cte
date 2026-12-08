"""Keyword (BM25) retriever: query + keywords -> folded / split tokens -> chunk FTS search -> ranked chunks."""
import re
from .. import config, store
from ..text import fold, parts


def tokens(query: str, keywords) -> list[str]:
    seen = {}
    for text in [query, *(keywords or [])]:
        for w in re.findall(r"[^\W_]+", text):
            for t in [w, *(parts(w) if len(parts(w)) > 1 else [])]:
                t = fold(t)
                if len(t) > 1:
                    seen.setdefault(t, 1)
    return list(seen)[:64]


def hits(db, toks: list[str], repos, langs, path_glob, kind) -> list[dict]:
    """Top CANDIDATES chunks by BM25, best first: {repo, path, start_line, end_line, symbol, kind}."""
    if not toks:
        return []
    return [{"repo": r[0], "path": r[1], "kind": r[3], "start_line": r[5], "end_line": r[6], "symbol": r[7]}
            for r in store.fts_search(db, toks, repos, langs, path_glob, kind, config.CANDIDATES)]
