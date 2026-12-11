# English-only scope re-run — 2026-12-09

Scope change: gold queries English only (18 of 50 kept; vi and mix dropped), Vietnamese words dropped from indexed and
embedded text (`text.drop_vi`, schema v4), Vietnamese_Embedding removed. QUICK = 10 queries (3 api, 4 code, 3 doc).
Corpus: /Users/sonvuquang/Projects/VTP/SLP/complaint, 1,535 files, 1,925 chunks. Engine: hybrid BM25 + Qwen3-Embedding-0.6B.
Older results that include vi/mix ids are kept as `*-v1.*` / phase files.

## Full set (18 queries)

| run | runs | R@5 | R@10 | MRR | p50 s | p95 s | turns | cost/query $ | halluc |
|---|---|---|---|---|---|---|---|---|---|
| Opus, no MCP (`baseline`, 3 runs) | 54 | 0.870 | 0.926 | 0.840 | 12.1 | 17.2 | 4.7 | 0.167 | 27 |
| Sonnet, no MCP (`baseline`, 3 runs) | 54 | 0.787 | 0.843 | 0.766 | 10.5 | 17.2 | 4.2 | 0.069 | 32 |
| **Sonnet + engine MCP** (`sonnet-mcp`, 1 run) | 18 | 0.861 | 0.917 | 0.811 | 5.4 | 8.2 | 2.2 | 0.071 | 0 |
| Engine direct, query only (`engine-en`) | 18 | 0.833 | 0.917 | 0.595 | 0.1 | 0.2 | - | 0 | 0 |
| Phase 2 lexical only, same 18 queries | 18 | - | 0.778 | 0.434 | - | - | - | 0 | - |
| Phase 1 lexical only, same 18 queries | 18 | - | 0.667 | 0.371 | - | - | - | 0 | - |

## Quick set (10 queries, 1 run)

| run | R@5 | R@10 | MRR | p50 s | p95 s | turns | cost/query $ | halluc |
|---|---|---|---|---|---|---|---|---|
| Sonnet, no MCP (`baseline-quick`) | 0.800 | 0.900 | 0.698 | 12.2 | 16.4 | 3.8 | 0.085 | 1 |
| **Sonnet + engine MCP** (`sonnet-mcp-quick`) | 0.900 | 1.000 | 0.758 | 5.7 | 7.0 | 2.1 | 0.075 | 0 |
| Engine direct, query only (`engine-en-quick`) | 0.950 | 1.000 | 0.678 | 0.1 | 0.2 | - | 0 | 0 |

## Takeaways
- Sonnet + engine ≈ Opus without engine on recall (R@10 0.917 vs 0.926) at ~40% of Opus cost, half the latency, half the turns, 0 hallucinated paths.
- Phase 4 gate still holds on English only: hybrid R@10 0.917 vs phase-2 lexical 0.778 (+13.9 points, target +5).
- kind=doc is the weak spot for plain Claude (R@10 0.667 for both models); the engine reaches 1.000.
- Bake-off re-scored on the 18 English queries (vectors embedded before drop_vi): Qwen3 R@10 0.861 / MRR 0.618, e5-base 0.833 / 0.509, e5-small 0.694 / 0.431, Vietnamese_Embedding 0.556 / 0.402, bge-m3 0.500 / 0.395 — Qwen3 stays the default.
- Full baseline: 108 runs, 0 errors, 21 min, $12.79.
