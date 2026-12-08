"""Line-window chunking (60 lines, 10 overlap) for files no other chunker handles."""
from ... import config
from .base import Chunk, split_lines


def chunk(text: str, kind: str) -> list[Chunk]:
    lines = split_lines(text)
    out, a = [], 0
    while True:
        b = min(a + config.WIN, len(lines))
        out.append(Chunk(a + 1, b, kind, None, "\n".join(lines[a:b])))
        if b >= len(lines):
            return out
        a = b - config.OVERLAP
