"""Tool `related`: callers / callees of a symbol, or server handlers / clients of an HTTP route."""
from typing import Annotated
from pydantic import Field
from mcp.server.mcpserver.exceptions import ToolError
from ... import config, store
from ...retrieve import related as graph
from ..mcp_app import mcp, tool_errors


@mcp.tool()
@tool_errors
def related(
    repo: Annotated[str, Field(description="Repo that owns the symbol, or the server of the route.")],
    symbol: Annotated[str | None, Field(description="Symbol name: `method`, `Class` or `Class.method`.")] = None,
    route: Annotated[str | None, Field(description="HTTP route, e.g. `POST /refunds/{id}` (method optional).")] = None,
) -> dict:
    """Code graph lookup. With `symbol`: {found, definitions, callers, callees, inherited_by, imported_by}; with `route`: {found, route, handlers, clients}
    (clients = string literals in any repo that normalise to the same path; client `method` is the verb of the call that receives the literal, e.g. `caller.getMono(...)` -> GET, or null when no verb call is found - a null-method client is returned for every method). Locations are {repo, path, line, symbol}. Unknown names give found=false."""
    known = [r["name"] for r in config.load()["repos"]]
    if repo not in known:
        raise ToolError(f"unknown repo: {repo}; known: {', '.join(known)}")
    if bool(symbol and symbol.strip()) == bool(route and route.strip()):
        raise ToolError("give exactly one of symbol or route")
    db = store.connect()
    try:
        return graph.symbol(db, repo, symbol.strip()) if symbol and symbol.strip() else graph.route(db, repo, route.strip())
    finally:
        db.close()
