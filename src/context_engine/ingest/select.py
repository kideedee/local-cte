"""File selection policy (design D5): which files of a repo get indexed.

git file list, minus built-in excludes and generated files, plus per-repo include/exclude overrides
from `.context-engine.toml`; yields (path, text) for every indexable file."""
import os
from .. import config, sources


def overrides(root: str) -> tuple[list, list]:
    cfg = sources.read_toml(os.path.join(root, ".context-engine.toml"))
    return cfg.get("include", []), cfg.get("exclude", [])


def read_if_indexable(root: str, rel: str, include, exclude) -> str | None:
    """Return file text, or None when D5 says skip."""
    text = sources.read_text(os.path.join(root, rel), config.MAX_SIZE)
    if text is None:
        return None
    inc = sources.matches(rel, include)
    if sources.matches(rel, exclude) or (not inc and sources.matches(rel, config.BUILTIN_EXCLUDE)):
        return None
    if not inc and config.GENERATED.search("\n".join(text.split("\n", 5)[:5])):
        return None
    return text


def walk(root: str):
    """Yield (rel, text) for indexable sources. Raises RuntimeError if root is not a git working tree."""
    rels = sources.list_files(root)
    include, exclude = overrides(root)
    for rel in rels:
        text = read_if_indexable(root, rel, include, exclude)
        if text is not None:
            yield rel, text
