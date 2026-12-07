"""Line localisation: in a whole-file hit, find the 40-line window with the most query-token hits and its snippet."""
from .. import config, sources
from ..text import fold


def localise(path: str, toks: list[str]) -> tuple[int, int, str]:
    """40-line window with most distinct token hits (earliest on tie) + up to 3 hit lines."""
    text = sources.read_text(path)
    if text is None:
        return 1, 1, ""
    lines = text.split("\n")
    want = [t for t in toks if len(t) >= 3]
    hits = [{t for t in want if t in fold(l)} for l in lines]
    best, best_s, cnt, nl = (-1, -1), 1, {}, 0  # score = (distinct tokens, hit lines); earliest wins ties
    for i in range(len(lines)):  # window ending at line i
        nl += bool(hits[i])
        for t in hits[i]:
            cnt[t] = cnt.get(t, 0) + 1
        o = i - config.WINDOW
        if o >= 0:
            nl -= bool(hits[o])
            for t in hits[o]:
                cnt[t] -= 1
                if not cnt[t]:
                    del cnt[t]
        if (i >= config.WINDOW - 1 or i == len(lines) - 1) and (len(cnt), nl) > best:
            best, best_s = (len(cnt), nl), max(0, i - config.WINDOW + 1) + 1
    start = best_s
    end = min(len(lines), start + config.WINDOW - 1)
    top = sorted(range(start - 1, end), key=lambda i: (-len(hits[i]), i))[:3]
    snip = "\n".join(f"{i + 1}: {lines[i].strip()[:200]}" for i in sorted(top) if hits[i])
    return start, end, snip
