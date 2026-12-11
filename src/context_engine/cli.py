"""Command line: `context-engine serve | status | reindex | download-models | repo add/remove/list`.

Parses arguments and calls config / store / ingest / server; holds no indexing or search logic."""
import argparse, socket, sys, time
from . import config, sources


def _daemon_running() -> bool:
    """The daemon holds the configured port; a CLI must then not rebuild an index of another schema version under it."""
    with socket.socket() as s:
        try:
            s.bind((config.HOST, config.load()["port"]))
            return False
        except OSError:
            return True


def main() -> None:
    ap = argparse.ArgumentParser(prog="context-engine")
    sub = ap.add_subparsers(dest="cmd", required=True)
    sub.add_parser("serve")
    sub.add_parser("status")
    d = sub.add_parser("download-models", help="fetch embedding model(s) + tree-sitter grammars (the only networked command)")
    d.add_argument("model", nargs="*", help=f"default: configured model; or any of {', '.join(config.MODEL_SPECS)}; or 'all'")
    r = sub.add_parser("reindex")
    r.add_argument("repo", nargs="?")
    r.add_argument("--all", action="store_true")
    repo = sub.add_parser("repo").add_subparsers(dest="sub", required=True)
    a = repo.add_parser("add")
    a.add_argument("path")
    a.add_argument("--name")
    repo.add_parser("remove").add_argument("name")
    repo.add_parser("list")
    args = ap.parse_args()
    try:
        if args.cmd == "serve":
            from .server import serve
            serve()
        elif args.cmd == "download-models":
            from . import embedding, ingest
            names = list(config.MODEL_SPECS) if args.model == ["all"] else args.model or [config.load()["model"]]
            if bad := [n for n in names if n not in config.MODEL_SPECS]:
                sys.exit(f"unknown model: {', '.join(bad)}")
            ingest.prefetch_grammars()
            for n in names:
                print("downloading", n, "...", flush=True)
                embedding.download(n)
            print("done:", ", ".join(names))
        elif args.cmd == "repo":
            if args.sub == "add":
                print("added", config.add_repo(args.path, args.name))
            elif args.sub == "remove":
                from . import store
                with sources.index_lock(config.LOCK_WAIT) as got:  # the daemon must not re-insert rows mid-delete
                    if not got:
                        sys.exit("indexer is busy (daemon initial index in progress), try again later")
                    config.remove_repo(args.name)
                    db = store.connect(rebuild=not _daemon_running())
                    store.delete_repo(db, args.name)
                    db.commit()
            else:
                for x in config.load()["repos"]:
                    print(x["name"], x["path"])
        elif args.cmd == "reindex":
            if not args.repo and not args.all:
                sys.exit("give a repo name or --all")
            if args.repo and args.repo not in {r["name"] for r in config.load()["repos"]}:
                sys.exit(f"unknown repo: {args.repo}")
            from . import ingest
            t = time.time()
            with sources.index_lock(config.LOCK_WAIT) as got:
                if not got:
                    sys.exit("indexer is busy (daemon initial index in progress), try again later")
                ingest.index_all(args.repo, rebuild=not _daemon_running())
            print(f"reindexed in {time.time() - t:.1f}s", {k: v for k, v in ingest.STATE["errors"].items()} or "")
        else:  # status
            from . import store
            db = store.connect(rebuild=not _daemon_running())
            for x in config.load()["repos"]:
                last = store.last_scan(db, x['name'])
                print(f"{x['name']}: {store.repo_stats(db, x['name'])[0]} files, last scan {last or 'never'}")
            print("db size:", sources.file_size(config.DB), "bytes")
    except ValueError as e:
        sys.exit(str(e))
