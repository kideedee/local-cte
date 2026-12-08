"""Command line: `context-engine serve | status | reindex | repo add/remove/list`.

Parses arguments and calls config / store / ingest / server; holds no indexing or search logic."""
import argparse, sys, time
from . import config, sources


def main() -> None:
    ap = argparse.ArgumentParser(prog="context-engine")
    sub = ap.add_subparsers(dest="cmd", required=True)
    sub.add_parser("serve")
    sub.add_parser("status")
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
        elif args.cmd == "repo":
            if args.sub == "add":
                print("added", config.add_repo(args.path, args.name))
            elif args.sub == "remove":
                from . import store
                config.remove_repo(args.name)
                db = store.connect()
                store.delete_repo(db, args.name)
                db.commit()
            else:
                for x in config.load()["repos"]:
                    print(x["name"], x["path"])
        elif args.cmd == "reindex":
            if not args.repo and not args.all:
                sys.exit("give a repo name or --all")
            from . import ingest
            t = time.time()
            with sources.index_lock(config.LOCK_WAIT) as got:
                if not got:
                    sys.exit("indexer is busy (daemon initial index in progress), try again later")
                ingest.index_all(args.repo)
            print(f"reindexed in {time.time() - t:.1f}s", {k: v for k, v in ingest.STATE["errors"].items()} or "")
        else:  # status
            from . import store
            db = store.connect()
            for x in config.load()["repos"]:
                last = store.last_scan(db, x['name'])
                print(f"{x['name']}: {store.repo_stats(db, x['name'])[0]} files, last scan {last or 'never'}")
            print("db size:", sources.file_size(config.DB), "bytes")
    except ValueError as e:
        sys.exit(str(e))
