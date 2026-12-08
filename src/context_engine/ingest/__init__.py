"""Package ingest: the indexing side, turning repo files into store rows.

Decides which files to index (select), cuts files into chunks (chunk/), and keeps the index in line with the
working trees, rebuilds it and holds the shared indexing STATE (sync).
Depends only on config, sources, text and store; never imports retrieve or server."""
from .sync import STATE, sync_repo, sync_all, index_all, poll_forever
