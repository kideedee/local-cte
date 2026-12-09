"""Response assembly (design D10): drop chunks that overlap a better chunk of the same file, keep the serialized response within RESPONSE_CHARS."""
import json
from .. import config


def dedupe(chunks: list[dict]) -> list[dict]:
    """chunks best first; a chunk whose line range overlaps an already kept chunk of the same file is dropped."""
    kept: dict = {}
    out = []
    for c in chunks:
        k = kept.setdefault((c["repo"], c["path"]), [])
        if not any(c["start_line"] <= o["end_line"] and o["start_line"] <= c["end_line"] for o in k):
            k.append(c)
            out.append(c)
    return out


def fit(results: list[dict], status: dict) -> tuple[list[dict], bool]:
    """Drop results from the tail until the whole response ({results, status, truncated}) is <= RESPONSE_CHARS. Returns (results, truncated).
    Measured as MCP sends it to the client: pretty-printed JSON, 2-space indent, non-ASCII kept."""
    out = list(results)
    size = lambda rs: len(json.dumps({"results": rs, "status": status, "truncated": True}, indent=2, ensure_ascii=False))
    while out and size(out) > config.RESPONSE_CHARS:
        out.pop()
    return out, len(out) < len(results)
