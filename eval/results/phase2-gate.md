# Phase 2 gate (task 2.7) — 2026-12-07

Corpus: /Users/sonvuquang/Projects/VTP/SLP/complaint (4 repos, 1,535 indexed files -> 1,925 chunks). Claude runs use Sonnet only.

## 1. Boundary check — PASS (28/30)
`phase2-chunks-sample.md`: 30 random chunks (18 java, 4 markdown, 3 yaml, 3 xml, 1 properties, 1 drl), verdicts by me. 28 correct; the 2 misses are fallback windows (xml, drl) that cut mid-element, which is how 60/10 windows work. No chunk exceeds 150 lines. The user should spot-check the list.

## 2. Engine-direct recall vs phase 1 — PASS (>= phase 1 on R@10)
| set | variant | runs | R@5 P1 -> P2 | R@10 P1 -> P2 | MRR P1 -> P2 |
|---|---|---|---|---|---|
| full 50 (`engine-phase2.md`) | query only | 50 | 0.480 -> 0.560 | 0.600 -> **0.720** | 0.389 -> 0.428 |
| full 50 | query + keywords | 13 | 0.885 -> 0.808 | 1.000 -> **1.000** | 0.661 -> 0.732 |
| QUICK 10 (`engine-phase2-quick.md`) | query only | 10 | 0.500 -> 0.500 | 0.600 -> **0.800** | 0.517 -> 0.542 |
| QUICK | query + keywords | 5 | 0.800 -> 0.600 | 1.000 -> **1.000** | 0.529 -> 0.662 |

Only regression: R@5 with keywords (0.885 -> 0.808 full, 0.8 -> 0.6 on 5 quick queries = one query). R@10 and MRR improved. vi subset (full, no keywords): R@10 0.316 -> 0.474. Line overlap full/no-kw 0.558 -> 0.673 (results now report the chunk range, not a 40-line window).

## 3. Sonnet + engine MCP, QUICK subset (`sonnet-mcp-phase2-quick.md`)
| run | R@5 | R@10 | MRR | p50 s | p95 s | turns | cost/query $ | halluc | err |
|---|---|---|---|---|---|---|---|---|---|
| phase 1 (`sonnet-mcp-quick`) | 1.000 | 1.000 | 0.870 | 6.0 | 8.5 | 2.2 | 0.073 | 1 | 0 |
| phase 2 | 1.000 | 1.000 | 0.883 | 5.3 | 7.7 | 2.0 | 0.085 | 0 | 0 |
n = 10, 1 run: directional only.

## 4. Resources
- `reindex --all`: 0.7-0.8 s wall (1,535 files, includes chunking; phase 1: 0.58 s); max RSS 44 MB
- Daemon RSS: 79 MB after start + index + queries (phase 1: 83 MB)
- index.db: 3.1 MB (phase 1: 2.9 MB)
- Query latency (engine-direct): p50 0.1 s, p95 0.2 s

## 5. Notes / not verified
- The corpus contains no OpenAPI file (0 `kind=api` chunks); the OpenAPI chunker is covered only by unit tests (`tests/ingest/chunk/test_chunk.py`).
- `tree-sitter-language-pack` 2.0 downloads each grammar on first use into `~/Library/Caches/tree-sitter-language-pack` (needs network once; offline machines will fail the java parse). Phase 4's `download-models` or a prefetch step should cover it. Decision for user.
- xml (50 chunks), drl (199) and properties use plain windows: no grammar in scope (xml/drl not in the task 2.1 list). A 4,926-line `.drl` gives ~100 arbitrary windows.
- `config.LANGS` (extension labels) was left as is; only `config.TS_LANGS = {java}` is grammar-gated.
- Result shape changed: search now returns up to 3 chunk entries per file (flat list, files in rank order, at most k files), each with `symbol`; start/end are the chunk's range.
- OpenAPI operations only cover the operation lines; `components`/`info` of an OpenAPI file are not indexed.
- Markdown heading-only sections (title with no body) are dropped, so their heading line is not in any chunk; the path lives in children's symbol.
