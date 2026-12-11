"""Run gold queries against the engine daemon over MCP HTTP. Usage: run_engine.py --gold F --out R.jsonl [--url U] [--k 10] [--label NAME]
Writes one record per (query, variant): {id, model, run, duration, error, impl, results:[{repo,path,lines}]}, same format score.py reads.
Variants: engine-nokw (query only) for all queries, engine-kw (query + gold keywords) for queries that have keywords."""
import argparse, asyncio, json, sys, time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent))
import gold as goldmod
from mcp import Client


async def run(golds, url, k, label):
    out = []
    try:
        async with Client(url) as c:
            for g in golds:
                for variant, kw in (("engine-nokw", None), ("engine-kw", g.get("keywords"))):
                    if variant == "engine-kw" and not kw:
                        continue
                    rec = {"id": g["id"], "model": variant, "run": 1, "error": None, "impl": label}
                    t = time.time()
                    try:
                        r = await c.call_tool("search", {"query": g["query"], "keywords": kw or [], "k": k})
                        if r.is_error:
                            rec["error"] = r.content[0].text
                        else:
                            rec["results"] = [{"repo": x["repo"], "path": x["path"], "lines": [x["start_line"], x["end_line"]]}
                                              for x in (r.structured_content or json.loads(r.content[0].text))["results"]]
                    except Exception as e:
                        rec["error"] = f"{type(e).__name__}: {e}"
                    rec["duration"] = time.time() - t
                    out.append(rec)
    except Exception as e:
        if not out:
            sys.exit(f"cannot reach engine at {url} ({type(e).__name__}): start context-engine serve")
        raise
    return out


if __name__ == "__main__":
    ap = argparse.ArgumentParser()
    ap.add_argument("--gold", default="gold.jsonl")
    ap.add_argument("--out", required=True)
    ap.add_argument("--url", default="http://127.0.0.1:6700/mcp")
    ap.add_argument("--corpus", help="corpus root for validating gold paths (omit to skip existence check)")
    ap.add_argument("--k", type=int, default=10)
    ap.add_argument("--label", default="python", help="implementation name, written to each record as `impl`")
    ap.add_argument("--quick", action="store_true", help="only the QUICK gate subset of gold")
    a = ap.parse_args()
    golds = goldmod.load(a.gold, a.corpus, quick=a.quick)
    recs = asyncio.run(run(golds, a.url, a.k, a.label))
    Path(a.out).write_text("".join(json.dumps(r, ensure_ascii=False) + "\n" for r in recs))
    print(f"{len(recs)} runs, {sum(bool(r['error']) for r in recs)} errors -> {a.out}")
