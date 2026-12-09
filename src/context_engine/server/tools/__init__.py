"""Package server.tools: the MCP tools, one module per tool.

Importing a module registers its tool on `mcp`, so this file must import every tool module.
A tool only validates input, calls ingest / retrieve / store and shapes the response."""
from . import search, index_status, related  # noqa: F401
