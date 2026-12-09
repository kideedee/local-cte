"""Text analysis shared by ingest and retrieve, so both sides produce the same tokens.

fold: strip diacritics (incl. đ) and lowercase. parts: split camelCase / snake_case into lowercase words.
idents: sub-words of every compound identifier in a text, stored in the FTS `idents` column.
drop_vi: remove words containing Vietnamese letters (comments / strings), so they are neither indexed nor embedded."""
import re
import unicodedata
from . import config


def fold(s: str) -> str:
    s = unicodedata.normalize("NFD", s.replace("đ", "d").replace("Đ", "D"))
    return "".join(c for c in s if unicodedata.category(c) != "Mn").lower()


def parts(word: str) -> list[str]:
    """getRefundById -> [get, refund, by, id]; refund_service -> [refund, service]"""
    return [p.lower() for p in config.IDENT_PARTS.findall(word)]


def idents(text: str) -> str:
    """Sub-words of every compound identifier in text, for the FTS `idents` column."""
    subs = set()
    for w in re.findall(r"[^\W\d_][\w]*", text):
        p = parts(w)
        if len(p) > 1:
            subs.update(p)
    return " ".join(subs)


def drop_vi(text: str) -> str:
    """'log.error("Lỗi xử lý", e)' -> 'log.error(" ", e)': only the Vietnamese words go, code around them stays."""
    # word by word: one regex `\w*[vi]\w*` backtracks quadratically on long words (base64, minified lines)
    return re.sub(r"\w+", lambda m: "" if config.VI_CHAR.search(m[0]) else m[0], text)


def route_norm(path: str) -> str:
    """Normal form of an HTTP path (design D11): scheme/host/query removed, lower-cased, `{id}` `{id:int}` `:id` `<id>` `${id}` `%s`
    and numeric segments -> `{}`, a leading placeholder without '/' (`${BASE}/x`) is a base URL and dropped, trailing '/' removed."""
    p = config.ROUTE_HOST.sub("", path.strip())
    p = re.split(r"[?#]", p, maxsplit=1)[0]
    segs = [s for s in p.split("/") if s]
    if segs and not p.startswith("/") and config.ROUTE_PARAM.match(segs[0]):
        segs = segs[1:]
    return "/" + "/".join("{}" if config.ROUTE_PARAM.match(s) else s.lower() for s in segs)
