"""Snippet of a chunk hit: up to 3 lines of the chunk that contain the most query tokens (else its first lines)."""
from .. import config, sources
from ..text import fold


def snippet(path: str, toks: list[str], a: int, b: int) -> str:
    """Lines a..b (1-based) of the file: the best `SNIPPET_LINES` lines with query-token hits, in file order."""
    text = sources.read_text(path)
    if text is None:
        return ""
    lines = text.split("\n")[a - 1:b]
    want = [t for t in toks if len(t) >= 3]
    hits = [sum(t in fold(l) for t in want) for l in lines]
    top = sorted((i for i in range(len(lines)) if hits[i]), key=lambda i: (-hits[i], i))[:config.SNIPPET_LINES]
    top = top or [i for i in range(len(lines)) if lines[i].strip()][:config.SNIPPET_LINES]  # vector-only hit: chunk head
    return "\n".join(f"{a + i}: {lines[i].strip()[:200]}" for i in sorted(top))
