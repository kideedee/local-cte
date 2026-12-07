## ADDED Requirements

### Requirement: Daemon and transport
`context-engine serve` SHALL start one long-lived process that binds 127.0.0.1 on the configured port (default 6700) and serves MCP over streamable HTTP at `/mcp`, built on `mcp` 2.x `MCPServer` mounted in Starlette with the session manager entered in the app lifespan. The indexer MUST run in the same process on a background thread. Binding a non-loopback address MUST NOT be possible via config.

#### Scenario: Claude Code connects
- **WHEN** the operator runs `claude mcp add --transport http context-engine http://127.0.0.1:6700/mcp` and starts Claude Code
- **THEN** the tools `search` and `index_status` are listed and callable

#### Scenario: Port in use
- **WHEN** port 6700 is already bound
- **THEN** `serve` exits non-zero with "port 6700 in use; set port in config.toml"

### Requirement: search tool
The `search` tool SHALL accept `query` (string), `keywords` (list of strings, optional; its description MUST instruct the calling agent to supply likely English identifiers/terms), `repos`, `langs` (lists, optional), `path_glob` (optional), `kind` (`code`|`doc`|`api`, optional), `k` (1–50, default 10), and return `{results: [{repo, path, start_line, end_line, kind, score, why, snippet, locator?}], status: {indexing, stale, last_indexed_at, semantic}, truncated}`.

#### Scenario: Normal query
- **WHEN** Claude calls `search(query="chỗ xử lý hoàn tiền", keywords=["refund"])`
- **THEN** it receives ranked results with repo, path and line range for each

### Requirement: Input validation
The tool MUST raise `ToolError` naming the field when: both `query` and `keywords` are empty; `k` is outside 1–50; a name in `repos` is not registered (message lists registered names); `path_glob` is not a valid glob; `kind` is not one of the allowed values.

#### Scenario: Unknown repo
- **WHEN** `repos=["paymnt-svc"]`
- **THEN** a ToolError "unknown repo: paymnt-svc; known: payment-svc, order-svc" is returned

### Requirement: Non-blocking during indexing
Search SHALL never wait for indexing; it returns whatever is indexed with `status.indexing = true` while a scan or initial index is running and `status.stale = true` for repos in error.

#### Scenario: First start
- **WHEN** search is called 10 s after first start while indexing is at 20 %
- **THEN** results from already-indexed files are returned with `status.indexing = true`

### Requirement: index_status tool
`index_status` SHALL return per repo: file count, chunk count, embedded chunk count, last scan time, error (if any), and globally `unparsed_files` (path + reason, max 100 entries) and `semantic` state.

#### Scenario: Status during embedding
- **WHEN** 40 % of chunks are embedded
- **THEN** embedded/total counts reflect that and `semantic = "building"`

### Requirement: related tool
From phase 5, `related` SHALL accept either (`repo`, `symbol`) or (`repo`, `route` like `POST /refunds`) and return callers, callees, server handlers and clients as location lists.

#### Scenario: Unknown symbol
- **WHEN** the symbol is not in the index
- **THEN** an empty result with `found: false` is returned (not an error)

### Requirement: Internal errors
Unhandled exceptions inside a tool SHALL be logged with traceback to `~/.context-engine/daemon.log` and returned as `ToolError("internal error, see daemon.log")`; the daemon MUST keep serving.

#### Scenario: Corrupt row
- **WHEN** a search triggers an unexpected exception
- **THEN** the client receives the ToolError and the next search call succeeds

### Requirement: CLI
The CLI SHALL provide `serve`, `repo add|remove|list`, `reindex [<repo>|--all]`, `status`, and (phase 4+) `download-models`. `download-models` is the only command allowed to access the network.

#### Scenario: Offline after install
- **WHEN** the machine has no network after `download-models` completed
- **THEN** `serve`, indexing and search all work
