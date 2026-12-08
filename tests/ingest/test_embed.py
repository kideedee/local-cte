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
