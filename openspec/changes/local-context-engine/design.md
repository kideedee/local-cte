## Context

- Repo state: `uv` skeleton, Python 3.14.3 (`requires-python >=3.14`), no dependencies, no tests.
- Corpus: many microservice repos, >1M lines total, mixed languages; plus config files and OpenAPI. Code only: documents (md, txt, docx, pdf, ...) are not indexed (scope decision 2026-12-09). Queries in English; Vietnamese words in code (comments, strings) are dropped at indexing (scope decision 2026-12-09).
- Target machines: (A) CPU only, ≥32 GB RAM — primary; (B) CPU + 16 GB GPU — same code, different ONNX execution provider.
- Runtime must not call external APIs. Models are downloaded once at install.
- Licences allowed: MIT / Apache-2.0 / BSD. Non-commercial (NC) and custom-terms model licences are excluded.
- Verified locally: SQLite 3.50.4 in the uv Python 3.14 build has FTS5; `unicode61 remove_diacritics 2` works; `enable_load_extension` exists. `mcp` 2.3.0 installs and imports on 3.14 (`MCPServer`, `streamable_http_app()`); no end-to-end request tested yet.
- Reference: vibervn-context-engine (HTTP daemon on 6699, per-project worker, per-repo SurrealDB, Voyage embeddings, non-commercial licence) — design reference only, no code reuse.

Convention used below: **[F]** fact verified, **[A]** assumption to be measured.

## Goals / Non-Goals

**Goals:**
- Return ranked `{repo, path, start_line, end_line, kind, score, why[], snippet}` for natural-language queries across all registered repos.
- Fill the gaps grep cannot: natural-language queries, unknown keywords, cross-service relations, binary docs.
- Run within machine A: query p95 ≤ 1.5 s, daemon RSS ≤ 4 GB.
- Every layer justified by gold-set measurement against the previous phase.

**Non-Goals:**
- Replacing Claude Code's grep/read tools; the engine returns locations, the agent reads files itself.
- SCIP/LSP-precise cross references (name-matching + routes only).
- Local LLM for query rewriting (translation is delegated to the calling agent via `keywords`).
- OCR of scanned PDFs, Docling, file-watcher libraries, ANN indexes, external vector DBs.
- Multi-user / remote serving; authentication (daemon binds 127.0.0.1 only).
- ruff/pyright (user decision). A pytest suite exists since phase 7 (`tests/`, `uv run pytest`) next to the gold-set metrics.

## Decisions

### D1. Language: Python 3.14
Heavy work runs in native libraries (SQLite, tree-sitter, onnxruntime, numpy). Alternatives: Rust (single binary, but ONNX/tree-sitter integration costs more effort), Go (would allow Zoekt reuse but weak ML ecosystem).

### D2. Process model: long-lived daemon, MCP over streamable HTTP
One process per machine serves all Claude Code sessions, loads models once, and is the single writer to the index. Built with `mcp` 2.x: `MCPServer` + `streamable_http_app(json_response=True)` mounted in a Starlette app whose lifespan enters `mcp.session_manager.run()` and starts the indexer thread [F: mcp migration docs]. Default bind `127.0.0.1:6700` (6699 is vibervn's default), path `/mcp`. Alternative stdio-per-session rejected: N processes, N model loads, concurrent writers.

### D3. Store: one SQLite database with a `repo` column
`~/.context-engine/index.db`, WAL mode. Cross-service queries need one ranking space; BM25 scores from separate FTS indexes are not comparable, and `ATTACH` is capped (10 default, 125 max). Re-indexing one repo = `DELETE ... WHERE repo = ?`. Alternative per-repo DB (vibervn style) rejected for those reasons.

Schema (grows per phase; columns added only in the phase that needs them):
```
files(id PK, repo, path, size, mtime_ns, sha1, lang, kind, indexed_at, UNIQUE(repo,path))
chunks(id PK, file_id FK, start_line, end_line, kind, symbol, hash)   -- hash = sha1(repo/path + symbol + text), phase 3; vectors live in embed-cache.db (D9)
chunks_fts  FTS5(path, body, idents, tokenize='unicode61 remove_diacritics 2')   -- regular (stores text), rowid = chunks.id;
            -- not contentless: contentless_delete never decrements the BM25 row/token totals, so scores drifted with every edit/reindex
symbols(id PK, file_id, name, lname, qual, kind, start_line, end_line)  -- phase 5; repo via files
edges(file_id, kind, src, dst, hint, line)                               -- phase 5: import|call|inherit; dst = target name, hint = receiver
routes(id PK, file_id, role, method, base, expr, path, norm, symbol, line) -- phase 5: server|client; expr completed by resolve_routes
consts(file_id, name, expr)                                              -- string constants used to complete route paths
meta(key PK, value)                                                      -- schema_version, scan:<repo>
-- registered repos live in config.toml (D4), not in the database
```

### D4. Repo registry: config file
`~/.context-engine/config.toml` (read with stdlib `tomllib`):
```toml
port = 6700
[[repos]]
name = "payment-svc"
path = "/abs/path/payment-svc"
```
CLI `context-engine repo add <path> [--name]` appends to it. Repo name defaults to the directory name; duplicate names are rejected.

### D5. File selection (junk filter)
1. Candidate list from `git ls-files -co --exclude-standard` (respects .gitignore; includes untracked non-ignored). Non-git directory → error for that repo, reported in `index_status`.
2. Skip size > 1 MiB; skip binary (NUL byte in first 8 KiB).
3. Built-in exclude globs: `**/node_modules/**`, `**/vendor/**`, `**/dist/**`, `**/build/**`, `**/target/**`, `**/.venv/**`, `**/__pycache__/**`, `*.min.js`, `*.min.css`, `*.map`, `*.lock`, `package-lock.json`, `yarn.lock`, `pnpm-lock.yaml`, `go.sum`, `poetry.lock`, `uv.lock`, `Cargo.lock`, `*.pb.go`, `*_pb2.py`, `*.g.dart`, `*.generated.*`, `*.snap`, `*.svg`, `*.ipynb`.
4. Generated header: first 5 lines match `(?i)(code generated|do not edit|@generated|auto-generated)` → skip.
5. Per-repo override `.context-engine.toml` at repo root: `exclude = [globs]`, `include = [globs]` (include wins over built-in excludes, not over size/binary).

### D6. Lexical layer: FTS5 BM25
- Columns: `path` (path segments), `body` (raw text), `idents` (identifier sub-words: `getRefundById` → `get refund by id`, `refund_service` → `refund service`, lower-cased). BM25 weights path 2.0, body 1.0, idents 0.5 (tunable in phase 7).
- Query: tokens from `query` + `keywords`, each identifier also split; each token quoted (FTS5 syntax-safe), OR-joined. Diacritics folded by the tokenizer both sides.
- Phase 1 unit = whole file (user decision). Line localisation: scan the file's lines, choose the 40-line window with the most distinct query-token hits (ties → earliest); return that range and the top-hit lines as snippet (≤3 lines, ≤200 chars each).

### D7. Chunking (phase 2)
- tree-sitter via `tree-sitter-language-pack`; language from extension map.
- cAST-style: walk top-level nodes; a function/method/class node ≤ 150 lines is one chunk; larger nodes are split recursively by child nodes; adjacent small siblings (incl. imports/comments) merged until 150 lines. Each chunk records `symbol` (qualified name when available).
- No grammar / parse error ratio > 30 % → fallback 60-line windows with 10-line overlap.
- OpenAPI (yaml/json with top-level `openapi` or `swagger` key): one chunk per `path+method` (summary, description, params, schemas referenced by name); line range of the operation in source.

### D8. Incremental updates (phase 3)
- Poll every 5 s: `git ls-files` per repo + `os.stat` (size, mtime_ns). Changed stat → read + sha1; unchanged sha1 → update stat only. New/changed/deleted files processed one per transaction (delete old chunks/fts/symbols/routes, insert new).
- Stat is taken before the file is read, so a write racing the read leaves a newer stat on disk and the next poll re-indexes it (git's racy-clean rule).
- Per-repo include/exclude (`.context-engine.toml`) are compared with the previous pass; on change (and once per daemon start) every file is re-checked, ignoring the stat shortcut. `reindex` is the same sync with the repo's rows dropped first (one code path), in one transaction: readers keep seeing the old rows until it commits, and a failed rebuild rolls back.
- Embedding is a separate worker thread: chunks whose cache key (D9) has no vector in embed-cache.db are embedded in batches; there is no queue column. BM25 is usable immediately.
- Crash safety: WAL + per-file transactions (incremental sync); after a crash the worker finds the missing vectors again by key; a file whose transaction did not commit is simply re-detected.
- Single writer lock: `~/.context-engine/index.lock`, `fcntl.flock`. The daemon takes it non-blocking for each sync pass only (held → skip the pass, retry next interval); `reindex` waits up to 30 s, then exits non-zero ("indexer is busy"). The OS releases it when the holder dies, SIGKILL included. Prior art: Continue's IndexLock, claude-context's cross-process sync lock.
- [A] stat-polling ~10–50k files every 5 s costs < 200 ms CPU; measured in phase 3, fallback interval 15 s.

### D9. Semantic layer (phase 4)
- Runtime: onnxruntime (CPU EP default; CUDA EP when `device = "cuda"` and onnxruntime-gpu installed). fastembed used where it ships the model.
- Candidates (all MIT/Apache) [F: HF model cards]: multilingual-e5-small (118M, ONNX int8 available), multilingual-e5-base (278M, ONNX int8 available), bge-m3 (567M, ONNX fp32), Qwen3-Embedding-0.6B (596M, fastembed quantized). Excluded: AITeamVN/Vietnamese_Embedding (Vietnamese out of scope since 2026-12-09), jina-code-embeddings (CC-BY-NC), embeddinggemma (Gemma terms).
- Bake-off on machine A: index throughput (chunks/s), full-corpus index time, query latency, gold-set Recall@10/MRR by kind subset (code/api). Winner = best Recall@10 among models whose full-corpus index time ≤ 4 h; ties → smaller model.
- Vectors: int8-quantised, kept in a content-addressed cache, separate file `~/.context-engine/embed-cache.db`, table `vectors(hash TEXT PRIMARY KEY, vec BLOB, last_used TEXT)`, key = sha1(model_id + embed text) (chunks.hash is the sha1 of the embed text; phase 4 prefixes model_id). The cache survives index.db schema rebuilds and reindex. On file change: re-chunk, reuse vectors whose hash exists, queue only new hashes; prune entries with last_used > 30 days old at daemon start. A rename re-embeds because the path is part of the embed text (accepted). Same idea as Cursor / Continue content-hash caching. Vectors are loaded into one numpy matrix, kept as float32 on purpose (one BLAS matmul per query; int8 @ float32 would upcast the whole matrix every query), rebuilt when chunks or cache change; brute-force dot product. RAM ≈ chunks × dims × 4 B: 10k chunks × 1024 ≈ 41 MB, 100k ≈ 410 MB, about 2× during a rebuild.
- Text embedded = `repo/path` + `symbol` + chunk text, truncated to the model's max tokens.

### D10. Fusion and ranking (phases 4, 7)
- RRF (k = 60) over lists: BM25 top-100, vector top-100, symbol exact/prefix matches top-50 (phase 5). Group by file: a file's best chunk represents it; max 3 chunks per file in output.
- Rerank (bge-reranker-v2-m3 int8) over top-20 fused chunks was measured in phase 7 (MRR 0.742 → 0.740, p95 8.8 s), failed the gate (≥ +3 MRR, p95 ≤ 3 s) and was removed from the code on 2026-12-10.
- `path_glob` has SQLite GLOB semantics in every layer (`*` crosses `/`, case-sensitive); the vector filter uses `fnmatch.fnmatchcase`, which matches it.
- Output budget: `k` results (default 10, max 50); snippet ≤ 3 lines; whole response ≤ 16,000 characters (results dropped from the tail to fit).

### D11. Code graph (phase 5)
- Definitions/references via tree-sitter tags queries (`tags.scm`) per language; edges by name match, same-file > same-repo > cross-repo preference; import edges from import statements resolved to repo files where possible.
- Routes: OpenAPI operations; framework decorators/annotations for the frameworks actually found in the corpus (inventory produced in phase 0, task 0.2). Client side: string literals containing `/` that normalise to a known route.
- Normalisation: lower-case, strip scheme/host/query, collapse `{id}`, `:id`, `<id>`, `{id:int}` and numeric segments to `{}`, strip trailing `/`.
- `related` answers: callers/callees of a symbol; server + clients of a route.
- Known limit of name resolution: a capitalised receiver hint is a class (static call `Tuple.from(x)`); when no indexed class matches it the edge resolves to nothing (2026-12-10; before, it fell back to same file/repo and gave false callers for common names like `from`, `execute`). Since schema 10 (2026-12-11) a variable hint is replaced at ingest by its declared type from the same file (field, parameter, local, catch, for, resource: `Map<K,V> m; m.put()` -> `Map`), so it follows the same rule; one map per file, so a name declared with two types, `var`, or a lambda parameter keeps the variable name and still falls back to file/repo (smartport: lower-case hints 11,657 -> 3,079 of 14,909).
- Client paths (2026-12-09, smartport test set): besides whole literals, `+` concatenations are stored as templates of literal / name / unknown parts and completed by `resolve_routes` with constants from any file (class and interface constants); a leading unknown part is the base URL and is dropped, a later one becomes `{}`; `X.replace(...)`-style calls keep X's path. Client method lookup for a local variable is limited to its own method (fields: whole file); `getUni`/`postUni` (Mutiny) count as verb calls.
- Implementation notes (phase 5): edges are stored by target name (+ receiver hint) and resolved at query time (receiver class > same file > same repo > other repos); `http` edges are not stored, `related` joins client and server routes on the normalised path, so they are always current whatever indexing order. Server route paths written with constants (`@Path(ClusterUri.ROOT)`) are kept as expressions and resolved after each sync (`ingest.graph.resolve_routes`). Client method (Java): the verb of the call that receives the literal, directly or via the field / local variable it initialises in the same file (`HttpMethod.X` argument, else a verb+suffix name such as `getMono`/`postAbs`; bare `get`/`put` are not verbs, they are Map methods); one client row per distinct verb; no verb call found (e.g. the path is passed on through another variable or class) -> unknown, matches every method. `related` with a method returns clients of that method or unknown. Literals in `static final` fields and in `@Path` are not client candidates. The symbol list in fusion takes identifier-shaped query words and keywords only (plain words matched classes like `File` and lowered MRR).

### D12. (number unused)

### D13. Error contract (MCP)
- Invalid input (empty `query` and empty `keywords`; `k` outside 1–50; unknown repo name; invalid glob) → `ToolError` with a message naming the bad field and, for repos, the list of known repo names.
- Index not ready: search returns available results plus `status = {indexing, stale: [repos whose last scan failed], last_indexed_at, semantic: "ready"|"building"|"unavailable"}`. Never blocks waiting for indexing.
- Missing model files → semantic layer `unavailable`, lexical continues, `index_status` tells the operator to run `context-engine download-models`.
- Repo path missing at scan → repo marked `error: path not found`, its existing rows kept (stale) until removed via CLI.
- Internal exception in a tool → logged with traceback to `~/.context-engine/daemon.log`; client gets `ToolError("internal error, see daemon.log")`.

### D14. Evaluation harness (phase 0)
- `eval/gold.jsonl`: `{"id","query","lang":"en","kind":"code|api","answers":[{"repo","path","lines":[s,e]?}]}`. Validator rejects: missing fields, duplicate ids, unknown lang/kind, answer paths that do not exist under the corpus root — failing with file line number, no partial scoring.
- `eval/run_baseline.py`: for each (query, model ∈ {sonnet, opus}, run ∈ 1..3): `claude -p "<fixed prompt>" --model <m> --max-turns 20 --output-format json --strict-mcp-config --mcp-config eval/empty-mcp.json`, cwd = corpus root (parent of all repos), timeout 300 s. Fixed prompt asks for up to 10 relevant file paths, one per line, most relevant first, nothing else. Results appended to `eval/results/<run-name>.jsonl` (one line per run, raw JSON kept) → resumable; existing (id, model, run) are skipped. Runs in batches of 20 queries; after each batch prints counts and summed tokens/cost, then waits for Enter (or `q`).
- Quick gate mode (default of `run_baseline.py`; `run_engine.py --quick`): 10 fixed gold queries (`QUICK` in `eval/gold.py`: code and api, including hard queries), Sonnet only, 1 run → `eval/results/baseline-quick.jsonl` (~2 min). Every phase gate compares quick engine/Sonnet+MCP results with this quick baseline. The full baseline (`--full`: all queries × sonnet, opus × 3 runs) runs only when the user asks.
- Gate model: every phase gate uses Sonnet for all Claude runs. `run_baseline.py --mcp` runs the same prompt with only the context-engine MCP server (`eval/engine-mcp.json`, `--allowedTools mcp__context-engine`) → `eval/results/sonnet-mcp-quick.jsonl`. In `--mcp` mode the prompt adds one line (`MCP_HINT`) telling Claude to answer `<repo>/<path>`, because `search` returns them as separate fields.
- `eval/run_engine.py`: calls the engine's search through MCP HTTP for each query (with and without `keywords` if gold provides them) — free and fast; used at every gate.
- `eval/score.py`: path normalisation (absolute → relative to corpus root; first segment = repo; dedupe, keep first); non-existent paths counted as hallucinations and dropped; metrics per model and per lang/kind subset: file Recall@5, Recall@10, MRR, line-overlap rate (answers with `lines` only), latency p50/p95, mean input/output tokens and cost (from `modelUsage`/`total_cost_usd`; field names confirmed on first real run), error/timeout count (error runs scored as recall 0). Output: markdown table + JSON.
- Self-checks: `score.py --selfcheck` runs asserts on synthetic data (perfect, empty, partial, duplicate, hallucinated answers).

### D15. Phase gates (proposed defaults; adjustable before the phase starts)
| Phase | Gate |
|---|---|
| 0 | Quick baseline (10 QUICK queries × Sonnet × 1 run) scored in `eval/results/baseline-quick.*`; full baseline (Sonnet and Opus, 3 runs × full gold set) only on user request |
| 1 | Claude Code reaches `search` via MCP HTTP; engine-direct Recall@10 and Sonnet+MCP metrics recorded |
| 2 | Manual check of 30 random chunks across ≥3 languages: ≥28 have correct boundaries; engine Recall@10 not lower than phase 1 |
| 3 | Edit/add/delete a file → reflected in search within 10 s; kill -9 during indexing → restart yields consistent index (row counts match a fresh rebuild) |
| 4 | Hybrid Recall@10 ≥ phase-2 Recall@10 + 5 points on full gold set; full-corpus embedding ≤ 4 h on machine A; query p95 ≤ 1.5 s |
| 5 | On ≥10 sample routes with hand-made answers: `related` server+client precision ≥ 0.8 and recall ≥ 0.8 |
| 7 | MRR improves vs phase 5 with p95 ≤ 3 s; response always ≤ 16,000 chars |
| 8 | Fresh install + index + query works on machine A (machine B waived 2026-12-09); daemon RSS ≤ 4 GB on A |

## Risks / Trade-offs

- [Python 3.14 is new; a wheel may be missing for a later dependency] → resolution already checked for core libs; if a phase-specific lib lacks 3.14 wheels, fall back to pinning Python 3.13 (one-line change in `.python-version`/`pyproject.toml`).
- [`mcp` 2.x differs from most online 1.x examples] → use migration doc API (`MCPServer`, lifespan with `session_manager.run()`); phase 1 task verifies an end-to-end Claude Code call first.
- [DNS-rebinding protection returns 421 for Host without port] → Claude Code sends host:port [A]; verified in phase 1.
- [CPU embedding too slow for bge-m3-class models] → bake-off includes small models; lexical + graph layers stand alone if no model passes the gate.
- [Whole-file BM25 in phase 1 favours long files] → accepted for phase 1 only; replaced by AST chunks in phase 2.
- [Name-matching graph produces false edges for common names (`get`, `handle`)] → prefer same-file/same-repo, skip names shorter than 4 chars or in a stop-list; measured at phase 5 gate.
- [`tree-sitter-language-pack` may not ship `tags.scm` for every language] → [A] to verify at phase 5 start; missing ones taken from Aider's Apache-2.0 query files or written per language actually present.
- [Baseline cost / plan limits: ≈600 Claude sessions] → batches of 20 with manual continue; resumable results.
- [Gold sets were also used for tuning (complaint, phase 7 weights) and for fixing route extraction (smartport)] → reported numbers on those sets are optimistic; see eval/results/SUMMARY.md for the size of the effect.
- [Single DB: one corrupt file affects all repos] → WAL + per-file transactions; `context-engine reindex --all` rebuilds from sources.

## Migration Plan

Greenfield. Each phase is applied, gated, then committed. Rollback = revert the phase's commits; the index is derived data and is rebuilt with `context-engine reindex --all` after any schema change (`meta.schema_version` mismatch triggers automatic rebuild on start).

## Open Questions

- Corpus root path and the 50–100 gold queries — provided by the user before task 0.4 (template ships first).
- Gate thresholds in D15 are proposed defaults; user confirms or edits each before its phase starts.
