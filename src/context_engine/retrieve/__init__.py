"""Package retrieve: the query side, turning a query into ranked results.

One module per retriever (lexical, semantic, symbol), line localisation and rank fusion (RRF + grouping by file); `related` answers graph questions (callers, callees, route handlers and clients); rerank (optional cross-encoder) and assemble (dedupe overlapping chunks, response budget). Depends only on config, sources, text, embedding and store;
never imports ingest or server."""
from . import lexical, semantic, symbol, fusion, related, rerank, assemble
