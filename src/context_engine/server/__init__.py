"""Package server: the interface layer Claude Code talks to.

The daemon (HTTP server running MCP over streamable HTTP + background indexer) and the MCP tools.
Importing this package registers every tool on `mcp`. The only package allowed to use uvicorn / threading."""
from .mcp_app import mcp
from . import tools  # noqa: F401  (registers tools)
from .daemon import serve
