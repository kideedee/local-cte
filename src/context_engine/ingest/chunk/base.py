"""What every chunker returns: the `Chunk` tuple, and splitting text into lines the same way everywhere."""
from typing import NamedTuple


class Chunk(NamedTuple):
    start: int  # 1-based inclusive line range in the source file
    end: int
    kind: str  # code / doc / api
    symbol: str | None  # qualified name, heading path or `METHOD /path`
    text: str  # what gets indexed (the source lines, except for OpenAPI operations)


def split_lines(text: str) -> list[str]:
    lines = text.split("\n")
    return lines[:-1] if len(lines) > 1 and lines[-1] == "" else lines
