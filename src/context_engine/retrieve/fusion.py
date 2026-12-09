"""Rank fusion (design D10): Reciprocal Rank Fusion (k = RRF_K) over the BM25, vector and symbol-match chunk lists, then grouping by file
(a file ranks by its best chunk, at most FILE_CHUNKS chunks per file, k files) and snippets. `why` lists the contributing signals."""
import logging, os
from .. import config
from . import assemble, lexical, rerank, semantic, symbol
from .localise import snippet

log = logging.getLogger("context_engine")


def fuse(lists: dict[str, list[dict]]) -> list[dict]:
    """lists: signal name -> ranked chunks. Returns chunks (each with score, why) by descending RRF score."""
    acc: dict = {}
    for signal, chunks in lists.items():
        for rank, c in enumerate(chunks, 1):
            e = acc.setdefault((c["repo"], c["path"], c["start_line"], c["end_line"]), {**c, "score": 0.0, "why": []})
            e["score"] += config.RRF_WEIGHTS[signal] / (config.RRF_K + rank)
            e["why"].append(signal)
    # ties broken by location, so a rebuilt index (new chunk ids, other FTS row order) ranks the same
    return sorted(acc.values(), key=lambda e: (-e["score"], e["repo"], e["path"], e["start_line"]))


def search(db, repo_paths: dict, query, keywords, repos, langs, path_glob, kind, k) -> list[dict]:
    """Up to k files (best chunk first, at most FILE_CHUNKS chunks each), as a flat list of chunk results."""
    toks = lexical.tokens(query, keywords)
    lists = {"bm25": lexical.hits(db, toks, repos, langs, path_glob, kind),
             "sym": symbol.hits(db, query, keywords, repos, langs, path_glob, kind)}
    try:
        lists["vec"] = semantic.hits(db, query, keywords, repos, langs, path_glob, kind)
    except Exception:  # a broken model must not take lexical search down
        log.exception("semantic search failed, using bm25 only")
    fused = fuse(lists)
    if config.load()["rerank"]:
        try:
            fused = rerank.rerank(fused, query + " " + " ".join(keywords or []), repo_paths)
        except Exception:
            log.exception("rerank failed, keeping fused order")
    files: dict = {}
    for c in assemble.dedupe(fused):
        files.setdefault((c["repo"], c["path"]), []).append(c)
    out = []
    for (repo, rel), chunks in list(files.items())[:k]:
        for c in chunks[:config.FILE_CHUNKS]:
            out.append({**c, "score": round(c["score"], 6),
                        "snippet": snippet(os.path.join(repo_paths.get(repo, ""), rel), toks, c["start_line"], c["end_line"])})
    return out
