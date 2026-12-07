"""Keyword (BM25) retriever: query + keywords -> folded / split tokens -> FTS search -> hits with localised lines."""
import os, re
from .. import store
from ..text import fold, parts
from .localise import localise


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
    toks = tokens(query, keywords)
    if not toks:
        return []
    out = []
    for repo, rel, lang, kd, s in store.fts_search(db, toks, repos, langs, path_glob, kind, k):
        a, b, snip = localise(os.path.join(repo_paths.get(repo, ""), rel), toks)
        out.append({"repo": repo, "path": rel, "start_line": a, "end_line": b, "kind": kd, "score": round(-s, 4),
                    "why": ["bm25"], "snippet": snip})
    return out
