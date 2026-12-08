"""Package retrieve: the query side, turning a query into ranked results.

One module per retriever (lexical, semantic), line localisation and rank fusion (RRF + grouping by file); later rerank. Depends only on config, sources, text, embedding and store;
never imports ingest or server."""
from . import lexical, semantic, fusion
