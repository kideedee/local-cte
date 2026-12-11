# Phase 4 bake-off (machine A: Apple M1 Pro, 8 cores, 16 GB, CPU)

Corpus: 4 repos, 1,535 files, 1,925 chunks. Hybrid = BM25 + vector, RRF k=60, engine-direct over MCP, full 50-query gold set (`engine-nokw`, query only) via `eval/run_engine.py` + `eval/score.py`. Vectors int8-quantised (fp32 vs int8 checked on e5-small: R@10 0.35 vs 0.34 vector-only). Max 512 tokens per chunk. Reference: phase 2 lexical-only R@10 = 0.720 (vi 0.474 / en 0.778 / mix 1.000).

| model (file used) | licence (model card) | size on disk | chunks/s | full-corpus embed | R@5 | R@10 | MRR | R@10 vi | R@10 en | R@10 mix | query p95 (incl. MCP) |
|---|---|---|---|---|---|---|---|---|---|---|---|
| multilingual-e5-small (onnx qint8) | MIT | 129 MB | 23.2 (1) | 83 s | 0.380 | 0.550 | 0.322 | 0.316 | 0.694 | 0.692 | 0.17 s |
| multilingual-e5-base (onnx qint8) | MIT | 282 MB | 12.0 | 161 s | 0.580 | 0.740 | 0.439 | 0.526 | 0.833 | 0.923 | 0.21 s |
| bge-m3 (onnx fp32) | MIT | 2.1 GB | ~1.6 (2) | ~20-25 min (2) | 0.640 | 0.760 | 0.511 | 0.842 | 0.500 | 1.000 | 0.22 s |
| **Qwen3-Embedding-0.6B** (onnx-community int8) | Apache-2.0 (3) | 596 MB | 2.3 | 822 s (13.7 min) | 0.840 | **0.870** | 0.600 | 0.842 | 0.861 | 0.923 | 0.25 s |
| Vietnamese_Embedding (onnx fp32) | Apache-2.0 | 2.1 GB | 1.6 | 1203 s (20 min) | 0.700 | 0.760 | 0.542 | 0.789 | 0.556 | 1.000 | 0.24 s |

(1) measured while the other models were downloading (network + disk contention); likely a little faster idle.
(2) bge-m3's run was interrupted by a machine shutdown after ~1,611 chunks; the remaining 314 chunks ran at 1.3 chunks/s (240 s). Full time estimated from the identical-architecture Vietnamese_Embedding (1.6 chunks/s).
(3) The `onnx-community/Qwen3-Embedding-0.6B-ONNX` repo declares no licence; it is a conversion of `Qwen/Qwen3-Embedding-0.6B`, whose card says Apache-2.0.

Total download: 5.2 GB (now in the project's git-ignored `./models`). All five models pass the 4 h embed limit (largest 20-25 min), so the D9 rule reduces to best Recall@10.

**Winner: Qwen3-Embedding-0.6B** (R@10 0.870; next best 0.760). Set as `config.MODEL` default. Switch with `model = "..."` in config.toml or `CONTEXT_ENGINE_MODEL`; the cache key includes the model id so models never share vectors.

Per-run raw results: `eval/results/engine-phase4-<model>.{jsonl,md,score.json}`.
Notes: Qwen3 ONNX is a decoder export needing empty `past_key_values` inputs (handled in `embedding.py`); query uses the Qwen instruction prefix. Daemon RSS with Qwen3: 1.3-1.6 GB steady, ~4 GB peak while embedding.
