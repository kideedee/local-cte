"""Tool `index_status`: per-repo file / chunk counts, last scan time and indexing errors."""
from ... import config, store
from ...ingest import STATE
from ...retrieve import semantic
from ..mcp_app import mcp, tool_errors


@mcp.tool()
@tool_errors
def index_status() -> dict:
    """Per-repo file/chunk counts, last scan time and errors."""
    db = store.connect()
    try:
        out, emb = [], semantic.embedded(db)
        for r in config.load()["repos"]:
            n = r["name"]
            files, chunks = store.repo_stats(db, n)
            last = store.last_scan(db, n)
            out.append({"repo": n, "files": files, "chunks": chunks, "embedded": emb.get(n, 0),
                        "last_scan": last, "error": STATE["errors"].get(n)})
        sem = semantic.status(db)
    finally:
        db.close()
    return {"repos": out, "indexing": STATE["indexing"], "unparsed_files": [], "semantic": sem,
            **({"hint": "run `context-engine download-models`"} if sem == "unavailable" else {})}
