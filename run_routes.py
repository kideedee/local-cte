"""Phase-5 gate: score the `related` tool on hand-made route answers. Usage: run_routes.py [--routes routes.jsonl] [--url U] [--out results/phase5-routes.md] [--label NAME]
Each line of the sample file: {route, repo, handlers:[[repo,path,line]], clients:[[repo,path,line]]}; a location is right when repo, path and line equal.
Precision / recall are micro-averaged over every handler and client location (per route and in total); a route with no expected and no
returned locations counts as a perfect answer."""
import argparse, asyncio, json, sys
from pathlib import Path
from mcp import Client


async def ask(url, items):
    out = []
    async with Client(url) as c:
        for it in items:
            r = await c.call_tool("related", {"repo": it["repo"], "route": it["route"]})
            out.append(r.structured_content or json.loads(r.content[0].text))
    return out


def loc(x):
    return (x["repo"], x["path"], x["line"])


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--routes", default="routes.jsonl")
    ap.add_argument("--url", default="http://127.0.0.1:6700/mcp")
    ap.add_argument("--out", default="results/phase5-routes.md")
    ap.add_argument("--label", default="python", help="implementation name, written to the report header")
    a = ap.parse_args()
    items = [json.loads(l) for l in Path(a.routes).read_text().splitlines() if l.strip()]
    try:
        got = asyncio.run(ask(a.url, items))
    except Exception as e:
        sys.exit(f"cannot reach engine at {a.url} ({type(e).__name__}): start context-engine serve")
    rows, tp = [], [0, 0, 0]  # correct, returned, expected
    for it, g in zip(items, got):
        exp = {("h", *map(str, x[:2]), x[2]) for x in it["handlers"]} | {("c", *map(str, x[:2]), x[2]) for x in it["clients"]}
        have = {("h", *loc(x)) for x in g["handlers"]} | {("c", *loc(x)) for x in g["clients"]}
        ok = exp & have
        p = len(ok) / len(have) if have else 1.0
        r = len(ok) / len(exp) if exp else 1.0
        tp[0] += len(ok); tp[1] += len(have); tp[2] += len(exp)
        miss, extra = sorted(exp - have), sorted(have - exp)
        verdict = "OK" if not miss and not extra else "FAIL"
        short = lambda s: [f"{k}:{p.rsplit('/', 1)[-1]}:{l}" for k, _, p, l in s]
        rows.append((it["route"], it["repo"], f"{len(it['handlers'])}h {len(it['clients'])}c", f"{len(g['handlers'])}h {len(g['clients'])}c",
                     p, r, verdict, short(miss), short(extra)))
    P, R = tp[0] / tp[1] if tp[1] else 1.0, tp[0] / tp[2] if tp[2] else 1.0
    md = [f"impl: {a.label}", "", "| route | repo | expected | found | precision | recall | verdict | missing | extra |", "|---|---|---|---|---|---|---|---|---|"]
    md += [f"| `{r[0]}` | {r[1]} | {r[2]} | {r[3]} | {r[4]:.2f} | {r[5]:.2f} | {r[6]} | {', '.join(r[7]) or '-'} | {', '.join(r[8]) or '-'} |" for r in rows]
    md.append(f"| **total ({len(rows)} routes)** | | {tp[2]} locations | {tp[1]} | **{P:.3f}** | **{R:.3f}** | {'PASS' if P >= .8 and R >= .8 else 'FAIL'} | | |")
    Path(a.out).write_text("\n".join(md) + "\n")
    print("\n".join(md))


if __name__ == "__main__":
    main()
