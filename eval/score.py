"""Score a results .jsonl against gold. Usage: score.py RESULTS.jsonl --gold F --corpus ROOT | score.py --selfcheck
Run record: {id, model, run, duration, error, raw} (claude -p) or {..., results:[{repo,path,lines?}]} (engine)."""
import argparse, json, os, statistics, sys
from collections import defaultdict
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent))
import gold as goldmod


def parse_items(rec, corpus):
    """Ranked [(relpath, lines|None)] from a run record; absolute paths made relative to corpus."""
    if rec.get("results") is not None:
        raw = [(f"{x['repo']}/{x['path']}", x.get("lines")) for x in rec["results"]]
    else:
        text = (rec.get("raw") or {}).get("result") or ""
        raw = [(l.strip().strip("`*-• ").strip(), None) for l in text.splitlines() if l.strip()]
        raw = [(p, ln) for p, ln in raw if " " not in p and ("/" in p or "." in p)]  # prose lines are not paths
    out = []
    for p, ln in raw:
        if p.startswith(corpus.rstrip("/") + "/"):
            p = p[len(corpus.rstrip("/")) + 1:]
        p = p.lstrip("./") if p.startswith("./") else p
        out.append((p, ln))
    return out


def score_run(rec, g, corpus, exists, repos=()):
    """Metrics for one run. exists(relpath)->bool; repos: top-level repo dirs of the corpus, used to add the repo
    a path is missing when Claude answered from inside one repo (the path must exist under exactly one of them)."""
    gold_files = {f"{a['repo']}/{a['path']}" for a in g["answers"]}
    m = {"error": bool(rec.get("error")), "halluc": 0, "r5": 0.0, "r10": 0.0, "rr": 0.0,
         "lines_total": 0, "lines_hit": 0, "has_lines": False}
    m["lines_total"] = sum(1 for a in g["answers"] if a.get("lines"))
    if m["error"]:
        return m
    seen, ranked = set(), []
    for p, ln in parse_items(rec, corpus):
        if not exists(p):
            owners = [r for r in repos if exists(f"{r}/{p}")]
            if len(owners) == 1:
                p = f"{owners[0]}/{p}"
        # nested copy of a top-level repo (complaint/express-common/X == express-common/X): count as the top-level file
        parts = p.split("/", 1)
        if len(parts) == 2 and "/" in parts[1] and exists(parts[1]):
            p = parts[1]
        if p in seen:
            continue
        seen.add(p)
        if not exists(p):
            m["halluc"] += 1
            continue
        ranked.append((p, ln))
    paths = [p for p, _ in ranked]
    m["r5"] = len(gold_files & set(paths[:5])) / len(gold_files)
    m["r10"] = len(gold_files & set(paths[:10])) / len(gold_files)
    m["rr"] = next((1 / i for i, p in enumerate(paths, 1) if p in gold_files), 0.0)
    m["has_lines"] = any(ln for _, ln in ranked)
    for a in g["answers"]:
        if not a.get("lines"):
            continue
        s, e = a["lines"]
        if any(p == f"{a['repo']}/{a['path']}" and ln and ln[0] <= e and s <= ln[1] for p, ln in ranked):
            m["lines_hit"] += 1
    return m


def usage(rec):
    """(uncached input, output, cost, turns, cache-read input, cache-write input) tokens of a Claude run.
    Most of what Claude reads arrives as cache reads, so token totals must include both cache columns."""
    raw = rec.get("raw") or {}
    mu = list((raw.get("modelUsage") or {}).values())
    tok = lambda k: sum(u.get(k, 0) for u in mu)
    return (tok("inputTokens"), tok("outputTokens"), raw.get("total_cost_usd") or 0.0, raw.get("num_turns") or 0,
            tok("cacheReadInputTokens"), tok("cacheCreationInputTokens"))


def pct(xs, q):
    if not xs:
        return None
    xs = sorted(xs)
    return xs[min(len(xs) - 1, round(q * (len(xs) - 1)))]


def aggregate(rows):
    """rows: [(rec, metrics)] -> summary dict."""
    n = len(rows)
    mean = lambda f: sum(f(r, m) for r, m in rows) / n
    lt = sum(m["lines_total"] for _, m in rows if m["has_lines"])
    d = [r["duration"] for r, _ in rows if r.get("duration") is not None]
    return {"runs": n, "recall5": mean(lambda r, m: m["r5"]), "recall10": mean(lambda r, m: m["r10"]),
            "mrr": mean(lambda r, m: m["rr"]),
            "line_overlap": (sum(m["lines_hit"] for _, m in rows if m["has_lines"]) / lt) if lt else None,
            "lat_p50": pct(d, .5), "lat_p95": pct(d, .95),
            "in_tok": mean(lambda r, m: usage(r)[0]), "out_tok": mean(lambda r, m: usage(r)[1]),
            "cache_read_tok": mean(lambda r, m: usage(r)[4]), "cache_write_tok": mean(lambda r, m: usage(r)[5]),
            "total_tok": mean(lambda r, m: (lambda u: u[0] + u[1] + u[4] + u[5])(usage(r))),
            "cost": mean(lambda r, m: usage(r)[2]), "turns": mean(lambda r, m: usage(r)[3]),
            "errors": sum(m["error"] for _, m in rows), "halluc": sum(m["halluc"] for _, m in rows)}


def summarize(recs, golds, corpus, exists, repos=()):
    groups = defaultdict(list)
    for r in recs:
        g = golds[r["id"]]
        row = (r, score_run(r, g, corpus, exists, repos))
        for key in ("all", f"lang={g['lang']}", f"kind={g['kind']}"):
            groups[(r["model"], key)].append(row)
    return {f"{m}|{k}": aggregate(v) for (m, k), v in sorted(groups.items())}


def table(s):
    f = lambda v, p=3: "-" if v is None else f"{v:.{p}f}"
    out = ["| model | subset | runs | R@5 | R@10 | MRR | line | p50 s | p95 s | in tok | cache rd tok | cache wr tok | out tok | total tok | cost $ | turns | err | halluc |",
           "|" + "---|" * 18]
    for k, a in s.items():
        m, sub = k.split("|")
        out.append(f"| {m} | {sub} | {a['runs']} | {f(a['recall5'])} | {f(a['recall10'])} | {f(a['mrr'])} | {f(a['line_overlap'])} "
                   f"| {f(a['lat_p50'], 1)} | {f(a['lat_p95'], 1)} | {a['in_tok']:.0f} | {a['cache_read_tok']:.0f} | {a['cache_write_tok']:.0f} "
                   f"| {a['out_tok']:.0f} | {a['total_tok']:.0f} | {a['cost']:.3f} "
                   f"| {a['turns']:.1f} | {a['errors']} | {a['halluc']} |")
    return "\n".join(out)


def selfcheck():
    g = {"id": "q", "lang": "en", "kind": "code",
         "answers": [{"repo": "a", "path": "x.py", "lines": [10, 20]}, {"repo": "a", "path": "y.py"}]}
    real = {"a/x.py", "a/y.py", "a/z.py", "b/w.py"}
    ex = real.__contains__
    run = lambda text, **kw: score_run({"raw": {"result": text}, **kw}, g, "/c", ex)
    m = run("a/x.py\na/y.py")                       # perfect
    assert (m["r5"], m["r10"], m["rr"], m["halluc"]) == (1, 1, 1, 0), m
    m = run("")                                      # empty
    assert (m["r5"], m["r10"], m["rr"], m["halluc"], m["error"]) == (0, 0, 0, 0, False), m
    m = run("a/z.py\na/y.py")                        # partial: 1 of 2, rank 2
    assert (m["r5"], m["rr"]) == (0.5, 0.5), m
    m = run("a/x.py\n/c/a/x.py\n- `a/x.py`")         # duplicates incl. absolute/bullet forms
    assert (m["r5"], m["rr"], m["halluc"]) == (0.5, 1, 0), m
    m = run("foo/bar.py\na/y.py")                    # hallucinated dropped, not ranked
    assert (m["halluc"], m["rr"]) == (1, 1), m
    m = run("r/a/x.py\na/x.py")                    # nested copy collapses to top-level, then dedupes
    assert (m["r5"], m["rr"], m["halluc"]) == (0.5, 1, 0), m
    m = run("The files are:\na/x.py\nsee above")    # prose lines are neither ranked nor hallucinations
    assert (m["rr"], m["halluc"]) == (1, 0), m
    rr = lambda text: score_run({"raw": {"result": text}}, g, "/c", ex, ["a", "b"])
    m = rr("y.py\nw.py")                            # answered from inside repo a: y.py exists only as a/y.py
    assert (m["r5"], m["rr"], m["halluc"]) == (0.5, 1, 0), m
    real.add("b/y.py"); m = rr("y.py"); real.discard("b/y.py")  # in two repos: ambiguous, stays a hallucination
    assert (m["rr"], m["halluc"]) == (0, 1), m
    m = run("a/x.py", error="timeout")               # error -> recall 0
    assert (m["error"], m["r10"], m["rr"]) == (True, 0, 0), m
    m = score_run({"results": [{"repo": "a", "path": "x.py", "lines": [15, 30]}]}, g, "/c", ex)  # engine, line overlap
    assert (m["lines_hit"], m["lines_total"], m["has_lines"]) == (1, 1, True), m
    m = score_run({"results": [{"repo": "a", "path": "x.py", "lines": [21, 30]}]}, g, "/c", ex)
    assert m["lines_hit"] == 0, m
    rows = [({"duration": 1, "raw": {"total_cost_usd": 1, "num_turns": 2, "modelUsage": {"m": {"inputTokens": 10, "outputTokens": 5, "cacheReadInputTokens": 100, "cacheCreationInputTokens": 20}}}},
             run("a/x.py\na/y.py")), ({"duration": 3, "error": "timeout"}, run("", error="timeout"))]
    a = aggregate(rows)
    assert (a["recall10"], a["errors"], a["in_tok"], a["cost"], a["turns"]) == (0.5, 1, 5, 0.5, 1), a
    assert (a["cache_read_tok"], a["cache_write_tok"], a["total_tok"]) == (50, 10, 67.5), a  # all token kinds, per run
    assert pct([1, 2, 3, 4], .5) in (2, 3) and pct([], .5) is None
    print("selfcheck ok")


if __name__ == "__main__":
    ap = argparse.ArgumentParser()
    ap.add_argument("results", nargs="?")
    ap.add_argument("--gold")
    ap.add_argument("--corpus")
    ap.add_argument("--selfcheck", action="store_true")
    a = ap.parse_args()
    if a.selfcheck:
        selfcheck()
        sys.exit()
    if not (a.results and a.gold and a.corpus):
        sys.exit("need RESULTS --gold F --corpus ROOT")
    try:
        golds = {g["id"]: g for g in goldmod.load(a.gold, a.corpus)}
    except ValueError as e:
        sys.exit(f"{a.gold}: {e}")
    recs = [json.loads(l) for l in Path(a.results).read_text().splitlines() if l.strip()]
    repos = [d for d in os.listdir(a.corpus) if os.path.isdir(os.path.join(a.corpus, d))]
    s = summarize(recs, golds, a.corpus, lambda p: os.path.isfile(os.path.join(a.corpus, p)), repos)
    Path(a.results).with_suffix(".score.json").write_text(json.dumps(s, indent=1))
    print(table(s))
