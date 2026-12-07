"""Glob matching on repo-relative paths: glob pattern -> regex, and match a path against a pattern list."""
import re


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
