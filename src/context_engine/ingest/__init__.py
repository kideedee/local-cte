"""Package ingest: the indexing side, turning repo files into store rows.

Decides which files to index (select), runs full re-indexing (pipeline) and keeps the shared indexing STATE.
Later: chunkers (chunk/), document extractors (extract/), incremental sync, embedding queue, code graph.
Depends only on config, sources, text and store; never imports retrieve or server."""
from .select import walk
from .pipeline import STATE, index_repo, index_all
