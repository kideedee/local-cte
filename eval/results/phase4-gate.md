# Phase 4 gate: local semantic layer

Model: Qwen3-Embedding-0.6B (int8 ONNX, CPU), chosen in `phase4-bakeoff.md`. Hybrid = BM25 top-100 + vector top-100, RRF k=60, then grouped by file.

## Targets
| gate | target | measured | |
|---|---|---|---|
| hybrid Recall@10 (full gold, engine-nokw) | >= 0.770 (phase 2 0.720 + 5 pts) | **0.870** (+15 pts) | pass |
| full-corpus embedding | <= 4 h | 822 s (13.7 min), 1,925 chunks, 2.3 chunks/s | pass |
| query p95 (embed query + search, over MCP) | <= 1.5 s | 0.25 s (p50 0.13 s, max 0.65 s) | pass |

## Engine-direct, full 50-query gold (engine-nokw R@5 / R@10 / MRR)
| | phase 1 | phase 2 (lexical) | phase 4 hybrid (Qwen3) |
|---|---|---|---|
| all | 0.480 / 0.600 / 0.389 | 0.560 / 0.720 / 0.428 | 0.840 / 0.870 / 0.600 |
| vi (19) | 0.263 / 0.316 / 0.189 | 0.263 / 0.474 / 0.224 | 0.789 / 0.842 / 0.494 |
| en (18) | 0.444 / 0.667 / 0.371 | 0.667 / 0.778 / 0.434 | 0.833 / 0.861 / 0.618 |
| mix (13) | 0.846 / 0.923 / 0.708 | 0.846 / 1.000 / 0.718 | 0.923 / 0.923 / 0.731 |
engine-kw (13 queries with keywords): phase 2 0.808 / 1.000 / 0.732 -> phase 4 0.923 / 1.000 / 0.817.
Caveat: with weak models hybrid is worse than lexical (e5-small 0.550, e5-base 0.740) because RRF gives the noisy vector list equal weight; Qwen3/bge-m3 are strong enough. Weight tuning is phase 7. mix R@10 dips 1.000 -> 0.923 (one query).

## Sonnet + engine over MCP, quick subset (10 queries, 1 run, Sonnet only, `sonnet-mcp-phase4-quick`)
| | R@5 | R@10 | MRR | p50 / p95 s | out tok | cost $ | turns | err | halluc |
|---|---|---|---|---|---|---|---|---|---|
| baseline-quick (Sonnet, no engine) | 0.800 | 0.900 | 0.764 | 7.8 / 13.8 | 669 | 0.082 | 3.5 | 0 | 2 |
| sonnet-mcp-phase2-quick | 1.000 | 1.000 | 0.883 | 5.3 / 7.7 | 374 | 0.085 | 2.0 | 0 | 0 |
| **sonnet-mcp-phase4-quick** | 1.000 | 1.000 | 0.883 | 5.8 / 8.3 | 436 | 0.086 | 2.2 | 0 | 0 |
Quick subset is already saturated, so it cannot show the semantic gain; no regression. Run cost $0.86 for the 10 runs.

## Cache behaviour (content-addressed `embed-cache.db`, key = sha1(model_id + chunk hash))
- Edit one method (throwaway repo, real Qwen3 model): first pass embedded 3 chunks; after editing one method, **1** chunk embedded; after `sync full` (reindex rebuild), **0**.
- Real corpus: `context-engine reindex --all` (1.0 s), then daemon start: index_status `semantic: ready`, 1,925/1,925 embedded, no embedding pass logged (0 chunks re-embedded). Cache also survives index.db schema bumps (separate file, own `CACHE_VERSION`).
- Resume: every batch of 64 chunks is committed; bge-m3 run was interrupted by a shutdown and resumed from 1,611 cached chunks, embedding only the remaining 314.
- Unit tests: `tests/ingest/test_embed.py` (one chunk re-embedded, reindex reuses), `tests/retrieve/test_fusion.py` (RRF 1/61 + 1/63 style scores, `why`).

## Resources
- Daemon RSS with Qwen3 loaded: 1.3-1.55 GB steady (about 4 GB peak during bulk embedding); e5-small ~1 GB, bge-m3 ~2.1 GB.
- Sizes: index.db 3.2 MB; embed-cache.db 30 MB (1,925 chunks x 5 models' worth of 384/768/1024-d int8 vectors + partial); models 5.2 GB.
- Vector layer: int8 matrix restacked from cache blobs when chunks change (blobs read once per key); brute-force dot product.

## Not verified / notes
- Phase 2 quick-gate figures above come from earlier files; full-gold sonnet+MCP not run (project rule: quick only).
- bge-m3 full embed time is an estimate (interrupted run); e5-small throughput measured under network contention.
- cuda device config is wired (`device = "cuda"` in config.toml) but untested (no GPU).
- Query-time p95 is end-to-end over MCP on a 1,925-chunk corpus; larger corpora scale linearly in the dot product.
