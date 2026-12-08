## Why

Claude Code finds context with grep/glob/read only. That works when the agent knows which identifier to grep, but fails or burns many turns when (a) the query is natural language rather than an identifier, (b) the right keyword is unknown ("where is refund handled"), (c) the answer spans several microservice repos (who calls `POST /refunds`), or (d) the knowledge lives in docx/pdf/OpenAPI files that grep cannot read well. Existing engines either call external APIs (vibervn-context-engine uses Voyage AI and is non-commercial licensed; claude-context targets Milvus/Zilliz Cloud) or are proprietary (Augment, Cursor). We need a fully local engine that runs on a CPU-only 32 GB machine.

## What Changes

The work is delivered in gated phases (0–8). Each phase runs end to end and must pass its gate (measured on the project's own gold query set) before the next phase starts.

- Phase 0: evaluation harness — gold query set format, scoring (Recall@5/10, MRR, line overlap, latency, tokens), baseline runner for plain Claude Code (Sonnet and Opus), engine-direct runner.
- Phase 1: long-lived local daemon serving MCP over streamable HTTP; repo registry; file walk with junk/generated filter; single SQLite store with FTS5 BM25 over whole files; line localisation by term density; `search` and `index_status` tools.
- Phase 2: tree-sitter parsing and AST-based chunking for code; heading-based chunking for Markdown; per-endpoint chunking for OpenAPI; per-chunk metadata.
- Phase 3: incremental updates (stat polling + content hash), per-file transactions, crash-safe resume.
- Phase 4: local ONNX embeddings (CPU default, CUDA optional), in-RAM int8 vector search, RRF fusion with BM25; model chosen by measured bake-off.
- Phase 5: symbol table and edges (import, call, inheritance) per repo; cross-service edges via HTTP routes (OpenAPI + framework decorators) matched to client URL literals; `related` tool.
- Phase 6: docx and pdf ingestion with section-based chunking.
- Phase 7: ranking and context assembly — fusion weights, optional local reranker (only if measured gain), dedup, output budget.
- Phase 8: packaging (`uv tool install`), model download command, resource limits for both target machines, operator docs.

## Capabilities

### New Capabilities
- `eval-harness`: gold query set, scoring, baseline (plain Claude Code) and engine-direct runners, batched execution with resume.
- `repo-indexing`: repo registry, file walk and filtering, SQLite store, incremental update, index status.
- `code-chunking`: language detection, tree-sitter AST chunking, Markdown and OpenAPI chunking, fallback chunking.
- `hybrid-retrieval`: BM25 lexical search, local semantic search, rank fusion, optional rerank, result assembly and line localisation.
- `code-graph`: symbols, intra-repo edges, cross-service route/client edges, graph queries.
- `document-ingestion`: docx and pdf text extraction and section chunking.
- `mcp-server`: daemon process, MCP tools (`search`, `related`, `index_status`), input validation, error contract, CLI.

### Modified Capabilities
<!-- none: no existing specs -->

## Impact

- New Python 3.14 package `context_engine` (replaces the hello-world `main`), new `eval/` directory.
- New dependencies (added per phase, only when that phase starts): `mcp` 2.x, `uvicorn`, `starlette` (via mcp); `tree-sitter`, `tree-sitter-language-pack` (phase 2); `numpy`, `onnxruntime` and/or `fastembed` (phase 4); `pyyaml` (phase 2, OpenAPI YAML); `python-docx`, `pypdf` (phase 6).
- Local data directory `~/.context-engine/` (index DB, downloaded models).
- Claude Code registration: `claude mcp add --transport http context-engine http://127.0.0.1:6700/mcp`.
- Baseline evaluation consumes Claude usage (≈600 `claude -p` sessions), run in batches of 20 with manual continue.
