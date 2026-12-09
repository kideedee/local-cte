# Smartport test set — 2026-12-09

Corpus: /Users/sonvuquang/Projects/smartport, 15 nested git repos (root-common, smp-*) registered separately in
CONTEXT_ENGINE_HOME=~/.context-engine-smartport (port 6712): 1,556 files (1,288 Java), 1,986 chunks, Qwen3 vectors.
Test sets: eval/gold-smartport.jsonl (60 queries: 48 code, 12 api) and eval/routes-smartport.jsonl (33 routes,
38 locations), written by the user. For scoring, `smartport/<sub-repo>/<path>` was split into repo `<sub-repo>` +
path in eval/gold-smartport-repos.jsonl / eval/routes-smartport-repos.jsonl (answers unchanged; use these to re-score). `GET /bills/archive` (no expected locations) was asked with
repo `smp-billing`. All 60 queries and 38 route locations validate against the corpus.

## Engine direct (engine-smartport.*)

| variant | runs | R@5 | R@10 | MRR | line | p95 s |
|---|---|---|---|---|---|---|
| query only, all | 60 | 0.783 | 0.875 | 0.667 | 0.772 | 0.2 |
| query only, code | 48 | 0.802 | 0.865 | 0.681 | 0.773 | 0.2 |
| query only, api | 12 | 0.708 | 0.917 | 0.611 | 0.769 | 0.1 |
| with keywords | 2 | 1.000 | 1.000 | 1.000 | 1.000 | 0.2 |

Complaint corpus for comparison (phase 8, 41 queries): R@10 0.931, MRR 0.739.
Misses at R@10 (0 or partial): s112, s209, s211, s212, s302, s309, s312, s407, s410, s412 — mostly behaviour
questions whose answer is the service implementation while DTOs / sibling services with the same vocabulary rank first.

## Routes (`related` tool, smartport-routes.md)

Precision 1.000, recall 0.842 (32 of 38 locations), 28 of 33 routes fully right. All 6 misses are clients:
- GrantCaller.java (3 routes): path built from a shared constant class, `GRANT_ENDPOINT + "/" +
  InternalApiUri.AUTH_INTERNAL_USER_INFO.replace(...)`; client extraction skips constants (`static final`).
- PricingCaller.java:44 (`POST /services/manual-quote`): same pattern.
- ChangeLogCaller.java:56/90 (`GET /sync/event-types/{eventType}/changes`): literal pieces around a variable,
  `"/sync/event-types/" + eventType.name() + "/changes"`; only whole literals are read.

## After client-path fix (2026-12-09)

Client templates (`+` concatenations with constants / variables), interface constants, per-method local variable
lookup and getUni/postUni verbs: routes precision 1.000, recall 1.000 (was 0.842); complaint routes still 1.000 / 1.000;
engine search unchanged (R@10 0.875, MRR 0.667).

## Claude Code with and without the engine (60 queries, 1 run per query per model)

`smartport-baseline` (no MCP) and `smartport-mcp` (only the context-engine MCP server), 120 runs each, 0 errors
(the 43 no-engine runs first stopped by the account's usage limit were re-run).

| model | engine | R@10 | MRR | p50 s | p95 s | turns | cost/query $ | hallucinated paths |
|---|---|---|---|---|---|---|---|---|
| Sonnet | no | 0.858 | 0.833 | 14.9 | 23.9 | 7.3 | 0.126 | 27 |
| Sonnet | **yes** | **0.950** | **0.920** | **5.7** | **12.2** | **2.9** | **0.105** | 1 |
| Opus | no | 0.842 | 0.842 | 21.8 | 30.7 | 8.5 | 0.300 | 48 |
| Opus | **yes** | **0.983** | **0.987** | **8.8** | **15.7** | **3.5** | **0.236** | 4 |

- Sonnet with the engine beats Opus without it (R@10 0.950 vs 0.842) at 35% of the cost and 2.5-4x faster.
- Hallucinated paths drop from 27 / 48 to 1 / 4.
- Without the engine both models miss most on code questions (Sonnet 0.823, Opus 0.865); with it 0.938 / 0.979.

## Tokens per query (all token kinds, from `modelUsage`)

The `in tok` column of score.py counts only uncached input; most of the context Claude reads arrives as cache reads.

| model | engine | input | cache read | cache write | output | total | saved |
|---|---|---|---|---|---|---|---|
| Sonnet | no | 7,533 | 271,135 | 17,782 | 1,273 | 297,723 | |
| Sonnet | yes | 7,510 | 95,607 | 18,484 | 612 | 122,212 | **-59%** |
| Opus | no | 7,537 | 331,985 | 21,402 | 1,617 | 362,540 | |
| Opus | yes | 7,530 | 130,180 | 20,469 | 824 | 159,004 | **-56%** |
