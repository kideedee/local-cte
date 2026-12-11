# context-engine eval

Scores any context-engine implementation (branches `master` (Python), `rust`) over MCP HTTP with the same gold sets. No engine code here.

Setup: `uv sync` (Python >= 3.14).

## Score an implementation

1. Start its daemon (port 6700 by default) with the repos registered and the index fully built (`index_status`: `semantic` = `ready`, `indexing` = false).
2. Run the gold queries; `--label` is written to every record as `impl`:

```bash
uv run python run_engine.py --label <impl> --gold gold.jsonl --out results/<impl>-<set>.jsonl
uv run python run_routes.py --label <impl> --out results/<impl>-routes.md   # `related` tool, optional
```

3. Score (the corpus is the folder that holds the repos):

```bash
uv run python score.py results/<impl>-<set>.jsonl --gold gold.jsonl --corpus /path/to/corpus
```

Gold sets: `gold.jsonl` (complaint), `gold-smartport-repos.jsonl` / `gold-smartport.jsonl` (smartport, 15 repos separately or as one repo).
Past results are in `results/` (`results/SUMMARY.md`); records without `impl` are Python results.

`tune.py` (offline weight tuning, imports the Python engine in-process) needs `--python-src <Python clone>/src` and the engine's dependencies installed in the environment that runs it.
