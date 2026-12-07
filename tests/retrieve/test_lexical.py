import subprocess
from context_engine import config, store
from context_engine.ingest import index_repo
from context_engine.retrieve.lexical import search, tokens


def test_tokens():
    assert tokens('NOT "a" OR (b*', None) == ["not", "or"], tokens('NOT "a" OR (b*', None)
    assert "refund" in tokens("x", ["getRefundById"]) and "getrefundbyid" in tokens("x", ["getRefundById"])


def test_index_search_delete(tmp_path, monkeypatch):
    r = tmp_path / "repo"; r.mkdir()
    subprocess.run(["git", "init", "-q", str(r)], check=True)
    body = ["x"] * 600
    body[210:215] = ["chargeback"] * 5
    (r / "Svc.java").write_text("\n".join(body) + "\nclass Svc { void getRefundById() {} }\n")
    (r / "vi.md").write_text("Chính sách hoàn tiền cho khách\n")
    subprocess.run(["git", "-C", str(r), "add", "-A"], check=True)
    monkeypatch.setattr(config, "HOME", tmp_path)
    monkeypatch.setattr(config, "DB", tmp_path / "t.db")
    db = store.connect()
    assert index_repo(db, "repo", str(r)) == 2
    paths = {"repo": str(r)}
    S = lambda q, kw=None, **f: search(db, paths, q, kw, f.get("repos"), None, f.get("g"), f.get("kind"), 10)
    assert [x["path"] for x in S("refund")] == ["Svc.java"]                      # identifier split
    assert [x["path"] for x in S("hoan tien")] == ["vi.md"]                      # no diacritics
    S('NOT "a" OR (b*')                                                          # operators: no FTS error
    h = S("chargeback")[0]
    assert h["start_line"] <= 211 and h["end_line"] >= 215 and h["end_line"] - h["start_line"] < config.WINDOW, h
    assert S("refund", kind="doc") == [] and S("refund", g="*.md") == [] and len(S("refund", g="*.java")) == 1
    assert S("refund", repos=["nope"]) == []
    store.delete_repo(db, "repo"); db.commit()
    assert store.file_count(db) == 0 and S("refund") == []
