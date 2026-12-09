## ADDED Requirements

### Requirement: Gold query set format and validation
The system SHALL read gold queries from `eval/gold.jsonl`, one JSON object per line with fields `id` (unique string), `query` (non-empty string), `lang` (`en`; queries are English only), `kind` (`code`|`api`; documents are out of scope), `answers` (non-empty list of `{repo, path, lines?: [start, end]}`), and optional `keywords` (list of strings). Validation MUST fail the whole run, printing the 1-based line number and reason, when any line is invalid JSON, misses a field, has a duplicate `id`, an unknown `lang`/`kind`, `lines` with start > end, or an answer path that does not exist under the corpus root.

#### Scenario: Valid file
- **WHEN** every line satisfies the schema and all answer paths exist
- **THEN** the run proceeds with all queries loaded

#### Scenario: Duplicate id
- **WHEN** two lines share `id` "q7"
- **THEN** the run exits non-zero with a message naming the second line number and "duplicate id q7", and no results are written

#### Scenario: Missing answer file
- **WHEN** an answer references `payment-svc/src/refund.py` that does not exist under the corpus root
- **THEN** the run exits non-zero naming that line and path

### Requirement: Template gold file
The repository SHALL include `eval/gold.example.jsonl` with at least 5 example lines with `lang` en, covering `kind` values code and api.

#### Scenario: Template validates in schema-only mode
- **WHEN** the validator runs with `--schema-only` on the template
- **THEN** it reports no errors (path existence is not checked in schema-only mode)

### Requirement: Baseline runner for plain Claude Code
The system SHALL run each gold query through `claude -p` with a fixed prompt asking for up to 10 relevant file paths, one per line, most relevant first; using `--model <sonnet|opus>`, `--max-turns 20`, `--output-format json`, `--strict-mcp-config` with an empty MCP config, working directory = corpus root, and a 300-second timeout per run. Each query SHALL run 3 times per model.

#### Scenario: Successful run recorded
- **WHEN** a run finishes within 300 s
- **THEN** one line is appended to the results file containing query id, model, run number, the raw JSON output, wall-clock duration and exit code

#### Scenario: Timeout or CLI failure
- **WHEN** a run exceeds 300 s or exits non-zero
- **THEN** the line is recorded with `error` set to `timeout` or the exit code and stderr tail, the run is not retried, and scoring treats it as recall 0

### Requirement: Quick gate baseline
The baseline and engine runners SHALL support a quick mode over a fixed subset of 10 gold queries (`QUICK` in `eval/gold.py`: code and api queries chosen to include hard ones, so the subset is not saturated), run with Sonnet only, 1 run per query, written to `eval/results/baseline-quick.jsonl`. Quick mode is the default of `run_baseline.py`; the full baseline (all queries × sonnet, opus × 3 runs) runs only with `--full`, on explicit operator request. Phase gates compare against the quick baseline. Every gate SHALL use the Sonnet model for all Claude runs (plain and with the engine MCP server via `--mcp`); Opus is used only in the full baseline.

#### Scenario: Default run is quick
- **WHEN** the operator runs `run_baseline.py --corpus ROOT` without `--full`
- **THEN** exactly the 10 QUICK queries run once each with Sonnet and results go to `baseline-quick.jsonl`

#### Scenario: Quick id missing from gold
- **WHEN** a QUICK id does not exist in the gold file
- **THEN** loading fails with a message listing the missing ids

### Requirement: Batched, resumable execution
The baseline runner SHALL process queries in batches of 20. After each batch it MUST print completed runs, error count, and summed input tokens, output tokens and estimated cost, then wait for the operator to press Enter to continue or `q` to stop. On restart with the same results file, runs whose (id, model, run) already exist MUST be skipped.

#### Scenario: Operator stops after a batch
- **WHEN** the operator enters `q` after batch 2
- **THEN** the runner exits 0 with 40 queries' runs recorded

#### Scenario: Resume
- **WHEN** the runner is started again with the same results file
- **THEN** it starts from the first (id, model, run) not yet recorded

### Requirement: Engine-direct runner
The system SHALL run each gold query against the engine's `search` tool over MCP HTTP (passing gold `keywords` when present) and record returned results and latency, in the same results format as the baseline runner.

#### Scenario: Engine not running
- **WHEN** the daemon is not reachable on the configured port
- **THEN** the runner exits non-zero before running any query with a message telling the operator to start `context-engine serve`

### Requirement: Scoring
The scorer SHALL normalise returned paths (absolute paths made relative to the corpus root; first segment is the repo; duplicates removed keeping the first occurrence), drop paths that do not exist and count them as hallucinations, and compute per model and per `lang`/`kind` subset: file-level Recall@5, Recall@10, MRR, line-overlap rate (only answers with `lines`; overlap = at least one shared line), latency p50/p95, mean input/output tokens, mean cost, mean turns, error count and hallucination count. Output MUST be a markdown table on stdout and a JSON file next to the results file.

#### Scenario: Perfect answer
- **WHEN** the first returned path equals the only gold answer
- **THEN** Recall@5 = 1, Recall@10 = 1 and reciprocal rank = 1 for that run

#### Scenario: Hallucinated path
- **WHEN** a run returns `foo/bar.py` that does not exist
- **THEN** that path is excluded from ranking and the hallucination count increases by 1

### Requirement: Scorer self-check
`score.py --selfcheck` SHALL run assertions on built-in synthetic cases (perfect, empty output, partial match, duplicate paths, hallucinated path, error run) and exit non-zero on any failure.

#### Scenario: Self-check passes
- **WHEN** `uv run python eval/score.py --selfcheck` is executed on a correct scorer
- **THEN** it prints "selfcheck ok" and exits 0
