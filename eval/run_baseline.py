"""Run gold queries through plain `claude -p`. Resumable, append-only, batches of 20.
Default is the quick gate run: 10 QUICK queries x sonnet x 1 run -> results/baseline-quick.jsonl.
--mcp gives Claude only the context-engine MCP server (eval/engine-mcp.json) -> results/sonnet-mcp-quick.jsonl.
--full runs every gold query x sonnet,opus x 3 runs -> results/baseline.jsonl (only when asked).
Usage: run_baseline.py --corpus ROOT [--full] [--mcp [--mcp-config F]] [--gold F] [--name N] [--models M,..] [--runs R]"""
import argparse, json, subprocess, sys, time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent))
import gold as goldmod

HERE = Path(__file__).parent
PROMPT = ("Find the files in this codebase most relevant to the following question. "
          "Answer with at most 10 file paths, one per line, most relevant first, "
          "relative to the directory you started in (keep the leading folder name even after a cd), and nothing else.\n\nQuestion: ")
# search returns repo and path separately; answers must stay relative to the corpus root
MCP_HINT = "Search results give `repo` and `path` separately: write each answer as <repo>/<path>.\n"
BATCH = 20


def run_one(q, model, corpus, mcp=False, mcp_config=HERE / "engine-mcp.json"):
    t0 = time.time()
    rec = {"id": q["id"], "model": model, "duration": None, "exit_code": None, "raw": None, "error": None}
    cmd = ["claude", "-p", PROMPT.replace("\n\nQuestion: ", "\n" + (MCP_HINT if mcp else "") + "\nQuestion: ") + q["query"], "--model", model, "--max-turns", "20",
           "--output-format", "json", "--strict-mcp-config", "--mcp-config", str(mcp_config if mcp else HERE / "empty-mcp.json")]
    if mcp:
        cmd += ["--allowedTools", "mcp__context-engine"]
    try:
        p = subprocess.run(cmd, cwd=corpus, capture_output=True, text=True, timeout=300, stdin=subprocess.DEVNULL)  # never inherit the batch prompt's stdin
        rec["exit_code"] = p.returncode
        if p.returncode != 0:
            # claude -p reports API errors (rate limit, overload) in stdout JSON, not stderr
            rec["error"] = f"exit {p.returncode}: {p.stderr[-500:]} {p.stdout[-500:]}".strip()
        else:
            try:
                rec["raw"] = json.loads(p.stdout)
            except json.JSONDecodeError:
                rec["error"] = f"bad json: {p.stdout[-300:]}"
    except subprocess.TimeoutExpired:
        rec["error"] = "timeout"
    rec["duration"] = time.time() - t0
    return rec


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--corpus", required=True)
    ap.add_argument("--gold", default=str(HERE / "gold.jsonl"))
    ap.add_argument("--full", action="store_true", help="full baseline: all queries, sonnet+opus, 3 runs")
    ap.add_argument("--mcp", action="store_true", help="give Claude the context-engine MCP server (daemon must be running)")
    ap.add_argument("--mcp-config", default=str(HERE / "engine-mcp.json"), help="MCP config for --mcp (another daemon / port)")
    ap.add_argument("--name")
    ap.add_argument("--models")
    ap.add_argument("--runs", type=int)
    a = ap.parse_args()
    a.name = a.name or ("sonnet-mcp" if a.mcp else "baseline") + ("" if a.full else "-quick")
    a.models = a.models or ("sonnet,opus" if a.full else "sonnet")
    a.runs = a.runs or (3 if a.full else 1)
    try:
        queries = goldmod.load(a.gold, a.corpus, quick=not a.full)
    except ValueError as e:
        sys.exit(f"{a.gold}: {e}")
    out = HERE / "results" / f"{a.name}.jsonl"
    out.parent.mkdir(exist_ok=True)
    done = set()
    if out.exists():
        for l in out.read_text().splitlines():
            r = json.loads(l)
            done.add((r["id"], r["model"], r["run"]))
    # batch = 20 queries; each query runs all models x runs
    for b in range(0, len(queries), BATCH):
        n = errs = tin = tout = 0
        cost = 0.0
        for q in queries[b:b + BATCH]:
            for m in a.models.split(","):
                for r in range(1, a.runs + 1):
                    if (q["id"], m, r) in done:
                        continue
                    rec = run_one(q, m, a.corpus, a.mcp, a.mcp_config)
                    if "hit your" in (rec["error"] or ""):  # plan usage limit: not a result, stop so a rerun resumes here
                        sys.exit(f"usage limit reached, stopped before {q['id']} {m} run {r}: {rec['error'][-200:]}")
                    rec["run"] = r
                    with out.open("a") as f:
                        f.write(json.dumps(rec, ensure_ascii=False) + "\n")
                    n += 1
                    errs += bool(rec["error"])
                    raw = rec["raw"] or {}
                    cost += raw.get("total_cost_usd") or 0
                    for u in (raw.get("modelUsage") or {}).values():
                        tin += u.get("inputTokens", 0)
                        tout += u.get("outputTokens", 0)
        print(f"batch {b // BATCH + 1}: runs={n} errors={errs} in_tokens={tin} out_tokens={tout} cost=${cost:.2f}")
        if b + BATCH < len(queries) and input("Enter to continue, q to stop: ").strip().lower() == "q":
            break


if __name__ == "__main__":
    main()
