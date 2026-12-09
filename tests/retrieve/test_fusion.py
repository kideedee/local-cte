from context_engine import config
from context_engine.retrieve.fusion import fuse


def c(path, a=1):
    return {"repo": "r", "path": path, "start_line": a, "end_line": a + 1, "symbol": None, "kind": "code"}


def test_rrf_both_layers_agree(monkeypatch):
    monkeypatch.setattr(config, "RRF_WEIGHTS", {"bm25": 1.0, "vec": 1.0, "sym": 1.0})
    out = fuse({"bm25": [c("a"), c("b"), c("c")], "vec": [c("x"), c("y"), c("c")]})
    top = {e["path"]: e for e in out}
    assert abs(top["c"]["score"] - (1 / 63 + 1 / 63)) < 1e-12 and top["c"]["why"] == ["bm25", "vec"]
    assert out[0]["path"] == "c" and abs(top["a"]["score"] - 1 / 61) < 1e-12 and top["a"]["why"] == ["bm25"]


def test_rrf_weights(monkeypatch):
    monkeypatch.setattr(config, "RRF_WEIGHTS", {"bm25": 0.5, "vec": 2.0, "sym": 1.0})
    out = fuse({"bm25": [c("a")], "vec": [c("x")]})
    assert [e["path"] for e in out] == ["x", "a"] and abs(out[0]["score"] - 2 / 61) < 1e-12


def test_ties_ranked_by_location_not_input_order(monkeypatch):
    monkeypatch.setattr(config, "RRF_WEIGHTS", {"bm25": 1.0, "vec": 1.0, "sym": 1.0})
    a = fuse({"bm25": [c("b")], "vec": [c("a")]})  # equal scores
    b = fuse({"bm25": [c("a")], "vec": [c("b")]})
    assert [e["path"] for e in a] == [e["path"] for e in b] == ["a", "b"]
