"""Incremental updates (design D8): poll each repo's file list + stat, re-hash changed files, one transaction per file.

`poll_forever` is run by the server's indexer thread; the first pass is also the initial index, and after a crash it
resumes where it stopped because every file is committed on its own. `index_all` (CLI `reindex`) is the same sync with
the repo's rows dropped first, in one transaction, so readers keep seeing the old rows until the rebuild commits. STATE (indexing flag + per-repo errors) is read by the MCP tools to report index status."""
import hashlib, logging, os, re, time
from .. import config, sources, store
from ..text import drop_vi, parts, idents
from . import graph, resolve
from .chunk import chunk_file
from .select import overrides, read_if_indexable

STATE = {"indexing": False, "errors": {}}  # errors: repo name -> message


def index_file(db, name: str, rel: str, text: str, size: int, mtime: int, now: str) -> None:
    """Insert one file with its chunks (caller commits). size/mtime must be the stat taken BEFORE reading text,
    so a write racing the read leaves a newer stat on disk and the next poll re-indexes the file."""
    lang, kind = sources.file_meta(rel)
    pw = " ".join(rel.replace("/", " ").replace(".", " ").split() + [p for w in re.findall(r"[^\W\d_]\w*", rel) for p in parts(w)])
    fid = store.insert_file(db, name, rel, size, mtime, sha1(text), lang, kind, now)
    rows, chunks = [], chunk_file(rel, lang, kind, text)
    for c in chunks:
        body, sym = drop_vi(c.text), drop_vi(c.symbol or "")
        rows.append((c.start, c.end, c.kind, c.symbol, body, idents(f"{body} {sym}"), chunk_hash(name, rel, c.symbol, c.text)))
    store.insert_chunks(db, fid, pw, rows)
    try:
        store.insert_graph(db, fid, *graph.extract(lang, kind, text, chunks))
    except Exception:  # a graph failure must not lose the file's chunks
        log.exception("graph extraction failed: %s/%s", name, rel)


def embed_text(repo: str, rel: str, symbol: str | None, text: str) -> str:
    """What the embedding model sees (design D9): `repo/path`, symbol, chunk text, without Vietnamese words."""
    return f"{repo}/{rel}\n{drop_vi(symbol or '')}\n{drop_vi(text)}"


def chunk_hash(repo: str, rel: str, symbol: str | None, text: str) -> str:
    """sha1 of the embed text; the vector cache key is embedding.key(model, this hash)."""
    return sha1(embed_text(repo, rel, symbol, text))


def sha1(text: str) -> str:
    return hashlib.sha1(text.encode()).hexdigest()

log = logging.getLogger("context_engine")
_skipped: dict = {}  # (repo, rel) -> (size, mtime_ns) of files select rejected, so polls don't re-read them
_rules: dict = {}  # repo -> (include, exclude) seen on the last pass; a change re-checks every file once


def sync_repo(db, name: str, root: str, full: bool = False) -> int:
    """Bring one repo's rows in line with its working tree; returns number of files added/changed/deleted.
    full=True drops the repo's rows first (rebuild) and commits once at the end. Raises RuntimeError (path not found / not git) before touching rows."""
    rels = sources.list_files(root)
    rules = overrides(root)
    include, exclude = rules
    # unknown or changed include/exclude: stat shortcuts can't be trusted, re-check every file (also once per daemon start)
    recheck = full or _rules.get(name) != rules
    if recheck:
        for k in [k for k in _skipped if k[0] == name]:
            del _skipped[k]
    commit = (lambda: None) if full else db.commit  # rebuild: one transaction, readers never see a half-empty repo
    if full:
        store.delete_repo(db, name)
    known = store.repo_files(db, name)
    now = time.strftime("%Y-%m-%dT%H:%M:%S")
    changed, present = 0, set()
    for rel in rels:
        try:
            size, mtime = sources.file_stat(os.path.join(root, rel))  # before reading: see index_file
        except OSError:  # tracked but deleted, or dangling symlink
            continue
        present.add(rel)
        row = known.get(rel)
        if not recheck and row and row[1:3] == (size, mtime):
            continue
        if not recheck and not row and _skipped.get((name, rel)) == (size, mtime):
            continue
        text = read_if_indexable(root, rel, include, exclude)
        if text is None:
            if row:
                store.delete_file(db, row[0]); commit(); changed += 1
            _skipped[(name, rel)] = (size, mtime)
            continue
        _skipped.pop((name, rel), None)
        if row and row[3] == sha1(text):
            store.touch_file(db, row[0], size, mtime)
        else:
            if row:
                store.delete_file(db, row[0])
            index_file(db, name, rel, text, size, mtime, now)
            changed += 1
        commit()
    for rel, row in known.items():
        if rel not in present:
            store.delete_file(db, row[0]); commit(); changed += 1
    _rules[name] = rules
    if changed:
        resolve.resolve_routes(db)  # constants of this repo may complete route paths of any repo
    if changed or store.last_scan(db, name) is None:
        store.set_scan_time(db, name, now)
    db.commit()
    return changed


def sync_all(db, only: str | None = None, full: bool = False) -> None:
    """One pass over registered repos (or just `only`); errors are recorded per repo, other repos continue."""
    repos = config.load()["repos"]
    for gone in set(STATE["errors"]) - {r["name"] for r in repos}:  # removed repos must not keep the index "stale"
        STATE["errors"].pop(gone, None)
    for r in repos:
        if only and r["name"] != only:
            continue
        try:
            sync_repo(db, r["name"], r["path"], full)
            STATE["errors"].pop(r["name"], None)
        except RuntimeError as e:  # keep existing rows, report in index_status
            db.rollback()
            STATE["errors"][r["name"]] = str(e)
        except Exception:
            db.rollback()  # a failed rebuild must not leave its half-done transaction for the next repo to commit
            log.exception("sync failed: %s", r["name"])
            STATE["errors"][r["name"]] = "internal error, see daemon.log"


def index_all(only: str | None = None, rebuild: bool = True) -> None:
    """Full rebuild of registered repos (CLI `reindex`); caller holds the index lock. rebuild: see store.connect."""
    db = store.connect(rebuild)
    try:
        sync_all(db, only, full=True)
    finally:
        db.close()


def poll_forever(interval: float = config.POLL_SECONDS) -> None:
    db = store.connect()
    STATE["indexing"] = True  # until the first pass that ran = initial index
    while True:
        try:
            with sources.index_lock() as got:
                if got:
                    sync_all(db)
                    STATE["indexing"] = False
                else:
                    log.debug("index lock held elsewhere, skipping pass")
        except Exception:
            log.exception("poll failed")
        time.sleep(interval)
