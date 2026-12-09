# context-engine

A local code search engine for Claude Code. It indexes your git repositories (BM25 + local embeddings + a code graph)
and serves them over MCP on `127.0.0.1`, so Claude can answer "where is X handled" with a few ranked file/line hits
instead of reading whole directories. Everything runs on your machine; the only network use is `download-models`.

## Requirements

- Python 3.14, [uv](https://docs.astral.sh/uv/), git
- About 1 GB disk for the default model, 1.5 GB RAM for the daemon (measured; see `eval/results/phase8-gate.md`)

## Install

```
git clone <this repo> && cd context-engine
uv tool install .
context-engine download-models
```

`uv tool install .` copies the package into uv's tool directory (isolated venv, `context-engine` on your PATH; run
`uv tool update-shell` if it is not). After pulling changes run `uv tool install --reinstall .`. For development use
`uv tool install --editable .` instead: the tool then runs the source tree directly.

### What `download-models` fetches

| What | Size | Licence |
|---|---|---|
| `qwen3-embedding-0.6b` int8 ONNX (default embedding model; `onnx-community/Qwen3-Embedding-0.6B-ONNX`) | about 600 MB | Apache-2.0 (base model Qwen/Qwen3-Embedding-0.6B) |
| tree-sitter Java grammar (via `tree-sitter-language-pack`) | few MB | permissive |

Optional, not needed for good results (rerank is off by default, see Config): `context-engine download-models bge-reranker-v2-m3`
(cross-encoder, about 590 MB, Apache-2.0, adds about 9 s per query on CPU). Other embedding models exist for experiments
(`multilingual-e5-small|base`, `bge-m3`, MIT); `download-models all` fetches everything (about 5 GB). Run `download-models` again
after changing `model`.

Where models live (first match wins): env `CONTEXT_ENGINE_MODELS`, `models_dir` in config.toml (a relative path is taken relative to the config.toml folder), `./models` next to a
source checkout (the dev setup), otherwise `~/.context-engine/models`.

## Use

```
context-engine repo add /path/to/repo [--name NAME]   # must be a git working tree
context-engine repo list
context-engine repo remove NAME                       # also deletes its index rows
context-engine serve                                  # the daemon, foreground; Ctrl-C to stop
context-engine status                                 # files per repo, last scan, db size
context-engine reindex NAME | --all                   # force a full re-scan (waits up to 30 s for the index lock)
```

The daemon indexes all registered repos on start, then re-scans every 5 s (edits show up in search within seconds) and embeds
new chunks in the background. Search works before embedding finishes (lexical only, `semantic: "building"`). Vectors are cached
by content in `~/.context-engine/embed-cache.db`, so rebuilding the index does not re-embed unchanged chunks.

### Register with Claude Code

```
claude mcp add --transport http context-engine http://127.0.0.1:6700/mcp
```

(use the port from config.toml if you changed it). Tools:

- `search(query, keywords?, repos?, langs?, path_glob?, kind?, k=10)`: ranked chunks `{repo, path, start_line, end_line, symbol, kind, score, why, snippet}`,
  at most 3 per file, plus `status`. `query` is a natural-language English question; `keywords` are likely identifiers
  (`["refund", "RefundService"]`), which greatly improves recall; `kind` is `code` or `api` (HTTP route handlers); `k` is 1-50.
- `related(repo, symbol | route)`: code graph. For a `symbol` (`method`, `Class`, `Class.method`): definitions, callers, callees,
  inherited_by, imported_by. For a `route` (`POST /refunds/{id}`): server handlers and client call sites in any repo.
- `index_status()`: per-repo files, chunks, embedded count, last scan, errors, `semantic` state.

## Config

`~/.context-engine/config.toml` (the directory itself can be moved with env `CONTEXT_ENGINE_HOME`). `repo add/remove` rewrite the
file but keep the other keys.

| key | default | env override | meaning |
|---|---|---|---|
| `port` | `6700` | | daemon port (host is always 127.0.0.1) |
| `model` | `qwen3-embedding-0.6b` | `CONTEXT_ENGINE_MODEL` | embedding model; changing it re-embeds |
| `device` | `cpu` | | `cpu` or `cuda` (needs a CUDA onnxruntime build) |
| `rerank` | `false` | `CONTEXT_ENGINE_RERANK` (`1`) | cross-encoder rerank of the top 20; measured not worth its latency |
| `threads` | CPU count | `CONTEXT_ENGINE_THREADS` | onnxruntime threads for embedder and reranker |
| `models_dir` | see above | `CONTEXT_ENGINE_MODELS` | model directory |

Data lives in `~/.context-engine/`: `index.db`, `embed-cache.db`, `daemon.log`, `index.lock`.

## Scope

- Code only: Java, Python, JS/TS, Go, Kotlin, SQL, YAML/JSON/XML/properties and similar. Documents (md, txt, pdf, docx) are never indexed.
  Only Java is parsed with tree-sitter (symbols, call graph, routes); other languages get line-window chunks.
- English queries. Vietnamese words (any word with a Vietnamese-only letter) are dropped from indexed and embedded text.
- Files over 1 MiB, generated files and build/vendor directories are skipped. `.gitignore` is respected.

## Troubleshooting

- `port 6700 in use; set port in config.toml`: another daemon (or program) holds the port. Stop it or change `port`, then re-register with Claude Code.
- `index_status` says `semantic: "unavailable"`: model files are missing at the model directory. Run `context-engine download-models`
  (or fix `models_dir`). Search keeps working lexically in the meantime.
- `reindex`: "indexer is busy": the daemon is running its initial index and holds the index lock; retry in a minute. While the
  daemon runs you rarely need `reindex` at all.
- After upgrading, the index is rebuilt automatically when the schema version changed (first start is slower; embeddings come
  from the cache, so it stays cheap).
- HTTP `421 Misdirected Request` from `/mcp`: the MCP library rejects a `Host` header without a port (DNS-rebinding protection).
  Claude Code sends `127.0.0.1:6700`, so it is fine; when testing with curl use `http://127.0.0.1:6700/mcp`, not a name or a proxy.
- Daemon log: `~/.context-engine/daemon.log`. A tool error "internal error, see daemon.log" has a traceback there.
- Memory: the daemon holds about 1.3-1.5 GB (model) and peaks near 2 GB during a full cold embedding of about 1,900 chunks (measured on an M1 Pro). `threads` hardly changes memory; it trades speed for CPU load.

## Run as a login service (optional examples)

Nothing here is installed for you. Adjust the paths (`which context-engine`).

macOS, `~/Library/LaunchAgents/dev.context-engine.plist`, then `launchctl load ~/Library/LaunchAgents/dev.context-engine.plist`:

```xml
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
  <key>Label</key><string>dev.context-engine</string>
  <key>ProgramArguments</key><array><string>/Users/YOU/.local/bin/context-engine</string><string>serve</string></array>
  <key>RunAtLoad</key><true/>
  <key>KeepAlive</key><true/>
  <key>StandardErrorPath</key><string>/Users/YOU/.context-engine/launchd.err</string>
</dict></plist>
```

Linux, `~/.config/systemd/user/context-engine.service`, then `systemctl --user enable --now context-engine`:

```ini
[Unit]
Description=context-engine MCP daemon

[Service]
ExecStart=%h/.local/bin/context-engine serve
Restart=on-failure

[Install]
WantedBy=default.target
```

## Evaluation harness (`eval/`)

`eval/gold.jsonl` holds 41 reviewed English questions with hand-checked answer files over the Java corpus. `eval/run_engine.py`
queries a running daemon directly and `eval/score.py` reports Recall@5/10, MRR and latency:

```
uv run python eval/run_engine.py --url http://127.0.0.1:6700/mcp --corpus <corpus root> --out eval/results/x.jsonl
uv run python eval/score.py eval/results/x.jsonl --gold eval/gold.jsonl --corpus <corpus root>
```

`eval/gold-smartport.jsonl` (60 questions, 12 of them api) and `eval/routes-smartport.jsonl` (33 routes for `eval/run_routes.py`) cover
a second corpus, the SmartPort multi-module repo indexed as one repo named `smartport`; pass `--gold eval/gold-smartport.jsonl` /
`--routes eval/routes-smartport.jsonl` and the folder that contains `smartport/` as `--corpus`.

`eval/run_baseline.py` runs Claude itself (`claude -p`, Sonnet) with or without the MCP server (`--mcp`): quick = 10 queries x 1 run,
`--full` = all queries, Sonnet and Opus, 3 runs (costs money; only on request). Phase gates and results are in `eval/results/phase*-gate.md`.

## Development

`uv run pytest`; layout and conventions are in `CLAUDE.md`; the design is in `openspec/changes/local-context-engine/`.
