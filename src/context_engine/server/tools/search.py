"""Tool `search`: validate the query and filters, run the hybrid (BM25 + vector) search, attach index status to the results.
`status.stale` lists the repos whose last scan failed (their rows may be out of date); empty when all are current."""
from typing import Annotated, Literal
from pydantic import Field
from mcp.server.mcpserver.exceptions import ToolError
from ... import config, store
from ...retrieve import assemble, fusion, semantic
from ...ingest import STATE
from ..mcp_app import mcp, tool_errors


@mcp.tool()
@tool_errors
def search(
    query: Annotated[str, Field(description="Natural-language question in English (Vietnamese words are not indexed).")] = "",
    keywords: Annotated[list[str] | None, Field(description="Likely English identifiers / terms that code would contain "
                        "(e.g. for 'where are refunds handled' pass ['refund', 'RefundService']). Greatly improves recall.")] = None,
    repos: list[str] | None = None,
    langs: list[str] | None = None,
    path_glob: str | None = None,
    kind: Literal["code", "api"] | None = None,
    k: int = 10,
) -> dict:
    """Search all indexed repos; returns ranked chunks {repo, path, start_line, end_line, symbol, kind, score, why, snippet}, grouped by file (<=3 chunks per file)."""
    known = {r["name"]: r["path"] for r in config.load()["repos"]}
    if not query.strip() and not any(x.strip() for x in keywords or []):
        raise ToolError("query and keywords are both empty: provide at least one")
    if not 1 <= k <= 50:
        raise ToolError(f"k must be between 1 and 50, got {k}")
    bad = [r for r in repos or [] if r not in known]
    if bad:
        raise ToolError(f"unknown repo: {', '.join(bad)}; known: {', '.join(known)}")
    if kind not in (None, "code", "api"):
        raise ToolError("kind must be one of code, api")
    if path_glob is not None and (not path_glob.strip() or path_glob.count("[") != path_glob.count("]")):
        raise ToolError(f"path_glob is not a valid glob: {path_glob}")
    db = store.connect()
    try:
        results = fusion.search(db, known, query, keywords, repos, langs, path_glob, kind, k)
        last, sem = store.last_scan_any(db), semantic.status(db)
    finally:
        db.close()
    status = {"indexing": STATE["indexing"], "stale": sorted(STATE["errors"]), "last_indexed_at": last, "semantic": sem}
    results, truncated = assemble.fit(results, status)
    return {"results": results, "truncated": truncated, "status": status}
