import subprocess
import numpy as np
from context_engine import config, store
from context_engine.ingest import embed, sync


class Fake:
    name = "fake"

    def __init__(self):
        self.texts = []

    def embed(self, texts, query=False):
        self.texts += texts
        return np.array([[1.0, 0, 0, 0]] * len(texts), np.float32)


def test_only_changed_chunk_is_embedded_and_cache_survives_reindex(tmp_path, monkeypatch):
    for n in ("HOME",): monkeypatch.setattr(config, n, tmp_path)
    monkeypatch.setattr(config, "DB", tmp_path / "i.db"); monkeypatch.setattr(config, "CACHE_DB", tmp_path / "c.db")
    monkeypatch.setattr(config, "CONFIG", tmp_path / "config.toml")
    r = tmp_path / "r"; r.mkdir(); subprocess.run(["git", "init", "-q", str(r)], check=True)
    body = "".join(f"  void m{i}() {{\n" + "".join(f"    int v{j} = {i};\n" for j in range(70)) + "  }\n" for i in range(5))
    f = r / "A.java"; f.write_text("class A {\n" + body + "}\n")
    subprocess.run(["git", "-C", str(r), "add", "-A"], check=True)
    config.add_repo(str(r), "r")
    db, cache, emb = store.connect(), store.connect_cache(), Fake()
    sync.sync_all(db)
    n = store.chunk_sig(db)[0]
    assert n >= 3 and embed.embed_pass(db, cache, emb) == n and store.vector_count(cache) == n
    assert embed.embed_pass(db, cache, emb) == 0  # nothing queued
    f.write_text(f.read_text().replace("v3 = 2;", "v3 = 99;", 1)); sync.sync_all(db)
    emb.texts.clear()
    assert embed.embed_pass(db, cache, emb) == 1 and len(emb.texts) == 1  # edit one method -> one chunk
    sync.sync_all(db, full=True)  # reindex: new chunk ids, same hashes
    assert embed.embed_pass(db, cache, emb) == 0
    assert store.prune_vectors(cache, 30) == 0


def test_prune_keeps_vectors_still_in_use_after_a_long_break(tmp_path, monkeypatch):
    for n in ("HOME",): monkeypatch.setattr(config, n, tmp_path)
    monkeypatch.setattr(config, "DB", tmp_path / "i.db"); monkeypatch.setattr(config, "CACHE_DB", tmp_path / "c.db")
    monkeypatch.setattr(config, "CONFIG", tmp_path / "config.toml")
    r = tmp_path / "r"; r.mkdir(); subprocess.run(["git", "init", "-q", str(r)], check=True)
    (r / "A.java").write_text("class A { void a() {} }\n"); (r / "B.java").write_text("class B { void b() {} }\n")
    subprocess.run(["git", "-C", str(r), "add", "-A"], check=True)
    config.add_repo(str(r), "r")
    db, cache, emb = store.connect(), store.connect_cache(), Fake()
    sync.sync_all(db); embed.embed_pass(db, cache, emb)
    (r / "B.java").unlink(); sync.sync_all(db)  # B's vector is no longer needed
    cache.execute("UPDATE vectors SET last_used='2000-01-01'"); cache.commit()  # daemon was off for a long time
    assert embed.prune(db, cache, emb) == 1 and store.vector_count(cache) == 1  # only B's vector goes


def test_cache_key_changes_with_the_pinned_revision(monkeypatch):
    from context_engine import embedding
    k = embedding.key(config.MODEL, "abc")
    monkeypatch.setitem(config.MODEL_SPECS, config.MODEL, {**config.MODEL_SPECS[config.MODEL], "revision": "other"})
    assert embedding.key(config.MODEL, "abc") != k  # new weights never reuse cached vectors
