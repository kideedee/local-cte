# Conventions

## Layout
```
src/context_engine/
  config.py     settings + all named constants
  cli.py        command line
  text.py       fold / parts / idents: text analysis shared by ingest and retrieve
  embedding.py  local embedding model (ONNX Runtime), shared by ingest and retrieve; only `download` uses the network
  sources/      file, path and git I/O: files.py (read, stat, lock), git.py, paths.py (glob, language/kind)
  store/        SQLite: connection, schema, one file per table
  ingest/       sources -> rows: select.py, chunk/, sync.py, embed.py (vector worker), graph.py (symbols, edges), routes.py (server routes, client paths, constants), resolve.py (paths built from constants). Code only: documents (`config.DOC_EXT`) are never indexed
  retrieve/     query -> results: lexical.py, semantic.py, symbol.py, localise.py, fusion.py, rerank.py (optional, off by default), assemble.py (dedupe + 16,000-char response budget), related.py (graph queries)
  server/       daemon + MCP tools
```
- Dependency direction: `server` -> `ingest` / `retrieve` -> `store` / `sources` / `text` / `embedding` -> `config`. `ingest` and `retrieve` never import each other; nothing below `server` imports `server`.
- One file per concept, not per function: split a file only when it passes ~200 lines or takes a second responsibility. Each package re-exports its public functions in `__init__.py`; callers use `from .. import store` / `store.fn(...)`.
- Create a module only when the phase that needs it starts; no docstring-only placeholder files. Planned modules are listed in the layout above and in `openspec/changes/local-context-engine/design.md`.

## Store
- `import sqlite3` and SQL strings only inside `store/`; `store/connection.py` opens the connection (WAL PRAGMAs) and ensures the schema.
- One file per table group: `repos.py` (per-repo rows, scan time, counts), `files.py`, `chunks.py` (chunks + FTS), `vectors.py` (embed-cache.db, a second database with its own `CACHE_VERSION`, opened by `connect_cache()`), `graph.py` (symbols, edges, routes, consts of a file; deleted with it).
- store functions take a connection argument and never commit/close; the caller owns the transaction.
- Schema lives in `store/schema.py`; any schema change must bump `SCHEMA_VERSION` (derived data, rebuilt on mismatch).
- Check: `grep -rnE "execute|sqlite3" src --exclude-dir=store` must be empty.

## Sources
- File reads, stat, git calls, glob/path matching and path-based file metadata live in `sources/`. `sources/` holds no indexing policy and imports only `config`. Exceptions: `config.py` reads/writes `config.toml` and resolves repo paths; `HOME.mkdir` in `store/connection.py` / `server/daemon.py`.
- Check: `grep -rnE "open\(|os\.stat|subprocess|tomllib|os\.path\.(isfile|isdir|islink|getsize|splitext|basename)|\.stat\(\)|\.exists\(\)" src --exclude-dir=sources --exclude=config.py` must be empty.

## Text
- `text.py`: `fold` (strip diacritics + lowercase), `parts` (split camelCase/snake_case), `idents` (sub-words of compound identifiers for the FTS `idents` column), `route_norm` (normal form of an HTTP path, used for server routes and client literals). Ingest and retrieve must both use it, never reimplement. Imports only `config`.

## Config
- Settings and all named constants live in `config.py`; callers use `from . import config` / `config.X`. Exceptions: `store/schema.py` SCHEMA/SCHEMA_VERSION, `ingest/sync.py` STATE.
- Check: `grep -rnE "^_?[A-Z][A-Z_0-9]* *=" src --exclude=config.py` must only show `store/schema.py` and `ingest/sync.py`.

## Ingest
- All indexing logic lives in `ingest/`: file selection policy in `select.py`, chunkers in `chunk/` (shared `Chunk` type in `chunk/base.py`), indexing one file, incremental sync, full rebuild and `STATE` in `sync.py`; graph rows run inside the file's transaction: symbols/edges from the tags query and imports in `graph.py`, JAX-RS and OpenAPI routes, client paths (literals and `+` templates) and string constants in `routes.py`; paths built from constants are completed by `resolve.resolve_routes` after each sync. Raw file operations come from `sources/`.

## Retrieve
- Query side lives in `retrieve/`: one module per retriever (`lexical.py`, `semantic.py`, `symbol.py`), plus `localise.py` and `fusion.py` (RRF + grouping by file + snippets; `fusion.search` is what the search tool calls), `rerank.py` (optional cross-encoder over the top fused chunks, behind config `rerank`, default off: it failed the phase-7 gate), `assemble.py` (drop chunks overlapping a better chunk of the same file; keep the response, measured as the pretty-printed JSON MCP sends, within `RESPONSE_CHARS`) and `related.py` (what the `related` tool calls: name resolution, route join).

## Server
- `server/daemon.py`: port check, logging, uvicorn, HTTP app lifespan, starting the background indexer and embedder threads (`ingest.poll_forever`, `ingest.embed_forever`).
- `server/mcp_app.py` holds the `mcp` server object and `tool_errors`; `server/tools/` has one file per tool (`<name>.py`). A tool only validates input (raise `ToolError` with a clear message), calls other packages and shapes the response: no search/index logic and no SQL.
- `server/tools/__init__.py` must import every tool module (that is what registers it); import `server` to get `mcp`. `tests/server/test_tools_registered.py` guards this.
- Check: `grep -rnE "uvicorn|threading\.Thread" src --exclude-dir=server` must be empty (locks guarding lazy model load / the vector matrix are allowed below `server`).

## Tests
- `src/` is source only: no selfchecks, tests or `__main__` blocks. Tests live in `tests/`, mirroring the package layout (`tests/sources/`, `tests/ingest/`, `tests/retrieve/`, `tests/server/`, `tests/test_text.py`, ...), run with `uv run pytest`.
- Check: `grep -rnE "selfcheck|__main__" src` must be empty.
