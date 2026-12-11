# Phase 7 gate — ranking and context assembly (2026-12-09)

Index: 1,528 files, 1,865 chunks, hybrid BM25 + Qwen3 + symbols. Tuning: `eval/tune.py` (in-process, query-only unless stated).
Phase-5 baseline here = same code with weights 1/1/1 plus dedupe of overlapping chunks (MRR identical 0.706 to eval/results/code-scope.md).

## 7.1 Tuning (R@5 / R@10 / MRR, query-only)
| setting | full 41 | quick 10 | q0xx (15) | q1xx (26) | code | api | with keywords (12) MRR |
|---|---|---|---|---|---|---|---|
| before: RRF 1/1/1, BM25 2/1/0.5 | .902/.927/.706 | .800/.800/.533 | .657 | .734 | .775 | .517 | 1.000 |
| **chosen: RRF bm25/vec/sym 0.5/2/1** | .927/.951/.742 | .800/.800/.653 | .658 | .790 | .789 | .614 | 1.000 |
| BM25 2/1/2 (not chosen) | .902/.927/.731 | .800/.800/.633 | .720 | .737 | .818 | .494 | .958 |
| RRF 0.5/2/1 + BM25 2/1/2 (not chosen) | .927/.951/.732 | .800/.800/.603 | .717 | .740 | .785 | .586 | .958 |
| RRF 0.5/2/1, candidates 50 | .878/.951/.723 | .700/.800/.596 | .658 | .761 | .774 | .586 | 1.000 |
| RRF 0.5/2/1, candidates 200 | .927/.951/.748 | .800/.800/.653 | .676 | .790 | .798 | .614 | .958 |

Notes
- q0xx = the 15 reviewed older queries (q0..), q1xx = the 26 new ones (q1..); the chosen RRF weights are tuned on the whole set, and both halves do not get worse (q0xx +0.001, q1xx +0.056). Gain comes mostly from the vector list (vec weight 2 vs bm25 0.5, ratio 4:1); ratios 1:1 to 1.5:2 changed little, bm25 >= vec hurt (MRR 0.657-0.693).
- Symbol list weight 0.5-2: no change in any metric (kept 1.0).
- BM25 column weights (36 grid points path 1-3 x body 0.5-2 x idents 0.25-2): all within +-0.025 MRR of the baseline, best 2/1/2 (+0.025 full, but kw 0.958 and api -0.02, q1xx +0.003); judged noise-level, left at design D6 2/1/0.5.
- Candidate counts 100 kept (50 loses recall, 200 +0.006 MRR only).
- Full grid output: reproducible with `uv run python eval/tune.py --corpus <root>` (about 40 min).
- With-keywords variant stays at MRR 1.000.

## 7.3 Response budget and dedupe
`retrieve/assemble.py`: `dedupe` drops a chunk whose line range overlaps a better chunk of the same file (before the 3-per-file cap); `fit` drops results from the tail until the serialized `{results, status, truncated}` is <= 16,000 chars and sets `truncated`. Unit tests: `tests/retrieve/test_assemble.py`.

## 7.2 Reranker
Code path done (`embedding.Reranker`, `retrieve/rerank.py`, `rerank = true` in config.toml or CONTEXT_ENGINE_RERANK=1, default false, `download-models bge-reranker-v2-m3`), unit test with fake scorer. NOT downloaded/measured: see report.
Repo `onnx-community/bge-reranker-v2-m3-ONNX` (conversion of BAAI/bge-reranker-v2-m3, Apache-2.0): `onnx/model_int8.onnx` 570,727,094 B + `tokenizer.json` 17,082,900 B = about 588 MB.

## 7.4 Gate (without reranker)
| run | set | R@5 | R@10 | MRR | p95 s |
|---|---|---|---|---|---|
| phase 5, engine direct, query only | full 41 | 0.858 | 0.915 | 0.706 | 0.2 |
| **phase 7, engine direct, query only** | full 41 | 0.894 | 0.939 | **0.742** | 0.1 |
| phase 5, engine direct, query only | quick 10 | 0.717 | 0.750 | 0.533 | 0.2 |
| **phase 7, engine direct, query only** | quick 10 | 0.717 | 0.750 | **0.653** | 0.2 |
| phase 7, engine direct, with keywords | 12 queries | 0.972 | 0.972 | 1.000 | 0.2 |
| baseline-quick: Sonnet, no MCP | quick 10 | 0.800 | 0.800 | 0.800 | 26.2 |
| phase 5, Sonnet + engine MCP | quick 10 | 1.000 | 1.000 | 1.000 | 11.5 |
| **phase 7, Sonnet + engine MCP** | quick 10 | 1.000 | 1.000 | 1.000 | 10.7 |

Phase-7 Sonnet + MCP: 10 runs, 0 errors, 0 hallucinated paths, 2.8 turns, $0.098/query. Per kind engine (full, query only): code MRR 0.789 (was 0.775), api 0.614 (was 0.517).
Verdict: MRR improves (0.706 -> 0.742 full, 0.533 -> 0.653 quick), p95 0.2 s <= 3 s: passed without reranker.

## 7.2 Reranker measured (2026-12-09, main session)

Model: `onnx-community/bge-reranker-v2-m3-ONNX` `onnx/model_int8.onnx` + `tokenizer.json` (561 MB on disk, Apache-2.0
inherited from BAAI/bge-reranker-v2-m3), downloaded with the user's approval. Reranks the top 20 fused chunks
(RERANK_CHARS 2000), CPU, M1 Pro. Runs: `engine-phase7-rerank[-quick].*` (daemon with CONTEXT_ENGINE_RERANK=1).

| set | variant | R@5 | R@10 | MRR | p95 s |
|---|---|---|---|---|---|
| full 41 | query only, no rerank | 0.894 | 0.939 | 0.742 | 0.1 |
| full 41 | query only, **rerank** | 0.841 | 0.963 | 0.740 | 8.8 |
| full 41 | with keywords (12), no rerank | 0.972 | 0.972 | 1.000 | 0.2 |
| full 41 | with keywords (12), **rerank** | 0.944 | 0.972 | 0.819 | 8.9 |
| quick 10 | query only, no rerank | 0.717 | 0.750 | 0.653 | 0.2 |
| quick 10 | query only, **rerank** | 0.650 | 0.850 | 0.717 | 10.4 |

Decision (D10 rule: enable only if MRR +3 points on the gold set and p95 ≤ 3 s): **rerank stays off**. On the full
set MRR does not improve (0.742 → 0.740) and drops sharply with keywords (1.000 → 0.819); p95 is ~9 s, three times
the limit. The quick set gains (MRR +6.4, R@10 +0.10, mostly the api queries) but 10 queries are not enough to
override the full set. The code path stays available behind `rerank = true` / `CONTEXT_ENGINE_RERANK=1`.

Gate 7.4: passed (without reranker): full-41 MRR 0.706 → 0.742, quick-10 MRR 0.533 → 0.653, p95 ≤ 0.2 s.
