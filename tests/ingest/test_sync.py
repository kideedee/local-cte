import subprocess
import pytest
from context_engine import store
from context_engine.ingest import sync


def git(d, *a):
    subprocess.run(["git", "-C", str(d), *a], check=True, capture_output=True)


def test_edit_add_delete(tmp_path, monkeypatch):
    monkeypatch.setattr("context_engine.config.DB", tmp_path / "i.db")
    monkeypatch.setattr("context_engine.config.HOME", tmp_path)
    r = tmp_path / "r"; r.mkdir(); git(r, "init")
    (r / "A.java").write_text("class A {}\n"); (r / "n.yml").write_text("# hi\n")
    git(r, "add", "."); git(r, "-c", "user.name=a", "-c", "user.email=a@b", "commit", "-m", "x")
    db = store.connect()
    assert sync.sync_repo(db, "r", str(r)) == 2 and sync.sync_repo(db, "r", str(r)) == 0
    (r / "A.java").write_text("class A { int chargebackWindow; }\n"); (r / "B.java").write_text("class B {}\n"); (r / "n.yml").unlink()
    assert sync.sync_repo(db, "r", str(r)) == 3
    assert set(store.repo_files(db, "r")) == {"A.java", "B.java"}
    assert db.execute("SELECT count(*) FROM chunks_fts WHERE chunks_fts MATCH 'chargebackWindow'").fetchone()[0] == 1
    (r / "A.java").touch()  # stat change, same sha1 -> no reindex
    assert sync.sync_repo(db, "r", str(r)) == 0


def test_edit_one_method_changes_one_chunk_hash(tmp_path, monkeypatch):
    monkeypatch.setattr("context_engine.config.DB", tmp_path / "i.db")
    monkeypatch.setattr("context_engine.config.HOME", tmp_path)
    r = tmp_path / "r"; r.mkdir(); git(r, "init")
    body = "".join(f"  void m{i}() {{\n" + "".join(f"    int v{j} = {i};\n" for j in range(70)) + "  }\n" for i in range(5))
    f = r / "A.java"; f.write_text("class A {\n" + body + "}\n")
    db = store.connect(); sync.sync_repo(db, "r", str(r))
    q = "SELECT start_line,hash FROM chunks ORDER BY start_line"
    before = db.execute(q).fetchall()
    assert len(before) >= 3
    f.write_text(f.read_text().replace("v3 = 2;", "v3 = 99;", 1)); sync.sync_repo(db, "r", str(r))
    after = db.execute(q).fetchall()
    assert [a for a, b in zip(after, before) if a != b] and sum(a[1] != b[1] for a, b in zip(after, before)) == 1


def _repo(tmp_path, monkeypatch, files):
    monkeypatch.setattr("context_engine.config.DB", tmp_path / "i.db")
    monkeypatch.setattr("context_engine.config.HOME", tmp_path)
    monkeypatch.setattr(sync, "_skipped", {})
    monkeypatch.setattr(sync, "_rules", {})
    r = tmp_path / "r"; r.mkdir(); git(r, "init")
    for rel, c in files.items():
        (r / rel).parent.mkdir(parents=True, exist_ok=True); (r / rel).write_text(c)
    return r, store.connect()


def test_write_during_read_is_picked_up_next_poll(tmp_path, monkeypatch):
    r, db = _repo(tmp_path, monkeypatch, {"A.java": "class A {}\n"})
    sync.sync_repo(db, "r", str(r))
    (r / "A.java").write_text("class A { int v1; }\n")
    real = sync.read_if_indexable

    def racing_read(*a):  # editor saves again right after we read the old text
        text = real(*a)
        (r / "A.java").write_text("class A { int raceWinner; }\n")
        return text
    monkeypatch.setattr(sync, "read_if_indexable", racing_read)
    sync.sync_repo(db, "r", str(r))
    monkeypatch.setattr(sync, "read_if_indexable", real)
    assert sync.sync_repo(db, "r", str(r)) == 1  # newer stat on disk -> re-indexed
    assert db.execute("SELECT count(*) FROM chunks_fts WHERE chunks_fts MATCH 'raceWinner'").fetchone()[0] == 1


def test_override_change_rechecks_unchanged_files(tmp_path, monkeypatch):
    r, db = _repo(tmp_path, monkeypatch, {"gen/G.java": "class G {}\n", "skip/S.java": "class S {}\n", "A.java": "class A {}\n",
                                          ".context-engine.toml": 'exclude = ["skip/**"]\n'})
    sync.sync_repo(db, "r", str(r))
    assert set(store.repo_files(db, "r")) == {"gen/G.java", "A.java", ".context-engine.toml"}
    (r / ".context-engine.toml").write_text('exclude = ["gen/**"]\n')  # G and S themselves untouched
    sync.sync_repo(db, "r", str(r))
    assert set(store.repo_files(db, "r")) == {"skip/S.java", "A.java", ".context-engine.toml"}
    assert sync.sync_repo(db, "r", str(r)) == 0  # rules stable again -> stat shortcut back


def test_full_rebuild_keeps_rows_on_bad_repo(tmp_path, monkeypatch):
    r, db = _repo(tmp_path, monkeypatch, {"A.java": "class A {}\n"})
    sync.sync_repo(db, "r", str(r))
    with pytest.raises(RuntimeError):
        sync.sync_repo(db, "r", str(tmp_path / "missing"), full=True)
    assert set(store.repo_files(db, "r")) == {"A.java"}
    assert sync.sync_repo(db, "r", str(r), full=True) == 1


def test_bm25_after_edits_equals_fresh_index(tmp_path, monkeypatch):
    """Deleted/replaced chunks must leave the BM25 statistics, or scores drift with the index history."""
    r, db = _repo(tmp_path, monkeypatch, {f"F{i}.java": f"class F{i} {{ void refund{i}() {{ int chargeback; }} }}\n" for i in range(6)})
    sync.sync_repo(db, "r", str(r))
    for i in range(1, 6):
        (r / f"F{i}.java").write_text(f"class F{i} {{ void other{i}() {{}} }}\n")  # chunks replaced
    (r / "F5.java").unlink()  # file deleted
    sync.sync_repo(db, "r", str(r)); sync.sync_repo(db, "r", str(r), full=True)  # plus a full rebuild
    q = "SELECT round(bm25(chunks_fts),9) FROM chunks_fts WHERE chunks_fts MATCH 'chargeback'"
    old = db.execute(q).fetchall()
    monkeypatch.setattr("context_engine.config.DB", tmp_path / "fresh.db")
    fresh = store.connect(); sync.sync_repo(fresh, "r", str(r))
    assert old == fresh.execute(q).fetchall() and len(old) == 1


def test_reindex_readers_never_see_fewer_files(tmp_path, monkeypatch):
    r, db = _repo(tmp_path, monkeypatch, {f"A{i}.java": f"class A{i} {{}}\n" for i in range(6)})
    sync.sync_repo(db, "r", str(r))
    reader, seen = store.connect(), []
    real = sync.index_file

    def index_and_look(*a):
        real(*a)
        seen.append(reader.execute("SELECT count(*) FROM files WHERE repo='r'").fetchone()[0])
    monkeypatch.setattr(sync, "index_file", index_and_look)
    sync.sync_repo(db, "r", str(r), full=True)
    assert seen == [6] * 6 and len(store.repo_files(reader, "r")) == 6


def test_failed_reindex_rolls_back(tmp_path, monkeypatch):
    r, db = _repo(tmp_path, monkeypatch, {f"A{i}.java": f"class A{i} {{}}\n" for i in range(3)})
    monkeypatch.setattr("context_engine.config.CONFIG", tmp_path / "config.toml")
    from context_engine import config
    config.add_repo(str(r), "r")
    monkeypatch.setattr(sync, "STATE", {"indexing": False, "errors": {}})
    sync.sync_all(db)

    def boom(*a):
        raise ValueError("disk")
    monkeypatch.setattr(sync, "index_file", boom)
    sync.sync_all(db, full=True)
    db.commit()
    assert sync.STATE["errors"]["r"] and len(store.repo_files(db, "r")) == 3
