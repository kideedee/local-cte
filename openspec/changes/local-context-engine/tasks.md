> Apply ONE phase per session. Stop after the phase's gate task and report: done, measured numbers, unverified items, decisions needed. Do not start the next phase without user approval. Add a phase's dependencies only when that phase starts.

> Gates use the **quick baseline** (`python eval/run_baseline.py --corpus ROOT` → `eval/results/baseline-quick.*`; engine side `run_engine.py --quick`). Run the full baseline (`--full`) only when the user explicitly asks.
> Every gate uses the **Sonnet** model for all Claude runs (plain baseline and Claude+MCP, `run_baseline.py [--mcp]`); Opus runs only in the full baseline on request.

## 0. Phase 0 — Evaluation harness and baseline

- [x] 0.1 Create `eval/gold.example.jsonl` (≥5 English lines covering code/api) and `eval/empty-mcp.json` (`{"mcpServers": {}}`)
- [x] 0.2 Write `eval/inventory.py`: for a corpus root, list repos, file counts and line counts per language/extension, and detected web frameworks (by manifest deps: pom.xml/build.gradle, package.json, go.mod, requirements/pyproject) — output markdown; used to pick tree-sitter grammars and route extractors
- [x] 0.3 Write `eval/gold.py` loader + validator (full and `--schema-only` modes) per spec "Gold query set format and validation"
- [x] 0.4 Write `eval/score.py` (normalisation, hallucination count, Recall@5/10, MRR, line overlap, latency p50/p95, tokens, cost, turns, errors; per model and per lang/kind) with `--selfcheck` asserts ← (verify: selfcheck covers perfect/empty/partial/duplicate/hallucinated/error cases and passes)
- [x] 0.5 Write `eval/run_baseline.py` (claude -p flags per design D14, 3 runs × {sonnet, opus}, 300 s timeout, batches of 20 with Enter/q, resumable append-only results)
- [x] 0.6 Do one real `claude -p --output-format json` run; confirm token/cost field names (`modelUsage`, `total_cost_usd`, `num_turns`) and adjust score.py
- [x] 0.7 User provides corpus root + `eval/gold.jsonl` (50–100 queries); run inventory and full validation
- [x] 0.8 GATE: run quick baseline (10 QUICK queries × Sonnet × 1 run), score, save `eval/results/baseline-quick.{jsonl,score.json,md}` ← (verify: 10 runs present, error count reported, metrics table produced)
- [x] 0.9 Quick gate mode: `QUICK` subset in `eval/gold.py`, quick default in `run_baseline.py` (`--full` for the full baseline), `run_engine.py --quick`
- [ ] 0.10 (only on user request) Full baseline: `run_baseline.py --full` for Sonnet and Opus × 3 runs on the full gold set; investigate errors in existing `baseline.jsonl` first

## 1. Phase 1 — Runnable skeleton: daemon, lexical index, MCP

- [x] 1.1 Add deps `mcp>=2.3,<3` (and uvicorn); restructure package: `config.py` (settings + all named constants), `text.py` (fold/parts/idents), `sources/` (file/path/git operations, glob, file metadata), `store/` (connection, schema, one file per table), `ingest/` (selection policy, pipeline, state), `retrieve/` (lexical, localise), `server/` (daemon, mcp_app, tools/ one file per tool), `cli.py`; docstring-only placeholders for phases 2-7 (see CLAUDE.md Layout)
- [x] 1.2 Config: `~/.context-engine/config.toml` read via tomllib; CLI `repo add|remove|list` with duplicate-name and non-git checks
- [x] 1.3 Store: SQLite WAL schema (repos, files, chunks, chunks_fts contentless FTS5, meta with schema_version); rebuild on version mismatch
- [x] 1.4 Walker: `git ls-files -co --exclude-standard`, size/binary/glob/generated-header filters, per-repo `.context-engine.toml` include/exclude; add assert self-check for the filter rules ← (verify: each D5 rule has a self-check case)
- [x] 1.5 Lexical indexing of whole files: path/body/idents columns, identifier splitting
- [x] 1.6 Lexical query: token extraction from query + keywords, quoting, BM25 weights, filters (repos/langs/path_glob/kind), 40-line window localisation and snippet
- [x] 1.7 Server: `MCPServer` with `search` and `index_status`, input validation → ToolError, internal error logging to daemon.log, Starlette lifespan running session manager + indexer thread, bind 127.0.0.1:port, port-in-use message
- [x] 1.8 `context-engine serve|reindex|status`; full initial index on start, non-blocking search with status flags
- [x] 1.9 Register in Claude Code (`claude mcp add --transport http ...`), confirm tools listed and a search call works end to end (check no 421 Host error) ← (verify: real Claude Code session calls search and gets repo/path/lines)
- [x] 1.10 Write `eval/run_engine.py` (MCP HTTP client, same results format)
- [x] 1.11 GATE: engine-direct metrics + Sonnet-with-MCP rerun on the QUICK subset (`run_baseline.py --mcp`) recorded; report index time, DB size, RSS ← (verify: numbers compared against quick baseline table) — result: `eval/results/phase1-gate.md`

## 2. Phase 2 — Parsing and chunking

- [x] 2.1 Add `tree-sitter`, `tree-sitter-language-pack`, `pyyaml`; extension→language map limited to languages found by inventory (0.2) plus md/yaml/json
- [x] 2.2 AST chunker (cAST-style, 150-line cap, sibling merge, symbol names) with self-check on a fixture file per language present
- [x] 2.3 Fallback 60/10 window chunker; parse-error ratio check
- [x] 2.4 Markdown heading chunker with heading path (removed 2026-12-09: documents out of scope)
- [x] 2.5 OpenAPI per-operation chunker (yaml/json, line ranges, kind=api, invalid file → fallback + warning)
- [x] 2.6 Replace whole-file units with chunks in the store and lexical query; result grouping by file (≤3 chunks/file); bump schema_version
- [x] 2.7 GATE: manual boundary check of 30 random chunks (≥28 correct) + engine Recall@10 ≥ phase 1 ← (verify: sample list with verdicts saved in eval/results)

## 3. Phase 3 — Incremental updates

- [x] 3.1 5-second stat poll + sha1 change detection; per-file transactions for add/change/delete
- [x] 3.2 Repo error handling (path missing / not git → error, keep rows, stale flag)
- [x] 3.3 Measure poll cost on the full corpus; switch interval to 15 s if a poll exceeds 200 ms CPU
- [x] 3.5 Single writer lock: `sources.index_lock` (flock on `index.lock`); daemon skips a pass when held, `reindex` waits 30 s; tests incl. killed holder
- [x] 3.6 `chunks.hash` = sha1(repo/path + symbol + text) via `ingest.pipeline.chunk_hash`, SCHEMA_VERSION "3"; test that editing one method changes one hash
- [x] 3.4 GATE: edit/add/delete reflected within 10 s; SIGKILL during indexing then restart → counts equal fresh `reindex --all` ← (verify: crash test performed and counts compared)

## 4. Phase 4 — Local semantic layer

- [x] 4.1 Add `numpy`, `onnxruntime` (and `fastembed` if used); `download-models` command (only networked command); model dir `./models` in the project (git-ignored; override `CONTEXT_ENGINE_MODELS`)
- [x] 4.2 Embedding worker: cache `~/.context-engine/embed-cache.db` `vectors(hash, vec, last_used)` keyed by sha1(model_id + chunk embed text); reuse cached vectors, queue only chunks whose hash is missing, batching, int8 quantisation, resume after restart, prune entries unused > 30 days at start; `device = cpu|cuda` config
- [x] 4.3 In-RAM matrix load + incremental update; dot-product top-100; semantic status (ready/building/unavailable)
- [x] 4.4 RRF fusion (k=60) with `why` signals
- [x] 4.5 Bake-off on machine A: multilingual-e5-small, multilingual-e5-base, bge-m3, Qwen3-Embedding-0.6B (Vietnamese_Embedding was also run, then dropped with the Vietnamese scope) — throughput, full index time, p95, Recall@10/MRR per lang subset; pick winner per design D9 and record licence
- [x] 4.6 GATE: hybrid Recall@10 ≥ phase-2 + 5 points, full embedding ≤ 4 h, p95 ≤ 1.5 s ← (verify: bake-off table and chosen model documented)

## 5. Phase 5 — Code graph and cross-service relations

- [x] 5.1 Verify which grammars in tree-sitter-language-pack ship `tags.scm`; source missing ones (Aider Apache-2.0 queries or hand-written) for inventory languages
- [x] 5.2 Symbols + import/call/inherit edges with resolution preference and stop-list; symbol matches fed into fusion
- [x] 5.3 Route extraction: OpenAPI + decorators/annotations for frameworks in inventory; client literal extraction; normalisation with self-check cases from spec
- [x] 5.4 `http` edges and `related` tool
- [x] 5.5 GATE: ≥10 sample routes with hand answers; precision ≥ 0.8 and recall ≥ 0.8 ← (verify: per-route table saved)

- [x] 5.6 Code-only scope (2026-12-09): exclude documents (`config.DOC_EXT`: md, txt, rst, adoc, pdf, docx, doc) from indexing, remove the Markdown chunker and kind `doc`, drop doc queries from the gold set

## 7. Phase 7 — Ranking and context assembly

- [x] 7.1 Tune BM25 column weights and fusion on gold set (record before/after)
- [x] 7.2 Optional reranker (bge-reranker-v2-m3 int8) behind `rerank` flag; measure MRR and p95; keep default false unless +3 MRR and p95 ≤ 3 s — measured: MRR 0.742 → 0.740, p95 8.8 s, kept off
- [x] 7.3 16,000-char response budget with `truncated` flag; dedupe overlapping chunks
- [x] 7.4 GATE: MRR improves vs phase 5 with p95 ≤ 3 s; Sonnet+MCP rerun on the QUICK subset compared to the quick baseline ← (verify: final comparison table vs quick baseline)

## 8. Phase 8 — Operations

- [x] 8.1 Packaging via `uv tool install`; README: install, download-models, repo add, serve, Claude Code registration, troubleshooting
- [x] 8.2 Resource limits: onnxruntime thread count config, RSS measurement on machine A
- [x] 8.3 Optional: run as login service (launchd/systemd unit examples in README)
- [x] 8.4 GATE: fresh install → index → query on machine A; RSS ≤ 4 GB on A (machine B waived by the user on 2026-12-09: only one machine available; steps in eval/results/phase8-gate.md to repeat it) ← (verify: machine A logs/numbers recorded)
