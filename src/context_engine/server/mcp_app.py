"""The MCP server object `mcp` and `tool_errors`, the wrapper that turns unexpected errors into a clean ToolError."""
import functools, logging
from mcp.server.mcpserver import MCPServer
from mcp.server.mcpserver.exceptions import ToolError

log = logging.getLogger("context_engine")
mcp = MCPServer("context-engine", instructions="Search registered code repos. Pass likely English identifiers in `keywords`.")


def tool_errors(fn):
    @functools.wraps(fn)
    def wrapper(*a, **kw):
        try:
            return fn(*a, **kw)
        except ToolError:
            raise
        except Exception:
            log.exception("tool %s failed", fn.__name__)
            raise ToolError("internal error, see daemon.log") from None
    return wrapper
