# Phase 5 gate: code graph and cross-service relations

Corpus: `/Users/sonvuquang/Projects/VTP/SLP/complaint` (Java only; Quarkus JAX-RS; no OpenAPI files, so OpenAPI route extraction is covered by unit tests only).

## 5.1 Tags queries
tree-sitter-language-pack 2.0.0 ships a tags query for Java (`get_tags_query("java")`: class, interface, method definitions; method-call, `new`, `extends`, `implements` references). It is used as is; nothing was copied from Aider. No other language is indexed (inventory: Java only).

## Graph contents (full corpus, 1,535 files)
4,057 symbols, 21,607 edges (12,195 call, 8,869 import, 543 inherit), 36 server routes (all 36 JAX-RS verb annotations in the 4 repos found, none unresolved), 63 client literals, 458 string constants.

## Gate: `related` on hand-checked routes, method-aware (`eval/routes.jsonl`, table in `phase5-routes.md`)
26 routes, 38 expected locations (handlers + client literals), 38 found, no extras and none missing.

| | target | measured |
|---|---|---|
| precision (micro, over locations) | >= 0.8 | **1.000** |
| recall (micro, over locations) | >= 0.8 | **1.000** |

Before client method detection the same 8 `/internal/sync` paths asked with a write verb (PATCH / POST) returned the GET client as an extra: precision 0.826 on the method-aware sample set (8 of 26 routes failed on precision, recall 1.000).

Mix of samples: the 8 SyncAPI paths each asked twice (GET with its client literal(s), PATCH/POST with none), 6 server-only routes (OMS lock/unlock, `/beans`, `/cluster/this`, `/cluster/instances/jobs` = constants resolved across files, `/root/health` = `@Path("")` + `@Path(("..."))`, `/health-check/ping`), 4 client-only routes with no server in the corpus (package-header sync, `oms-core` lock and unlock with 3 literals each).

Client method detection (`ingest/graph.py`): the verb of the call that receives the literal, directly or through the field / local it initialises in the same file. Corpus result: of 64 client literals, 26 have a verb (15 GET, 9 POST, 2 DELETE), 38 unknown (mostly literals used through a base class or a local `uri` variable, plus paths that are never passed to a verb call).

Caveats for the reader (please spot-check `eval/routes.jsonl`):
- The expected answers are my own reading of the code (grep + opening the files), not independent human labels. Line = line of the handler's first annotation, or the line of the client literal.
- The corpus has only 8 routes with a matching client, and all clients and servers sit in the same repo (express-common: `SyncAPI` serves what `VTPUserCallerImpl` calls). There is no cross-repo route in the corpus, so the "other repo" part of the spec scenario is untested on real data.
- A client whose verb cannot be found (`LockOMSOrderCallerImpl`: the path is formatted into a local `uri` first) still matches every method; the samples include it as expected.
- `syncGetAllUserEndpoint` defaults to `/internal/sync/departments` in the corpus (probably a bug), so `/internal/sync/users` has no client.

## Regressions (Sonnet only, quick subset for Claude runs)
| run | R@5 | R@10 | MRR | |
|---|---|---|---|---|
| engine-nokw, 18 English queries, phase 4 (`engine-en.md`) | 0.833 | 0.917 | 0.595 | |
| engine-nokw, phase 5 (`engine-phase5.md`) | 0.833 | 0.917 | 0.595 | no change |
| engine-kw, 4 queries, phase 4 | 1.000 | 1.000 | 0.583 | |
| engine-kw, phase 5 | 1.000 | 1.000 | 0.708 | +0.125 (4 queries) |
| Sonnet + MCP quick, phase 4 (`sonnet-mcp-quick.md`) | 0.900 | 1.000 | 0.758 | |
| Sonnet + MCP quick, phase 5 (`sonnet-mcp-phase5-quick.md`) | 0.900 | 1.000 | 0.768 | 10 runs, $0.85, 0 errors, 1 hallucinated path (phase 4: 0) |
| engine, phase 5b (client methods; `engine-phase5b.md`) nokw / kw | 0.833 / 1.000 | 0.917 / 1.000 | 0.595 / 0.708 | identical to phase 5 |
| Sonnet + MCP quick, phase 5b (`sonnet-mcp-phase5b-quick.md`) | 0.850 | 0.950 | 0.846 | 10 runs, $0.85, 0 errors, 0 hallucinated. R@10 1.000 -> 0.950: one code query. Engine-direct results are unchanged, so this is Sonnet run-to-run variance; not investigated |

Finding while tuning: the first version matched every query word (4+ letters) against symbol names, which hurt (MRR 0.595 -> 0.498): plain words like `file`, `service`, `converter` hit classes of that name and pushed the right chunks down. The symbol list now uses only identifier-shaped words of the query (camelCase, snake_case) plus all keywords (exact and prefix); on the 18 queries without keywords it therefore adds nothing (no identifier in them), it only helps when the caller passes identifiers. The Sonnet quick set is saturated, so it cannot show gains.

## Index cost (full reindex of the 4 repos, no embeddings, same machine, 2 runs each)
| | time | index.db |
|---|---|---|
| graph extraction off (phase 4 behaviour) | 1.1 - 1.2 s | 2.72 MB |
| phase 5 (with client methods) | 1.8-1.9 s | 5.44 MB |

## Other changes found on the way
- Schema upgrade race: when `SCHEMA_VERSION` changed, the indexer and embedder threads both rebuilt the tables at start-up; the loser crashed or its repos failed with `no such table`. `ensure_schema` now rebuilds inside one `BEGIN IMMEDIATE` transaction, so the second thread waits and finds the schema current (verified by a v5 -> v6 upgrade of the live index: no errors). Schema is now v6 (client methods) - the first, `except`-based fix was not enough.
- `ingest/chunk/code.py`: `_parser` renamed `parser` (graph extraction reuses the cached parser).
