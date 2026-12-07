"""Text analysis shared by ingest and retrieve, so both sides produce the same tokens.

fold: strip diacritics (incl. đ) and lowercase. parts: split camelCase / snake_case into lowercase words.
idents: sub-words of every compound identifier in a text, stored in the FTS `idents` column."""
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
