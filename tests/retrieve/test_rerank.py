from context_engine import config
from context_engine.retrieve import rerank


class Fake:
    def score(self, query, texts):
        return [float(len(t)) for t in texts]  # longer text = better


def ch(path, a, b):
    return {"repo": "r", "path": path, "start_line": a, "end_line": b, "symbol": None, "why": ["bm25"]}


def test_rerank_reorders_top_only(tmp_path, monkeypatch):
    (tmp_path / "s").write_text("x\n")
    (tmp_path / "l").write_text("x" * 50 + "\n")
    monkeypatch.setattr(config, "RERANK_TOP", 2)
    cs = [ch("s", 1, 1), ch("l", 1, 1), ch("s", 1, 1)]
    out = rerank.rerank(cs, "q", {"r": str(tmp_path)}, Fake())
    assert [c["path"] for c in out] == ["l", "s", "s"] and out[0]["why"] == ["bm25", "rerank"] and out[2] is cs[2]


def test_rerank_without_model_is_noop(monkeypatch):
    monkeypatch.setattr("context_engine.embedding.get_reranker", lambda: None)
    cs = [ch("a", 1, 1), ch("b", 1, 1)]
    assert rerank.rerank(cs, "q", {}) == cs
