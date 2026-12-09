import asyncio
from context_engine.server import mcp


def test_tools_registered():
    names = {t.name for t in asyncio.run(mcp.list_tools())}
    assert {"search", "index_status", "related"} <= names, names
