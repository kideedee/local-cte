"""Package store: the SQLite database (all SQL lives here).

One DB (WAL) holds every repo. One file per table group, all functions re-exported here, so callers use
`store.connect()`, `store.fts_search(db, ...)`. Functions take a connection and never commit or close:
the caller owns the transaction."""
from .connection import connect, connect_cache
from .repos import delete_repo, set_scan_time, last_scan, last_scan_any, repo_stats
from .files import insert_file, file_count, repo_files, delete_file, touch_file
from .chunks import insert_chunks, fts_search, chunk_rows, chunk_sig
from .vectors import cached_keys, get_vectors, put_vectors, touch_vectors, prune_vectors, vector_count
from .graph import (insert_graph, symbol_chunks, symbols_named, edges_to, edges_from, route_rows, server_route_exprs, client_route_templates,
                    all_consts, set_route_path)
