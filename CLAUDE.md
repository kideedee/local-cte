# Conventions

## Layout
```
src/context_engine/
  config.py     settings + all named constants
  cli.py        command line
  text.py       fold / parts / idents: text analysis shared by ingest and retrieve
  embedding.py  (phase 4, planned) local embedding model, shared by ingest and retrieve
  sources/      file, path and git I/O: files.py (read, stat, lock), git.py, paths.py (glob, language/kind)
  store/        SQLite: connection, schema, one file per table
  ingest/       sources -> rows: select.py, chunk/, sync.py; later extract/, embedding queue, graph
  retrieve/     query -> results: lexical.py, localise.py; later semantic, fusion, rerank, assemble
  server/       daemon + MCP tools
```
- Dependency direction: `server` -> `ingest` / `retrieve` -> `store` / `sources` / `text` / `embedding` -> `config`. `ingest` and `retrieve` never import each other; nothing below `server` imports `server`.
- One file per concept, not per function: split a file only when it passes ~200 lines or takes a second responsibility. Each package re-exports its public functions in `__init__.py`; callers use `from .. import store` / `store.fn(...)`.
- Create a module only when the phase that needs it starts; no docstring-only placeholder files. Planned modules are listed in the layout above and in `openspec/changes/local-context-engine/design.md`.

## Store
- `import sqlite3` and SQL strings only inside `store/`; `store/connection.py` opens the connection (WAL PRAGMAs) and ensures the schema.
- One file per table group: `repos.py` (per-repo rows, scan time, counts), `files.py`, `chunks.py` (chunks + FTS); later `vectors.py`, `graph.py`.
- store functions take a connection argument and never commit/close; the caller owns the transaction.
- Schema lives in `store/schema.py`; any schema change must bump `SCHEMA_VERSION` (derived data, rebuilt on mismatch).
- Check: `grep -rnE "execute|sqlite3" src --exclude-dir=store` must be empty.

## Sources
- File reads, stat, git calls, glob/path matching and path-based file metadata live in `sources/`. `sources/` holds no indexing policy and imports only `config`. Exceptions: `config.py` reads/writes `config.toml` and resolves repo paths; `HOME.mkdir` in `store/connection.py` / `server/daemon.py`.
- Check: `grep -rnE "open\(|os\.stat|subprocess|tomllib|os\.path\.(isfile|isdir|islink|getsize|splitext|basename)|\.stat\(\)|\.exists\(\)" src --exclude-dir=sources --exclude=config.py` must be empty.

## Text
- `text.py`: `fold` (strip diacritics + lowercase), `parts` (split camelCase/snake_case), `idents` (sub-words of compound identifiers for the FTS `idents` column). Ingest and retrieve must both use it, never reimplement. Imports only `config`.

## Config
- Settings and all named constants live in `config.py`; callers use `from . import config` / `config.X`. Exceptions: `store/schema.py` SCHEMA/SCHEMA_VERSION, `ingest/sync.py` STATE.
- Check: `grep -rnE "^_?[A-Z][A-Z_0-9]* *=" src --exclude=config.py` must only show `store/schema.py` and `ingest/sync.py`.

## Ingest
- All indexing logic lives in `ingest/`: file selection policy in `select.py`, chunkers in `chunk/` (shared `Chunk` type in `chunk/base.py`), indexing one file, incremental sync, full rebuild and `STATE` in `sync.py`; later document extractors in `extract/`. Raw file operations come from `sources/`.

## Retrieve
- Query side lives in `retrieve/`: one module per retriever (`lexical.py`, later `semantic.py`), plus `localise.py`; later `fusion.py`, `rerank.py`, `assemble.py`.

## Server
- `server/daemon.py`: port check, logging, uvicorn, HTTP app lifespan, starting the background indexer thread.
- `server/mcp_app.py` holds the `mcp` server object and `tool_errors`; `server/tools/` has one file per tool (`<name>.py`). A tool only validates input (raise `ToolError` with a clear message), calls other packages and shapes the response: no search/index logic and no SQL.
- `server/tools/__init__.py` must import every tool module (that is what registers it); import `server` to get `mcp`. `tests/server/test_tools_registered.py` guards this.
- Check: `grep -rnE "uvicorn|threading" src --exclude-dir=server` must be empty.

## Tests
- `src/` is source only: no selfchecks, tests or `__main__` blocks. Tests live in `tests/`, mirroring the package layout (`tests/sources/`, `tests/ingest/`, `tests/retrieve/`, `tests/server/`, `tests/test_text.py`, ...), run with `uv run pytest`.
- Check: `grep -rnE "selfcheck|__main__" src` must be empty.
