"""Indexing pipeline: rebuild one repo or all registered repos into the store, and the shared STATE.

STATE (indexing flag + per-repo errors) is read by the MCP tools to report index status."""
import logging, os, re, time
from .. import config, sources, store
from ..text import parts, idents
from .select import walk
from .chunk import chunk_file

STATE = {"indexing": False, "errors": {}}  # errors: repo name -> message
log = logging.getLogger("context_engine")


def index_repo(db, name: str, root: str) -> int:
    """Rebuild one repo from sources. Raises RuntimeError (path not found / not git) before touching rows."""
    gen = walk(root)
    first = next(gen, None)  # walk() raises on bad repo before any delete
    store.delete_repo(db, name)
    n = 0
    now = time.strftime("%Y-%m-%dT%H:%M:%S")
    for rel, text in ([first] if first else []) + list(gen):
        lang, kind = sources.file_meta(rel)
        size, mtime = sources.file_stat(os.path.join(root, rel))
        pw = " ".join(rel.replace("/", " ").replace(".", " ").split() + [p for w in re.findall(r"[^\W\d_]\w*", rel) for p in parts(w)])
        fid = store.insert_file(db, name, rel, size, mtime, lang, kind, now)
        store.insert_chunks(db, fid, pw, [(c.start, c.end, c.kind, c.symbol, c.text, idents(f"{c.text} {c.symbol or ''}"))
                                          for c in chunk_file(rel, lang, kind, text)])
        n += 1
        if n % 200 == 0:
            db.commit()
    store.set_scan_time(db, name, now)
    db.commit()
    return n


def index_all(only: str | None = None) -> None:
    """Full (re)index of registered repos; used by the daemon on start and by `reindex`."""
    db = store.connect()
    STATE["indexing"] = True
    try:
        for r in config.load()["repos"]:
            if only and r["name"] != only:
                continue
            try:
                index_repo(db, r["name"], r["path"])
                STATE["errors"].pop(r["name"], None)
            except RuntimeError as e:  # keep existing rows, report in index_status
                STATE["errors"][r["name"]] = str(e)
            except Exception:
                log.exception("index failed: %s", r["name"])
                STATE["errors"][r["name"]] = "internal error, see daemon.log"
    finally:
        STATE["indexing"] = False
        db.close()
