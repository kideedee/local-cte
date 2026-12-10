"""Vector retriever (design D9): the int8 vectors of all chunks that have one, held in one numpy matrix, brute-force dot product.

The matrix is rebuilt when the chunk set or the cache changes (checked per query, two cheap counts); rows of keys
already in the matrix are copied, only new keys are read from embed-cache.db. Kept as float32 so a query is one BLAS
matmul (int8 @ float32 would upcast the whole matrix on every query). Status: unavailable (model files missing), building (some chunks have
no vector yet), ready."""
import fnmatch, threading
import numpy as np
from .. import config, embedding, store

_lock = threading.Lock()
_ix: dict = {"sig": None, "rows": {}, "meta": [], "M": None, "total": 0}  # rows: cache key -> row of M


def _sync(db, model: str) -> dict:
    """Bring the in-RAM matrix in line with index.db + cache (callers hold _lock)."""
    cache = store.connect_cache()
    try:
        sig = (model, store.chunk_sig(db), store.vector_count(cache))
        if sig == _ix["sig"]:
            return _ix
        rows = store.chunk_rows(db)
        keyed = [(embedding.key(model, r[8]), r) for r in rows]
        old_rows, old_M = _ix["rows"], _ix["M"]
        if _ix["sig"] is not None and _ix["sig"][0] != model:
            old_rows, old_M = {}, None  # other model: other vectors
        new = store.get_vectors(cache, [k for k, _ in keyed if k not in old_rows])
        keyed = [(k, r) for k, r in keyed if k in old_rows or k in new]
        # shortcut: rebuilt on every change (old rows copied, new ones read), fine up to ~100k chunks; make it incremental beyond that
        M = None
        if keyed:
            dim = old_M.shape[1] if old_M is not None else len(next(iter(new.values())))
            M = np.empty((len(keyed), dim), np.float32)
            keep = [(i, old_rows[k]) for i, (k, _) in enumerate(keyed) if k in old_rows]
            add = [(i, k) for i, (k, _) in enumerate(keyed) if k not in old_rows]
            if keep:
                M[[i for i, _ in keep]] = old_M[[j for _, j in keep]]
            if add:
                M[[i for i, _ in add]] = np.frombuffer(b"".join(new[k] for _, k in add), np.int8).reshape(len(add), dim)
        _ix.update(sig=sig, rows={k: i for i, (k, _) in enumerate(keyed)}, total=len(rows), M=M,
                   meta=[dict(repo=r[1], path=r[2], lang=r[3], kind=r[4], start_line=r[5], end_line=r[6], symbol=r[7]) for _, r in keyed])
        return _ix
    finally:
        cache.close()


def status(db) -> str:
    model = config.load()["model"]
    if not embedding.available(model):
        return "unavailable"
    with _lock:
        ix = _sync(db, model)
    return "ready" if len(ix["meta"]) == ix["total"] else "building"


def embedded(db) -> dict:
    """repo -> number of chunks that have a vector."""
    model = config.load()["model"]
    if not embedding.available(model):
        return {}
    with _lock:
        out: dict = {}
        for m in _sync(db, model)["meta"]:
            out[m["repo"]] = out.get(m["repo"], 0) + 1
        return out


def hits(db, query: str, keywords, repos, langs, path_glob, kind) -> list[dict]:
    """Top VEC_CANDIDATES chunks by dot product, best first, same shape as lexical.hits."""
    text = " ".join([query, *(keywords or [])]).strip()
    emb = embedding.get()
    if emb is None or not text:
        return []
    q = emb.embed([text], query=True)[0]
    with _lock:
        ix = _sync(db, emb.name)
        if ix["M"] is None:
            return []
        scores = ix["M"] @ q
        meta = ix["meta"]
    if repos or langs or path_glob or kind:  # path_glob as SQLite GLOB in lexical/symbol: '*' crosses '/', case-sensitive
        ok = np.array([(not repos or m["repo"] in repos) and (not langs or m["lang"] in langs) and (not kind or m["kind"] == kind)
                       and (not path_glob or fnmatch.fnmatchcase(m["path"], path_glob)) for m in meta])
        scores = np.where(ok, scores, -np.inf)
    n = min(config.VEC_CANDIDATES, len(scores))
    top = np.argsort(-scores, kind="stable")[:n]  # stable: equal scores keep the fixed (repo, path, line) row order
    return [{k: meta[i][k] for k in ("repo", "path", "start_line", "end_line", "symbol", "kind")} for i in top if np.isfinite(scores[i])]
