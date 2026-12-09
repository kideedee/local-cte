"""File selection policy (design D5): which files of a repo get indexed.

git file list, minus built-in excludes and generated files, plus per-repo include/exclude overrides
from `.context-engine.toml`."""
import os
from .. import config, sources


def overrides(root: str) -> tuple[list, list]:
    cfg = sources.read_toml(os.path.join(root, ".context-engine.toml"))
    return cfg.get("include", []), cfg.get("exclude", [])


def read_if_indexable(root: str, rel: str, include, exclude) -> str | None:
    """Return file text, or None when D5 says skip. Documents (config.DOC_EXT) are never indexed: code only."""
    if rel.lower().endswith(tuple(config.DOC_EXT)):
        return None
    text = sources.read_text(os.path.join(root, rel), config.MAX_SIZE)
    if text is None:
        return None
    inc = sources.matches(rel, include)
    if sources.matches(rel, exclude) or (not inc and sources.matches(rel, config.BUILTIN_EXCLUDE)):
        return None
    if not inc and config.GENERATED.search("\n".join(text.split("\n", 5)[:5])):
        return None
    return text

