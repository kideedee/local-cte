"""Line-window chunking (60 lines, 10 overlap) for files no other chunker handles; also defines `Chunk`."""
from typing import NamedTuple
from ... import config


class Chunk(NamedTuple):
    start: int  # 1-based inclusive line range in the source file
    end: int
    kind: str  # code / doc / api
    symbol: str | None  # qualified name, heading path or `METHOD /path`
    text: str  # what gets indexed (the source lines, except for OpenAPI operations)


def split_lines(text: str) -> list[str]:
    lines = text.split("\n")
    return lines[:-1] if len(lines) > 1 and lines[-1] == "" else lines


def chunk(text: str, kind: str) -> list[Chunk]:
    lines = split_lines(text)
    out, a = [], 0
    while True:
        b = min(a + config.WIN, len(lines))
        out.append(Chunk(a + 1, b, kind, None, "\n".join(lines[a:b])))
        if b >= len(lines):
            return out
        a = b - config.OVERLAP
