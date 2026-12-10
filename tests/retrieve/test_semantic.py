import subprocess
import numpy as np
from context_engine import config, embedding, store
from context_engine.ingest import embed, sync
from context_engine.retrieve import semantic


class Fake:
    name = "fake"

    def embed(self, texts, query=False):  # deterministic per text, unit length
        v = np.array([[len(t) % 7 + 1, len(t) % 5 + 1, 1, 1] for t in texts], np.float32)
        return v / np.linalg.norm(v, axis=1, keepdims=True)


def _repo(root, name, files):
    r = root / name; r.mkdir(); subprocess.run(["git", "init", "-q", str(r)], check=True)
    for rel, text in files.items():
        (r / rel).write_text(text)
    subprocess.run(["git", "-C", str(r), "add", "-A"], check=True)
    config.add_repo(str(r), name)
    return r


def test_filters_and_incremental_matrix(tmp_path, monkeypatch):
    monkeypatch.setattr(config, "HOME", tmp_path); monkeypatch.setattr(config, "CONFIG", tmp_path / "config.toml")
    monkeypatch.setattr(config, "DB", tmp_path / "i.db"); monkeypatch.setattr(config, "CACHE_DB", tmp_path / "c.db")
    monkeypatch.setattr(semantic, "_ix", {"sig": None, "rows": {}, "meta": [], "M": None, "total": 0})
    emb = Fake(); monkeypatch.setattr(embedding, "get", lambda name=None: emb)
    _repo(tmp_path, "a", {"A.java": "class A { void refund() {} }\n", "openapi.yaml": "openapi: 3.0.0\npaths:\n  /refunds:\n    post:\n      summary: create refund\n", "a.md": "# Refund docs\n"})
    b = _repo(tmp_path, "b", {"B.java": "class B { void refund() {} }\n"})
    db, cache = store.connect(), store.connect_cache()
    sync.sync_all(db); embed.embed_pass(db, cache, emb)
    H = lambda **f: {(h["repo"], h["path"]) for h in semantic.hits(db, "refund", None, f.get("repos"), f.get("langs"), f.get("g"), f.get("kind"))}
    assert H() == {("a", "A.java"), ("a", "openapi.yaml"), ("b", "B.java")}
    assert H(repos=["a"]) == {("a", "A.java"), ("a", "openapi.yaml")}
    assert H(kind="api") == {("a", "openapi.yaml")}
    assert H(g="*.java", repos=["b"]) == {("b", "B.java")}
    assert H(langs=["java"]) == {("a", "A.java"), ("b", "B.java")}
    before, before_rows = semantic._ix["M"].copy(), dict(semantic._ix["rows"])
    assert semantic._ix["M"].dtype == np.float32
    (b / "C.java").write_text("class C { void chargeback() {} }\n"); subprocess.run(["git", "-C", str(b), "add", "-A"], check=True)
    sync.sync_all(db); embed.embed_pass(db, cache, emb)
    assert ("b", "C.java") in H()  # new chunk picked up
    rows, M = semantic._ix["rows"], semantic._ix["M"]
    assert len(rows) == len(before) + 1  # old rows copied from the previous matrix, one new row
    assert all(np.array_equal(M[rows[k]], before[j]) for k, j in before_rows.items())


def test_path_glob_same_as_lexical(tmp_path, monkeypatch):
    from context_engine.retrieve import lexical
    monkeypatch.setattr(config, "HOME", tmp_path); monkeypatch.setattr(config, "CONFIG", tmp_path / "config.toml")
    monkeypatch.setattr(config, "DB", tmp_path / "i.db"); monkeypatch.setattr(config, "CACHE_DB", tmp_path / "c.db")
    monkeypatch.setattr(semantic, "_ix", {"sig": None, "rows": {}, "meta": [], "M": None, "total": 0})
    emb = Fake(); monkeypatch.setattr(embedding, "get", lambda name=None: emb)
    r = _repo(tmp_path, "a", {"A.java": "class A { void refund() {} }\n"})
    (r / "src" / "x").mkdir(parents=True)
    (r / "src" / "B.java").write_text("class B { void refund() {} }\n"); (r / "src" / "x" / "C.java").write_text("class C { void refund() {} }\n")
    subprocess.run(["git", "-C", str(r), "add", "-A"], check=True)
    db, cache = store.connect(), store.connect_cache()
    sync.sync_all(db); embed.embed_pass(db, cache, emb)
    for g in ("*.java", "src/*.java", "src/**/*.java", "A.java", "*/x/*"):
        vec = {h["path"] for h in semantic.hits(db, "refund", None, None, None, g, None)}
        lex = {h["path"] for h in lexical.hits(db, ["refund"], None, None, g, None)}
        assert vec == lex, (g, vec, lex)
