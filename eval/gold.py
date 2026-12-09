"""Gold loader/validator. Usage: gold.py [--schema-only] [--corpus ROOT] [FILE]"""
import json, sys, argparse
from pathlib import Path

LANGS = {"en"}  # queries are English only (vi / mix dropped)
KINDS = {"code", "api"}  # documents are not indexed (code-only scope)


def _check(o, seen, corpus):
    if not isinstance(o, dict):
        return "not an object"
    for f in ("id", "query", "lang", "kind", "answers"):
        if f not in o:
            return f"missing field {f}"
    if not isinstance(o["id"], str) or not o["id"]:
        return "id must be non-empty string"
    if o["id"] in seen:
        return f"duplicate id {o['id']}"
    if not isinstance(o["query"], str) or not o["query"].strip():
        return "query must be non-empty string"
    if o["lang"] not in LANGS:
        return f"unknown lang {o['lang']}"
    if o["kind"] not in KINDS:
        return f"unknown kind {o['kind']}"
    if "keywords" in o and not (isinstance(o["keywords"], list) and all(isinstance(k, str) for k in o["keywords"])):
        return "keywords must be list of strings"
    a = o["answers"]
    if not isinstance(a, list) or not a:
        return "answers must be non-empty list"
    for x in a:
        if not (isinstance(x, dict) and isinstance(x.get("repo"), str) and isinstance(x.get("path"), str)):
            return "answer needs repo and path strings"
        ln = x.get("lines")
        if ln is not None:
            if not (isinstance(ln, list) and len(ln) == 2 and all(isinstance(n, int) for n in ln)):
                return "lines must be [start, end] ints"
            if ln[0] > ln[1]:
                return f"lines start > end ({ln[0]} > {ln[1]})"
        if corpus and not (Path(corpus) / x["repo"] / x["path"]).is_file():
            return f"answer path not found: {x['repo']}/{x['path']}"
    return None


# quick gate subset: 7 code + 3 api, mostly medium/hard (multi-file, relation, misleading names) so it is not saturated
QUICK = {"q006", "q029", "q101", "q108", "q113", "q114", "q116", "q102", "q122", "q125"}


def load(path, corpus=None, quick=False):
    """Return list of gold dicts; corpus=None means schema-only; quick=True keeps only QUICK ids.
    Raises ValueError 'line N: reason'."""
    out, seen = [], set()
    for n, line in enumerate(Path(path).read_text().splitlines(), 1):
        if not line.strip():
            continue
        try:
            o = json.loads(line)
        except json.JSONDecodeError as e:
            raise ValueError(f"line {n}: invalid JSON ({e.msg})")
        err = _check(o, seen, corpus)
        if err:
            raise ValueError(f"line {n}: {err}")
        seen.add(o["id"])
        out.append(o)
    if quick:
        missing = QUICK - seen
        if missing:
            raise ValueError(f"quick ids not in gold: {sorted(missing)}")
        out = [o for o in out if o["id"] in QUICK]
    return out


if __name__ == "__main__":
    p = argparse.ArgumentParser()
    p.add_argument("file", nargs="?", default=str(Path(__file__).parent / "gold.jsonl"))
    p.add_argument("--schema-only", action="store_true")
    p.add_argument("--corpus")
    a = p.parse_args()
    if not a.schema_only and not a.corpus:
        sys.exit("need --corpus ROOT (or --schema-only)")
    try:
        g = load(a.file, None if a.schema_only else a.corpus)
    except ValueError as e:
        sys.exit(f"{a.file}: {e}")
    print(f"ok: {len(g)} queries")
