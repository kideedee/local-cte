"""Package retrieve: the query side, turning a query into ranked results.

One module per retriever (lexical now, semantic in phase 4), plus line localisation, and later rank
fusion, rerank and result assembly. Depends only on config, sources, text, embedding and store;
never imports ingest or server."""
from . import lexical
