# context-engine (Rust)

Rust implementation of context-engine: a local code-search engine for AI coding assistants (BM25 + embeddings + code graph, served over MCP). Same CLI, same MCP tools (`search`, `related`, `index_status`), same config, same home dir and same port as the Python implementation on branch `master`.

## Install

You need Rust >= 1.92 and git. The build needs network access (crates, and the ONNX Runtime binary that `ort` downloads); the built program runs offline.

```bash
git clone -b rust https://github.com/kideedee/local-cte.git context-engine-rust && cd context-engine-rust
cargo install --path .
```

Download the embedding model (about 600 MB, default `qwen3-embedding-0.6b`) into `~/.context-engine/models/`:

```bash
context-engine download-models
```

Register repos (each must be a git working tree) and start the daemon:

```bash
context-engine repo add /path/to/your/repo
context-engine serve
```

Other commands: `context-engine status`, `context-engine repo list`, `context-engine repo remove NAME`, `context-engine reindex NAME | --all`.

Settings live in `~/.context-engine/config.toml` (`port`, default 6700; `model`; `threads`; `models_dir`). Logs are in `~/.context-engine/daemon.log`.

## MCP client

```bash
claude mcp add --transport http context-engine http://127.0.0.1:6700/mcp
```

## Shared home with the Python implementation

Both implementations use `~/.context-engine/` (config, models, `index.db`, `embed-cache.db`) and the command name `context-engine`; run only one of them per machine. Each writes its own version marker, so the first start after switching implementation rebuilds the index and empties the embedding cache. The embedding pass then takes as long as a first run. Config and models are shared and untouched.

## Development

`cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test`; conventions in [CLAUDE.md](CLAUDE.md). The other implementations and the scoring scripts live on branches `master` and `eval`.
