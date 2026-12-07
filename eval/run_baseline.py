"""Run gold queries through plain `claude -p`. Resumable, append-only, batches of 20.
Usage: run_baseline.py --corpus ROOT [--gold F] [--name baseline] [--models sonnet,opus] [--runs 3]"""
import argparse, json, subprocess, sys, time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent))
import gold as goldmod

HERE = Path(__file__).parent
PROMPT = ("Find the files in this codebase most relevant to the following question. "
          "Answer with at most 10 file paths, one per line, most relevant first, "
          "relative to the current directory, and nothing else.\n\nQuestion: ")
BATCH = 20


def run_one(q, model, corpus):
    t0 = time.time()
    rec = {"id": q["id"], "model": model, "duration": None, "exit_code": None, "raw": None, "error": None}
    cmd = ["claude", "-p", PROMPT + q["query"], "--model", model, "--max-turns", "20",
           "--output-format", "json", "--strict-mcp-config", "--mcp-config", str(HERE / "empty-mcp.json")]
    try:
        p = subprocess.run(cmd, cwd=corpus, capture_output=True, text=True, timeout=300)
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
    ap.add_argument("--name", default="baseline")
    ap.add_argument("--models", default="sonnet,opus")
    ap.add_argument("--runs", type=int, default=3)
    a = ap.parse_args()
    try:
        queries = goldmod.load(a.gold, a.corpus)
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
                    rec = run_one(q, m, a.corpus)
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
