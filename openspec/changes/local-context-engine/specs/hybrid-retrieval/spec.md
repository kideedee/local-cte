## ADDED Requirements

### Requirement: Lexical search
The engine SHALL search an FTS5 index over columns `path`, `body` and `idents` (identifier sub-words) with tokenizer `unicode61 remove_diacritics 2` and BM25 weights path 2.0, body 1.0, idents 0.5. Query tokens come from `query` and `keywords`; identifiers are additionally split into sub-words; every token is quoted so FTS5 operators in user text are never interpreted.

#### Scenario: Identifier split match
- **WHEN** the query keyword is `refund` and a file defines `getRefundById`
- **THEN** that file is a lexical candidate

#### Scenario: Vietnamese words are not indexed
- **WHEN** a Java file contains `log.error("Lỗi xử lý đơn", e)`
- **THEN** words with Vietnamese letters ("Lỗi", "xử", "lý", "đơn") are dropped from the indexed and embedded text while `log.error` and `e` stay searchable

#### Scenario: Operator characters in query
- **WHEN** the query is `NOT "a" OR (b*`
- **THEN** the search runs without an FTS5 syntax error

### Requirement: Line localisation for whole-file units
In phase 1 the engine SHALL report, for each file hit, the 40-line window with the most distinct query-token hits (earliest on tie) as `start_line`/`end_line`, and up to 3 hit lines (each ≤200 chars) as snippet.

#### Scenario: Hit in middle of file
- **WHEN** query tokens occur only on lines 210–215 of a 600-line file
- **THEN** the result's range includes lines 210–215 and spans at most 40 lines

### Requirement: Local semantic search
From phase 4, the engine SHALL embed chunks and queries with a locally stored ONNX model (licence MIT/Apache/BSD), store int8 vectors in SQLite, hold them in one in-memory matrix, and return the top-100 by dot product. No network call MAY be made at query or index time.

#### Scenario: Cross-language match
- **WHEN** the query is "xử lý hoàn tiền" with no keywords and the code contains `RefundService.process`
- **THEN** the semantic list contains that chunk (verified via gold-set metrics, not asserted per query)

#### Scenario: Model missing
- **WHEN** model files are absent
- **THEN** search returns lexical results with `status.semantic = "unavailable"`

#### Scenario: Embedding still in progress
- **WHEN** some chunks have `embedded = 0`
- **THEN** search uses vectors that exist and reports `status.semantic = "building"`

### Requirement: Content-addressed embedding cache
Vectors SHALL be stored in `~/.context-engine/embed-cache.db`, keyed by sha1(model_id + `repo/path` + symbol + chunk text), separate from `index.db`. Only chunks whose key is missing MUST be queued for embedding. Entries unused for more than 30 days MUST be pruned at daemon start.

#### Scenario: Edit one method
- **WHEN** one method of a file is edited and the file is re-indexed
- **THEN** only that chunk is queued for embedding

#### Scenario: Branch switch back
- **WHEN** files change on a branch switch and are restored by switching back
- **THEN** no chunk is re-embedded

#### Scenario: Schema rebuild
- **WHEN** `index.db` is rebuilt after a schema version bump
- **THEN** existing cached vectors are reused and no chunk with a cached key is embedded again

### Requirement: Rank fusion
Result lists (lexical top-100, semantic top-100, symbol matches top-50 when available) SHALL be fused by Reciprocal Rank Fusion with k = 60. Each result's `why` MUST list the contributing signals (e.g. `bm25`, `vec`, `symbol:RefundService`, `route:POST /refunds`).

#### Scenario: Both layers agree
- **WHEN** a chunk is rank 1 in lexical and rank 3 in semantic
- **THEN** its fused score is 1/61 + 1/63 and `why` contains `bm25` and `vec`

### Requirement: Result assembly
The engine SHALL group results by file (best chunk represents the file, at most 3 chunks per file), honour filters `repos`, `langs`, `path_glob`, `kind`, return at most `k` files, and keep the serialized response ≤16,000 characters by dropping results from the tail.

#### Scenario: Budget cut
- **WHEN** 10 results would serialize to 20,000 characters
- **THEN** trailing results are dropped until ≤16,000 characters and `truncated: true` is set

### Requirement: Optional reranker
A local cross-encoder reranker over the top-20 fused chunks SHALL be configurable (`rerank = true|false`) and MUST default to false unless the phase-7 gate shows MRR +3 points with p95 ≤ 3 s.

#### Scenario: Rerank disabled
- **WHEN** `rerank = false`
- **THEN** no reranker model is loaded
