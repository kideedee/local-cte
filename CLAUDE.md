# Conventions

Rust port of the Python engine (branch `master` of the same repository); behaviour is the Python engine's, see the workspace's `openspec/changes/rust-port/`.

## Layout
```
src/main.rs            calls cli::main
src/lib.rs
src/{config,cli,text,embedding}.rs
src/sources/{mod,files,git,paths,download}.rs  file, path, git and network I/O
src/store/{mod,connection,schema,repos,files,chunks,vectors,graph}.rs
src/ingest/{mod,select,sync,embed,graph,routes,resolve}.rs + src/ingest/chunk/{mod,base,code,fallback,openapi}.rs
src/retrieve/{mod,lexical,semantic,symbol,localise,fusion,assemble,related}.rs
src/server/{mod,daemon,mcp_app}.rs + src/server/tools/{mod,search,related,index_status}.rs
tests/                 integration tests mirroring the Python tests/ tree; tests/fixtures/ holds Python-generated golden data
```
- Dependency direction: `server` -> `ingest` / `retrieve` -> `store` / `sources` / `text` / `embedding` -> `config`. `ingest` and `retrieve` never use each other; nothing below `server` uses `server`.
- One module per concept; create a module only when the group that needs it starts. Unit tests in `#[cfg(test)]` modules, integration tests in `tests/`, same test names as the Python tests.
- `anyhow::Result` with context everywhere; no `unwrap()`/`expect()` on I/O, DB or model paths outside tests (a poisoned mutex and compile-time constant regexes are the only `expect`s).

## Store
- SQL and `rusqlite` only inside `store/`; `store/connection.rs` opens the connection (WAL PRAGMAs) and ensures the schema. Functions take a `&Connection` and never commit; the caller owns the transaction.
- Outside `store/` the connection type is `store::Connection`; `store::begin` / `commit` / `rollback` are the only transaction calls (BEGIN IMMEDIATE, no-ops when nothing is open).
- Schema in `store/schema.rs`; any schema change bumps `SCHEMA_VERSION` (`"rust-1"`, derived data, rebuilt on mismatch). `embed-cache.db` uses `PRAGMA user_version = 1001`.
- Check: `grep -rnE "rusqlite|execute\(|prepare\(" src --exclude-dir=store` must be empty.

## Sources
- File reads, stat, git calls, glob/path matching and path-based file metadata live in `sources/`; it holds no indexing policy and uses only `config`. Exceptions: `config.rs` reads/writes `config.toml` and resolves repo paths; `store/connection.rs` and `server/daemon.rs` create `HOME`.
- Check: `grep -rnE "std::fs|File::|Command::new|read_to_string" src --exclude-dir=sources --exclude=config.rs --exclude=connection.rs --exclude=daemon.rs` must be empty.

## Text
- `text.rs`: `fold`, `parts`, `idents`, `drop_vi`, `route_norm`; ingest and retrieve both use it, never reimplement. Outputs equal Python's (`tests/fixtures/text.json`).

## Config
- Settings, paths and all named constants live in `config.rs`; the home dir comes from `CONTEXT_ENGINE_HOME` read at call time. Functions with a `_with` / `_at` suffix take the paths and environment explicitly so tests never touch the process environment or the real `~/.context-engine`. Model dir: `CONTEXT_ENGINE_MODELS` > `config.toml` `models_dir` > `HOME/models` (no dev-checkout lookup).
- The MCP contract strings (server name, instructions, tool descriptions) and CLI messages shared with tests live in `config.rs` too.
- Exceptions: `store/schema.rs` SCHEMA/SCHEMA_VERSION/CACHE_VERSION, `ingest/sync.rs` STATE and SYNCER (shared indexing state and the indexer thread's caches), `embedding.rs` ENV and LOADED (the one ONNX Runtime environment and the loaded model), `retrieve/semantic.rs` SEMANTIC (the vector matrix).
- Check: `grep -rnE "^\s*(pub(\(crate\))? )?(const|static) [A-Z]" src --exclude=config.rs` must only show `store/schema.rs`, `ingest/sync.rs`, `embedding.rs` and `retrieve/semantic.rs`.

## Ingest / Retrieve / Server
- Same split as Python: ingest = sources -> rows (select, chunk, sync, embed worker, graph, routes, resolve); retrieve = query -> results (lexical, semantic, symbol, localise, fusion, assemble, related); server = daemon + MCP tools (a tool validates input, calls other modules, shapes the response; no search logic, no SQL).
- Runtime (tokio, axum, rmcp, threads) only in `server/`. Locks guarding the lazy model load and the vector matrix are allowed below it.
- Check: `grep -rnE "tokio|axum|rmcp|std::thread::spawn" src --exclude-dir=server` must be empty (`main.rs` excepted for the runtime builder if needed).

- Logging uses the `log` facade (`log::warn!` etc.); `server/daemon.rs` installs the logger that writes `daemon.log`. Library modules never print.
- `ingest::sync::Syncer` holds the skip / rule caches Python keeps in module globals, plus the two replaceable steps (`read`, `index`) tests hook; tests build their own `Syncer` and `State`, the daemon uses the `sync_repo` / `sync_all` wrappers on the shared ones.

## CLI / Server tests
- `cli::Ctx` carries config / db / lock paths and the lock wait, so CLI tests never touch the process environment; `server/tools/*::run` take the connection, repos and `State` explicitly. `tests/server_http.rs` starts the real binary on a free port with a temp `CONTEXT_ENGINE_HOME`.

## Fixtures
- `tests/fixtures/gen_fixtures.py` runs the Python implementation and writes the golden files: `uv run --project <python clone> python tests/fixtures/gen_fixtures.py --python-src <python clone>/src`. Rust tests compare against them.

## Gate (every task)
`cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test`, and the four greps above.

## Embedding
- All `ort` calls live in `embedding.rs`; sessions are CPU-only (`AutoDevicePolicy::PreferCPU`: the default policy picks CoreML on macOS, which rejects the empty KV inputs and drifts from Python). The model is `embedding::Embed`; ingest and retrieve take `&dyn Embed` / `&dyn Vectors`, so tests plug in fakes and never load a model.
- Anything that reads the real home's cache or model (`semantic::Daemon`, `embedding::get`) is reached only from the daemon's tool calls and embedder thread; in-process tests use `Off` or `Semantic::at(<temp cache>)` (`connect_cache` wipes a cache with another `user_version`).
- `download-models` skips files that already exist (they only get their final name once complete); delete a file to fetch it again.
