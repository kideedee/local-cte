"""Path-based file metadata: language (from extension) and kind (code / doc / api) of a repo-relative path."""
import os, re
from .. import config


def file_meta(rel: str) -> tuple[str, str]:
    ext = os.path.splitext(rel)[1].lower()
    base = os.path.basename(rel).lower()
    kind = "api" if ext in {".yaml", ".yml", ".json"} and re.match(r"(openapi|swagger)", base) else "doc" if ext in config.DOC_EXT else "code"
    return config.LANGS.get(ext, ext.lstrip(".") or "text"), kind
