"""Repo-relative paths: glob matching (pattern -> regex, path vs pattern list) and path-based file metadata
(language from extension, kind code / doc / api)."""
import os, re
from .. import config


def glob_re(pat: str) -> re.Pattern:
    """Glob -> regex. No '/' in pattern: match basename at any depth; else anchored at repo root."""
    out, i = "", 0
    while i < len(pat):
        if pat.startswith("**/", i):
            out += "(?:.*/)?"; i += 3
        elif pat.startswith("**", i):
            out += ".*"; i += 2
        elif pat[i] == "*":
            out += "[^/]*"; i += 1
        elif pat[i] == "?":
            out += "[^/]"; i += 1
        else:
            out += re.escape(pat[i]); i += 1
    return re.compile(("^" if "/" in pat else "^(?:.*/)?") + out + "$")


def matches(rel: str, pats) -> bool:
    return any(glob_re(p).match(rel) for p in pats)


def file_meta(rel: str) -> tuple[str, str]:
    ext = os.path.splitext(rel)[1].lower()
    base = os.path.basename(rel).lower()
    kind = "api" if ext in {".yaml", ".yml", ".json"} and re.match(r"(openapi|swagger)", base) else "doc" if ext in config.DOC_EXT else "code"
    return config.LANGS.get(ext, ext.lstrip(".") or "text"), kind
