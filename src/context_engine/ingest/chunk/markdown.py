"""Markdown chunking at H1-H3 headings; the chunk symbol is the heading path ("Payments > Refunds").
Sections over 150 lines are split at blank-line paragraph boundaries."""
from ... import config
from .fallback import Chunk, split_lines


def _split(a: int, b: int, lines: list) -> list[tuple[int, int]]:
    """Cut rows a..b into pieces of <= CHUNK_MAX lines, preferring the last blank line."""
    out = []
    while b - a + 1 > config.CHUNK_MAX:
        lim = a + config.CHUNK_MAX
        cut = next((i for i in range(lim, a, -1) if not lines[i - 1].strip()), lim)
        out.append((a, cut - 1)); a = cut
    return out + [(a, b)]


def chunk(text: str, kind: str) -> list[Chunk]:
    lines = split_lines(text)
    secs, path, start, fence = [], [], 0, False  # secs: (first_row, last_row, heading path)
    hp = ""
    for i, l in enumerate(lines):
        if l.lstrip().startswith(("```", "~~~")):
            fence = not fence
        m = None if fence else config.MD_HEADING.match(l)
        if m:
            secs.append((start, i - 1, hp))
            lvl = len(m.group(1))
            path = path[:lvl - 1] + [""] * (lvl - 1 - len(path[:lvl - 1])) + [m.group(2)]
            hp, start = " > ".join(p for p in path if p), i
    secs.append((start, len(lines) - 1, hp))
    out = []
    for a, b, h in secs:
        body = [l for l in lines[a:b + 1] if l.strip() and not config.MD_HEADING.match(l)]
        if not body:  # empty section / heading only: nothing to find
            continue
        for x, y in _split(a, b, lines):
            out.append(Chunk(x + 1, y + 1, kind, h or None, "\n".join(lines[x:y + 1])))
    return out
