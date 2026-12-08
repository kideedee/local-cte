"""Keyword (BM25) retriever: query + keywords -> folded / split tokens -> chunk FTS search -> results grouped by file."""
import os, re
from .. import config, store
from ..text import fold, parts
from .localise import snippet


def tokens(query: str, keywords) -> list[str]:
    seen = {}
    for text in [query, *(keywords or [])]:
        for w in re.findall(r"[^\W_]+", text):
            for t in [w, *(parts(w) if len(parts(w)) > 1 else [])]:
                t = fold(t)
                if len(t) > 1:
                    seen.setdefault(t, 1)
    return list(seen)[:64]


def search(db, repo_paths: dict, query, keywords, repos, langs, path_glob, kind, k):
    """Up to k files (best chunk first, at most FILE_CHUNKS chunks each), as a flat list of chunk results."""
    toks = tokens(query, keywords)
    if not toks:
        return []
    files: dict = {}  # (repo, path) -> chunk rows, in rank order; dict order = file rank
    for row in store.fts_search(db, toks, repos, langs, path_glob, kind, config.CANDIDATES):
        files.setdefault((row[0], row[1]), []).append(row)
    out = []
    for (repo, rel), rows in list(files.items())[:k]:
        for _, _, _, kd, s, a, b, sym in rows[:config.FILE_CHUNKS]:
            out.append({"repo": repo, "path": rel, "start_line": a, "end_line": b, "symbol": sym, "kind": kd,
                        "score": round(-s, 4), "why": ["bm25"],
                        "snippet": snippet(os.path.join(repo_paths.get(repo, ""), rel), toks, a, b)})
    return out
