# context-engine

## 1. What it is

context-engine is a code search engine that runs on your own machine and plugs into Claude Code through MCP.

Without it, Claude finds code by listing folders and reading files, one tool call at a time. With it, Claude asks one question
("where are refunds created?") and gets back a few ranked files and line numbers.

How it works:

- It indexes your git repos and keeps the index fresh as you edit (re-scan every 5 seconds).
- It combines keyword search (BM25), search by meaning (a local embedding model), and a code graph (who calls what, which code
  serves or calls an HTTP route).
- It runs entirely locally. Your code never leaves the machine; only the one-time model download uses the network.

Scope: code only (Java, Python, JS/TS, Go, Kotlin, SQL, YAML, ...); documents are not indexed. The code graph is Java only.
Questions should be in English.

## 2. Results

Measured on a real 15-repo Java project (60 questions, each run 3 times per model), Claude Code with and without the engine.
Full details: [results/SUMMARY.md on the `eval` branch](https://github.com/kideedee/local-cte/blob/eval/results/SUMMARY.md).

| | Sonnet without | Sonnet with | Opus without | Opus with |
|---|---|---|---|---|
| Found the right file (R@10) | 0.897 | **0.939** | 0.944 | **0.978** |
| Tokens per question | 286k | **129k** | 373k | **181k** |
| Time per question (median) | 14.5 s | **5.8 s** | 20.9 s | **10.7 s** |
| Cost per question | $0.105 | **$0.086** | $0.267 | **$0.208** |

Change when the engine is added:

| | Sonnet | Opus |
|---|---|---|
| Found the right file (R@10) | **+4.7%** | **+3.6%** |
| Tokens per question | **−55%** | **−51%** |
| Time per question (median) | **−60%** | **−49%** |
| Cost per question | **−18%** | **−22%** |

In short: about **half the tokens**, about **2× faster**, about **20% cheaper**, and slightly more accurate.

The engine itself answers in about 0.2 s, and indexes about 1,500 files in 3 s on a laptop (Apple M1 Pro, CPU only).

## 3. Download and install

You need Python 3.14, [uv](https://docs.astral.sh/uv/) and git. The model takes about 600 MB of disk. The daemon uses about
1.5 GB of RAM.

```bash
git clone https://github.com/kideedee/local-cte.git && cd local-cte   # default branch: master
```

```bash
uv tool install .
```

```bash
context-engine download-models
```

Register the repos you want to search (each must be a git working tree), then start the daemon:

```bash
context-engine repo add /path/to/your/repo
```

```bash
context-engine serve
```

The first start indexes your repos in seconds. The embedding model then works in the background (about 15 minutes for 2,000
chunks); search already works with keywords meanwhile.

Other commands: `context-engine status`, `context-engine repo list`, `context-engine repo remove NAME`,
`context-engine reindex NAME | --all`.

To upgrade: stop the daemon, run `git pull` and `uv tool install --reinstall .`, then start `serve` again.

Settings live in `~/.context-engine/config.toml` (`port`, default 6700; `model`; `threads`). Logs are in
`~/.context-engine/daemon.log`.

## 4. Integration example

Connect it to Claude Code once:

```bash
claude mcp add --transport http context-engine http://127.0.0.1:6700/mcp
```

Then just ask Claude about your code as usual, for example:

> Where do we validate the refund amount before saving?

Claude calls the engine's `search` tool:

```json
{"query": "validate refund amount before saving", "keywords": ["refund", "amount", "validate"]}
```

and gets back ranked hits like:

```json
{"results": [{"repo": "payment", "path": "src/main/java/a/RefundService.java", "start_line": 42, "end_line": 77,
              "symbol": "RefundService.create", "score": 0.031, "snippet": "..."}],
 "status": {"semantic": "ready", "stale": []}}
```

The engine offers three tools:

| Tool | Use it for |
|---|---|
| `search` | Find code by a question or keywords; filter by repo, language, path or `kind: "api"` |
| `related` | Who calls a method, what it calls, who extends a class; or which handler serves `POST /refunds/{id}` and who calls it |
| `index_status` | Check files, chunks and errors per repo |

Tip: add a line to your project's `CLAUDE.md` such as "Use the context-engine `search` tool before reading folders to find
code", so Claude reaches for it first.

---

## 5. Branches

One branch per implementation; branches share no history and are never merged.

| Branch | Content | Clone |
|---|---|---|
| `master` (default) | This implementation | `git clone https://github.com/kideedee/local-cte.git` |
| `rust` | Rust implementation (work in progress) | `git clone -b rust https://github.com/kideedee/local-cte.git` |
| `eval` | Scoring scripts, gold sets and results, shared by all implementations | `git clone -b eval https://github.com/kideedee/local-cte.git` |

Only one implementation runs per machine (they share `~/.context-engine/`); switching rebuilds the index and the embedding cache.

Development: `uv run pytest`; conventions in [CLAUDE.md](CLAUDE.md).
