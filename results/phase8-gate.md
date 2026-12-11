# Phase 8 gate: operations (2026-12-09, machine A = Apple M1 Pro, 8 cores, 16 GB)

## 8.1 Packaging
- `uv tool install .` (non-editable, the real-user case) into an isolated `UV_TOOL_DIR`/`UV_TOOL_BIN_DIR` under /tmp: 76 s, one executable `context-engine`. `--editable` is documented for development; `--reinstall` after pulling.
- Model dir was a source-tree path (`parents[2]/models`), which breaks in site-packages. Now: env `CONTEXT_ENGINE_MODELS` > config.toml `models_dir` > `./models` beside a source checkout (existing dev setup unchanged, nothing moved) > `~/.context-engine/models`. Test: `tests/test_config.py`. Verified in the installed tool: `models_dir` in config.toml resolved to the existing ./models.
- README written (install, download-models sizes/licences, repo/serve/status/reindex, Claude Code registration, tools, config keys + env, scope, troubleshooting incl. 421, eval harness); pyproject description filled.
- Note: `uv tool install` ignores uv.lock; the tool env resolved `tree-sitter-language-pack` 2.1.0 (lock has 2.0.0), everything else identical.

## 8.2 Resource limits
New config key `threads` (config.toml) / env `CONTEXT_ENGINE_THREADS`, default `os.cpu_count()` (8 here); applied to Embedder and Reranker.

| threads | query p50 | p95 | max | daemon RSS idle -> after 123 queries |
|---|---|---|---|---|
| 8 (default) | 0.108 s | 0.164 s | 0.265 s | 0.5-0.6 GB (first measurement, see note) |
| 4 | 0.096 s | 0.129 s | 0.188 s | 1.30 -> 1.33 GB |
| 2 | 0.126 s | 0.170 s | 0.212 s | 1.43 -> 1.47 GB |

123 `search` calls = 41 gold queries x 3 passes over MCP. Threads barely matter for query latency (differences are noise level); lower values only reduce CPU burst. RSS note: macOS `ps` RSS excludes compressed pages, so figures between runs differ (0.5 GB in the very first run vs 1.3-1.4 GB in later runs of the same code); treat the daemon steady state as 0.6-1.5 GB.

**Full cold re-embed** (empty embed cache, 1,865 chunks, Qwen3 int8, 8 threads, RSS sampled every 2 s):
- EMBED_BATCH 16 (old): peak **4.84 GB (4.62 GiB)**, mean 2.85 GB, about 14.6 min. This FAILS the 4 GB limit; RSS oscillates 1-4.8 GB because the decoder export keeps per-layer KV tensors for each batch.
- Microbenchmark (16 texts x 512 tokens, 3 passes, max RSS / time): batch 16 4.5-6.0 GiB 27.2 s; batch 8 3.1 GiB 27.6 s; batch 4 2.0 GiB 29.5 s; batch 2 1.6 GiB 31.9 s. Restricting `run()` outputs and disabling the ORT memory arena/pattern did not help (arena off was worse, 5.5 GB); reverted.
- Fix: `EMBED_BATCH = 4`. Cold re-embed again: peak **1.93 GB**, about 14.7 min (same speed). The batch size also applies to the reranker (unmeasured, rerank is off by default).

## 8.3 Service examples
launchd plist and systemd user unit are in the README only. Nothing was installed, loaded or enabled.

## 8.4 Gate: fresh install -> index -> query (machine A)
Setup: tool installed to /tmp/ce-gate, `CONTEXT_ENGINE_HOME=/tmp/ce-gate/home` (user's ~/.context-engine untouched; only `embed-cache.db` was copied from it so embedding is cheap), 4 corpus repos registered with `repo add`, `port = 6711`, `models_dir` -> existing ./models (no download; the tree-sitter Java grammar was already cached). `serve` indexed 1,528 files / 1,865 chunks in under 40 s, all chunks embedded from the cache, `semantic: ready`.

Engine eval (`eval/run_engine.py` then `eval/score.py`, full 41 queries, query only):

| index | R@5 | R@10 | MRR | p95 |
|---|---|---|---|---|
| phase 7 reference (`engine-phase7.md`) | 0.894 | 0.939 | 0.742 | 0.2 s |
| **installed tool, fresh index, cached vectors** (`engine-phase8.jsonl`) | 0.894 | 0.931 | 0.739 | 0.2 s |
| dev source, fresh index, cached vectors | 0.894 | 0.931 | 0.739 | 0.2 s |
| dev source, copy of the real index | 0.894 | 0.939 | 0.742 | 0.2 s |
| installed tool, cold embed batch 16 | 0.882 | 0.915 | 0.719 | 0.2 s |
| dev source, cold embed batch 4 | 0.850 | 0.915 | 0.736 | 0.1 s |

Reading: the installed package behaves exactly like the source tree (rows 2 and 3 identical). The remaining spread (R@10 0.915-0.939, one or two queries) comes from the index/vectors, not from packaging: a fresh rebuild reorders ties versus the incrementally built real index, and vectors embedded in different batch compositions differ slightly (int8 + padding). Numbers do NOT match phase 7 exactly (-0.008 R@10, -0.003 MRR on a fresh index); I did not tune anything to hide it.

RSS: 1.3-1.5 GB steady, 1.93 GB peak during a cold full re-embed (after the batch fix) -> **<= 4 GB on A: met**. (Before the fix the cold peak was 4.84 GB.)

Not verified: **machine B** is not available, so the "both machines" part of the gate is unverified; 8.4 stays unticked. The installed tool run used EMBED_BATCH 16 (installed before the fix); the batch-4 numbers come from the dev source tree. Not run: Sonnet/Claude evals, reranker, a real `claude mcp add` registration.

Cleanup: /tmp install, homes and all daemons/samplers stopped (see final step).

## Determinism and BM25 statistics fix (2026-12-09, main session)

- Tie ordering made deterministic: fusion sorts by (score, repo, path, start_line); BM25 SQL orders ties the same way;
  the vector matrix rows follow (repo, path, start_line); vector top-n uses a stable sort.
- Root cause of the 0.939 vs 0.931 gap was not ties: `chunks_fts` was a contentless FTS5 table with
  `contentless_delete=1`, which never decrements the row/token totals BM25 uses on delete. The real index counted
  5,655 rows for 1,865 chunks after three rebuilds, so BM25 scores drifted with every edit and reindex.
  Reproduced in isolation (3 inserts + 2 deletes still count 3 rows; a regular FTS5 table counts 1).
- Fix: `chunks_fts` is a regular FTS5 table (SCHEMA_VERSION 7). index.db 5.4 MB -> 9.7 MB (stores chunk text).
  Test: edits + deletes + full rebuild give the same BM25 scores as a fresh index (fails on the old schema).
- Check: real index rebuilt twice vs a fresh index in another home: 53/53 ranked lists identical;
  engine full 41 query-only R@5 0.894 / R@10 0.931 / MRR 0.739 on both (this replaces the phase-7 0.939 / 0.742,
  which was measured on drifted statistics).
- RRF weights re-checked on correct statistics (in-process, eval/tune.py helpers): current bm25 0.5 / vec 2.0 /
  sym 1.0 stays near the best (full MRR 0.739); vec 3.0 gives 0.767, but the whole gain is in the 11 api queries
  (code unchanged), so it was not adopted on a 41-query set — revisit when the gold set grows.
