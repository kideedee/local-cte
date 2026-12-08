"""Package ingest.chunk (design D7): split a file into chunks, choosing the chunker by language.

tree-sitter for code (code.py), headings for markdown, one chunk per operation for OpenAPI, 60/10 line windows
otherwise (fallback.py, also when a specific chunker declines the file)."""
from ... import config
from . import code, markdown, openapi, fallback
from .base import Chunk
from .code import prefetch as prefetch_grammars


def chunk_file(rel: str, lang: str, kind: str, text: str) -> list[Chunk]:
    """Chunks of one file; never empty (an empty file yields one empty chunk so its path stays searchable)."""
    out = None
    if lang in config.TS_LANGS:
        out = code.chunk(text, config.TS_LANGS[lang], kind)
    elif lang == "markdown":
        out = markdown.chunk(text, kind)
    elif lang in ("yaml", "json"):
        out = openapi.chunk(rel, text, lang)
    return out or fallback.chunk(text, kind)
