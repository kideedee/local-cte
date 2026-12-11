# Code-only gold set — 2026-12-09

Scope: code only. Documents (md, txt, rst, adoc, pdf, docx, doc) are not indexed; doc queries removed.
Gold: 41 English queries (30 code, 11 api) = 15 reviewed existing (13 ok, 2 fixed: q006 +JobAbs.java, q024 wider range)
+ 26 new (q101-q126; easy 5, medium 15, hard 6). Review: eval/results/gold-review.md. Main-session spot-check of
q101, q108, q114, q116, q122, q125 against the corpus: all correct.
QUICK (10): q006 q029 q101 q108 q113 q114 q116 (code) + q102 q122 q125 (api), chosen to include hard queries.
Index: 1,528 files (no documents), 1,865 chunks. Engine: hybrid BM25 + Qwen3 + symbols.

| run | set | R@5 | R@10 | MRR | p95 s | turns | cost/query $ | halluc |
|---|---|---|---|---|---|---|---|---|
| Engine direct, query only | full 41 | 0.858 | 0.915 | 0.706 | 0.2 | - | 0 | 0 |
| Engine direct, query only | quick 10 | 0.717 | 0.750 | 0.533 | 0.2 | - | 0 | 0 |
| Sonnet, no MCP (`baseline-quick`) | quick 10 | 0.800 | 0.800 | 0.800 | 26.2 | 5.7 | 0.102 | 13 |
| **Sonnet + engine MCP** (`sonnet-mcp-quick`) | quick 10 | 1.000 | 1.000 | 1.000 | 11.5 | 2.8 | 0.098 | 2 |

- Engine alone is weakest on api questions phrased without route words (quick api R@10 0.333); Sonnet + engine reaches 1.0 because it adds its own keywords.
- The full 41-query baseline (`run_baseline.py --full`, Sonnet + Opus × 3 = 246 runs, roughly $25-30 and ~50 min) was not run: only on request. The earlier full baseline (eval/results/baseline.*) covers the old 18-query set.

## Tokens per query (all kinds: uncached input + cache read + cache write + output; score.py since 2026-12-09)

| run | set | total tokens/query |
|---|---|---|
| Sonnet, no MCP (`baseline-quick`) | quick 10 | 209,764 |
| Sonnet + engine (`sonnet-mcp-quick`) | quick 10 | 112,580 (-46%) |
| Sonnet + engine, phase 7 (`sonnet-mcp-phase7-quick`) | quick 10 | 113,277 |
