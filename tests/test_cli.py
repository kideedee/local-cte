import subprocess, sys
from context_engine import config, sources, store
from context_engine.ingest import sync


def test_reindex_unknown_repo_fails(tmp_path, monkeypatch):
    monkeypatch.setattr(config, "HOME", tmp_path); monkeypatch.setattr(config, "CONFIG", tmp_path / "config.toml")
    monkeypatch.setattr(sys, "argv", ["context-engine", "reindex", "nosuchrepo"])
    from context_engine import cli
    try:
        cli.main(); assert False, "should exit"
    except SystemExit as e:
        assert "unknown repo: nosuchrepo" in str(e)


def test_removed_repo_error_does_not_stay(tmp_path, monkeypatch):
    monkeypatch.setattr(config, "HOME", tmp_path); monkeypatch.setattr(config, "CONFIG", tmp_path / "config.toml")
    monkeypatch.setattr(config, "DB", tmp_path / "i.db")
    r = tmp_path / "r"; r.mkdir(); subprocess.run(["git", "init", "-q", str(r)], check=True)
    config.add_repo(str(r), "r")
    monkeypatch.setitem(sync.STATE, "errors", {"gone": "path not found"})
    sync.sync_all(store.connect())
    assert sync.STATE["errors"] == {}


def test_repo_remove_waits_for_the_index_lock(tmp_path, monkeypatch):
    monkeypatch.setattr(config, "LOCK", tmp_path / "index.lock"); monkeypatch.setattr(config, "HOME", tmp_path)
    monkeypatch.setattr(config, "LOCK_WAIT", 0.3)
    holder = subprocess.Popen([sys.executable, "-c", f"import fcntl,time; f=open({str(tmp_path / 'index.lock')!r},'a'); fcntl.flock(f, fcntl.LOCK_EX); print('x', flush=True); time.sleep(30)"],
                              stdout=subprocess.PIPE, text=True)
    holder.stdout.readline()
    try:
        r = tmp_path / "r"; r.mkdir(); subprocess.run(["git", "init", "-q", str(r)], check=True)
        monkeypatch.setattr(config, "CONFIG", tmp_path / "config.toml"); config.add_repo(str(r), "r")
        monkeypatch.setattr(sys, "argv", ["context-engine", "repo", "remove", "r"])
        from context_engine import cli
        try:
            cli.main(); assert False, "should exit"
        except SystemExit as e:
            assert "busy" in str(e)
        assert [x["name"] for x in config.load()["repos"]] == ["r"]  # nothing removed while the daemon holds the lock
    finally:
        holder.kill()


def test_status_never_rebuilds_the_index_of_a_running_daemon(tmp_path, monkeypatch):
    import socket
    monkeypatch.setattr(config, "HOME", tmp_path); monkeypatch.setattr(config, "CONFIG", tmp_path / "config.toml")
    monkeypatch.setattr(config, "DB", tmp_path / "i.db")
    db = store.connect(); db.execute("UPDATE meta SET value='old' WHERE key='schema_version'"); db.commit(); db.close()
    with socket.socket() as daemon:  # stands in for a daemon of another version holding the port
        daemon.bind((config.HOST, 0)); port = daemon.getsockname()[1]
        monkeypatch.setattr(config, "load", lambda: {"port": port, "repos": []})
        monkeypatch.setattr(sys, "argv", ["context-engine", "status"])
        from context_engine import cli
        try:
            cli.main(); assert False, "should exit"
        except SystemExit as e:
            assert "daemon is running" in str(e)
    import sqlite3
    assert sqlite3.connect(tmp_path / "i.db").execute("SELECT value FROM meta WHERE key='schema_version'").fetchone() == ("old",)
