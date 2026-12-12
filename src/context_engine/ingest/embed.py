"""Embedding worker (design D9): fills the vector cache for every chunk whose key is missing, then keeps watching.

`embed_forever` runs in the server's embedder thread. A pass lists all chunks of index.db, queues only those whose
cache key (embedding.key(model, chunks.hash)) is absent, re-reads and re-chunks the owning files to get the text
(index.db stores none), embeds in batches and commits after each batch, so a restart resumes where it stopped and
an edit of one method embeds one chunk. A file that changed since indexing yields no matching hash: skipped until
the indexer catches up."""
import logging, os, time
from .. import config, embedding, sources, store
from .chunk import chunk_file
from .sync import STATE, chunk_hash, embed_text

log = logging.getLogger("context_engine")


def embed_pass(db, cache, emb) -> int:
    """One pass; returns the number of chunks embedded."""
    roots = {r["name"]: r["path"] for r in config.load()["repos"]}
    have = store.cached_keys(cache)
    want: dict = {}  # (repo, rel) -> {key, ...}
    for _, repo, rel, _, _, _, _, _, h in store.chunk_rows(db):
        k = embedding.key(emb.name, h)
        if k not in have:
            want.setdefault((repo, rel), set()).add(k)
    done, batch, t0 = 0, [], time.time()

    def flush():
        nonlocal done, batch
        if batch:
            vecs = embedding.to_int8(emb.embed([t for _, t in batch]))
            store.put_vectors(cache, [(k, v.tobytes()) for (k, _), v in zip(batch, vecs)])
            cache.commit()
            done += len(batch)
            batch = []

    for (repo, rel), keys in want.items():
        text = sources.read_text(os.path.join(roots.get(repo, ""), rel), config.MAX_SIZE)
        if text is None:
            continue
        lang, kind = sources.file_meta(rel)
        for c in chunk_file(rel, lang, kind, text):
            k = embedding.key(emb.name, chunk_hash(repo, rel, c.symbol, c.text))
            if k in keys:
                keys.discard(k)
                batch.append((k, embed_text(repo, rel, c.symbol, c.text)))
        if len(batch) >= config.EMBED_FLUSH:
            flush()
    flush()
    if done:
        log.info("embedded %d chunks with %s in %.1fs (%.1f chunks/s)", done, emb.name, time.time() - t0, done / (time.time() - t0))
    return done


def prune(db, cache, emb) -> int:
    """Drop cached vectors unused for CACHE_PRUNE_DAYS; the keys the index still needs are touched first, so a daemon that
    was off for longer than that keeps them. Returns how many were dropped."""
    if emb:
        store.touch_vectors(cache, [embedding.key(emb.name, r[8]) for r in store.chunk_rows(db)])
    n = store.prune_vectors(cache, config.CACHE_PRUNE_DAYS)
    cache.commit()
    return n


def embed_forever(interval: float = config.EMBED_POLL_SECONDS) -> None:
    cache, db = store.connect_cache(), store.connect()
    log.info("pruned %d unused vectors", prune(db, cache, embedding.get()))
    last_touch, last_sig = 0.0, None
    while True:
        try:
            emb = embedding.get()
            # wait for the first index pass: batches cut from a half-built index give other vectors (int8 batch quantisation)
            if emb and not STATE["indexing"]:
                # nothing to do while chunks and cache are unchanged: skip the full scan of both
                # (a chunk skipped because its file changed after indexing gets new ids once re-indexed)
                sig = (emb.name, store.chunk_sig(db), store.vector_count(cache))
                if sig != last_sig:
                    embed_pass(db, cache, emb)
                    last_sig = sig
                if time.time() - last_touch > config.TOUCH_SECONDS:
                    store.touch_vectors(cache, [embedding.key(emb.name, r[8]) for r in store.chunk_rows(db)]); cache.commit()
                    last_touch = time.time()
        except Exception:
            log.exception("embedding pass failed")
        time.sleep(interval)
