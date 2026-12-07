# Phase 1 gate (task 1.11) — 2026-12-07

Corpus: /Users/sonvuquang/Projects/VTP/SLP/complaint (4 repos, 1,535 indexed files). Model for all Claude runs: Sonnet.
QUICK subset: 10 gold queries (one per lang × kind + one vi/code), 1 run each.

## Claude Code: plain (quick baseline) vs with context-engine MCP

| run | R@5 | R@10 | MRR | p50 s | p95 s | turns | cost/query $ | halluc | errors |
|---|---|---|---|---|---|---|---|---|---|
| Sonnet, no MCP (`baseline-quick`) | 0.800 | 0.900 | 0.764 | 7.8 | 13.8 | 3.5 | 0.082 | 2 | 0 |
| Sonnet + engine MCP (`sonnet-mcp-quick`) | 1.000 | 1.000 | 0.870 | 6.0 | 8.5 | 2.2 | 0.073 | 1 | 0 |

Biggest gain: kind=doc R@10 0.667 → 1.000, lang=vi MRR 0.661 → 0.875. Full per-subset tables in `baseline-quick.md`, `sonnet-mcp-quick.md`.

## Engine direct (QUICK subset, `engine-quick`)

| variant | runs | R@5 | R@10 | MRR | p95 s |
|---|---|---|---|---|---|
| query only | 10 | 0.500 | 0.600 | 0.517 | 0.3 |
| query + keywords | 5 | 0.800 | 1.000 | 0.529 | 0.3 |

Full gold (50 queries) engine-direct numbers: `engine-phase1.md` (query only R@10 0.600, vi 0.316).

## Resources
- Full reindex (`reindex --all`, 1,535 files): 0.58 s wall, max RSS 34 MB
- Daemon RSS after start + index: 83 MB
- index.db: 2.9 MB

## Notes
- First Sonnet+MCP run scored R@10 0.5 with 29 hallucinations: the `search` tool returns `repo` and `path` separately and Claude dropped the repo prefix. Fixed by adding one sentence to the prompt in `--mcp` mode (`MCP_HINT` in `run_baseline.py`); not an engine change.
- n = 10, 1 run: differences of one query = 0.1 R@10. Treat as directional, not significant.
- `complaint` repo has only 31 git-tracked files (mostly PDF/yml/md; PDFs wait for phase 6).
