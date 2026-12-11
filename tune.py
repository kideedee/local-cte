"""Offline tuning of BM25 column weights and RRF list weights against the gold set, in-process (no daemon).
Usage: tune.py --corpus ROOT --python-src PATH_TO_PYTHON_CLONE/src. Prints per-setting R@5/R@10/MRR for full, quick, q0xx, q1xx and per kind (query-only and with keywords)."""
import argparse, itertools, sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent))
import gold as goldmod

_memo: dict = {}


def memo(mod, name):
    f = getattr(mod, name)
    def w(db, *a):
        k = (mod.__name__, name, repr(a))
        if k not in _memo:
            _memo[k] = f(db, *a)
        return _memo[k]
    setattr(mod, name, w)


def evaluate(db, paths, golds):
    rows = []
    for g in golds:
        files = {(a["repo"], a["path"]) for a in g["answers"]}
        for variant, kw in (("nokw", None), ("kw", g.get("keywords"))):
            if variant == "kw" and not kw:
                continue
            res = fusion.search(db, paths, g["query"], kw, None, None, None, None, 10)
            seen = list(dict.fromkeys((r["repo"], r["path"]) for r in res))
            rank = next((i for i, f in enumerate(seen, 1) if f in files), 0)
            rows.append((g["id"], g["kind"], variant, rank))
    return rows


def agg(rows, pred):
    r = [x for x in rows if pred(x)]
    if not r:
        return "-"
    n = len(r)
    return f"{sum(0 < x[3] <= 5 for x in r) / n:.3f}/{sum(x[3] > 0 for x in r) / n:.3f}/{sum(1 / x[3] if x[3] else 0 for x in r) / n:.3f}"


def report(name, rows):
    q = goldmod.QUICK
    cols = {"full": lambda x: x[2] == "nokw", "quick": lambda x: x[2] == "nokw" and x[0] in q,
            "q0xx": lambda x: x[2] == "nokw" and x[0] < "q100", "q1xx": lambda x: x[2] == "nokw" and x[0] >= "q100",
            "code": lambda x: x[2] == "nokw" and x[1] == "code", "api": lambda x: x[2] == "nokw" and x[1] == "api", "kw": lambda x: x[2] == "kw"}
    print(f"{name:34s}" + " ".join(f"{k}={agg(rows, p)}" for k, p in cols.items()), flush=True)


if __name__ == "__main__":
    ap = argparse.ArgumentParser()
    ap.add_argument("--corpus", required=True)
    ap.add_argument("--python-src", required=True, help="the `src` folder of the python-branch clone")
    a = ap.parse_args()
    if not (Path(a.python_src) / "context_engine" / "__init__.py").is_file():
        ap.error(f"--python-src: {a.python_src}/context_engine/__init__.py not found")
    sys.path.insert(0, a.python_src)
    from context_engine import config, store
    from context_engine.retrieve import fusion, semantic, symbol
    golds = goldmod.load(str(Path(__file__).parent / "gold.jsonl"), a.corpus)
    db = store.connect()
    paths = {r["name"]: r["path"] for r in config.load()["repos"]}
    memo(semantic, "hits"); memo(symbol, "hits")
    base_w, base_r = config.BM25_WEIGHTS, dict(config.RRF_WEIGHTS)
    print("cols: R@5/R@10/MRR")
    report("baseline", evaluate(db, paths, golds))
    for w in itertools.product((1, 2, 3), (0.5, 1, 2), (0.25, 0.5, 1, 2)):
        config.BM25_WEIGHTS = w
        report(f"bm25 weights {w}", evaluate(db, paths, golds))
    config.BM25_WEIGHTS = base_w
    for bm, vec, sym in itertools.product((0.5, 1, 1.5), (1, 1.5, 2), (0.5, 1, 1.5, 2)):
        config.RRF_WEIGHTS = {"bm25": bm, "vec": vec, "sym": sym}
        report(f"rrf bm25/vec/sym {bm}/{vec}/{sym}", evaluate(db, paths, golds))
