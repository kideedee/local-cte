import subprocess
from context_engine import config, store
from context_engine.ingest import sync_repo
from context_engine.retrieve.fusion import search
from context_engine.retrieve.lexical import tokens


def test_tokens():
    assert tokens('NOT "a" OR (b*', None) == ["not", "or"], tokens('NOT "a" OR (b*', None)
    assert "refund" in tokens("x", ["getRefundById"]) and "getrefundbyid" in tokens("x", ["getRefundById"])


def test_index_search_delete(tmp_path, monkeypatch):
    r = tmp_path / "repo"; r.mkdir()
    subprocess.run(["git", "init", "-q", str(r)], check=True)
    body = ["x"] * 600
    body[210:215] = ["chargeback"] * 5
    (r / "Svc.java").write_text("class Svc {\n" + "\n".join(f"  void m{i}() {{ int x{i}; }}" for i in range(300))
                                + "\n  void getRefundById() {}\n  // chargeback\n}\n")
    (r / "notes.tf").write_text("\n".join(body) + "\n")
    (r / "vi.java").write_text("// Chính sách hoàn tiền cho khách\n")
    (r / "README.md").write_text("refund chargeback docs\n")  # documents are not indexed
    subprocess.run(["git", "-C", str(r), "add", "-A"], check=True)
    monkeypatch.setattr(config, "HOME", tmp_path)
    monkeypatch.setattr(config, "DB", tmp_path / "t.db")
    db = store.connect()
    assert sync_repo(db, "repo", str(r)) == 3 and "README.md" not in store.repo_files(db, "repo")
    paths = {"repo": str(r)}
    S = lambda q, kw=None, **f: search(db, paths, q, kw, f.get("repos"), None, f.get("g"), f.get("kind"), 10)
    assert [x["path"] for x in S("refund")] == ["Svc.java"]                      # identifier split
    assert S("hoan tien") == [] and S("chinh sach") == []  # Vietnamese words are not indexed
    S('NOT "a" OR (b*')                                                          # operators: no FTS error
    hs = S("chargeback")
    assert {x["path"] for x in hs} == {"Svc.java", "notes.tf"}, hs
    h = next(x for x in hs if x["path"] == "notes.tf")
    assert h["start_line"] <= 211 and h["end_line"] >= 215 and h["end_line"] - h["start_line"] < config.WIN, h
    j = S("getRefundById")[0]
    assert j["symbol"].startswith("Svc") and "getRefundById" in j["snippet"], j     # last chunk of the class
    assert len(S("void")) <= 3 and len({x["path"] for x in S("void")}) == 1  # <=3 chunks per file
    assert S("refund", kind="api") == [] and S("refund", g="*.md") == [] and len(S("refund", g="*.java")) >= 1
    assert S("refund", repos=["nope"]) == []
    store.delete_repo(db, "repo"); db.commit()
    assert store.file_count(db) == 0 and S("refund") == []


def test_equal_bm25_scores_rank_by_path_on_every_rebuild(tmp_path, monkeypatch):
    monkeypatch.setattr(config, "HOME", tmp_path)
    r = tmp_path / "repo"; r.mkdir(); subprocess.run(["git", "init", "-q", str(r)], check=True)
    for n in ("Zeta", "Alpha", "Mid"):  # identical bodies: identical bm25
        (r / f"{n}.java").write_text("class X { void chargebackWindow() {} }\n")
    subprocess.run(["git", "-C", str(r), "add", "-A"], check=True)
    for i in range(2):
        monkeypatch.setattr(config, "DB", tmp_path / f"t{i}.db")
        db = store.connect(); sync_repo(db, "repo", str(r), full=True)
        got = [x["path"] for x in search(db, {"repo": str(r)}, "chargebackWindow", None, None, None, None, None, 10)]
        assert got == ["Alpha.java", "Mid.java", "Zeta.java"], got
