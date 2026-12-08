from context_engine.retrieve.fusion import fuse


def c(path, a=1):
    return {"repo": "r", "path": path, "start_line": a, "end_line": a + 1, "symbol": None, "kind": "code"}


def test_rrf_both_layers_agree():
    out = fuse({"bm25": [c("a"), c("b"), c("c")], "vec": [c("x"), c("y"), c("c")]})
    top = {e["path"]: e for e in out}
    assert abs(top["c"]["score"] - (1 / 63 + 1 / 63)) < 1e-12 and top["c"]["why"] == ["bm25", "vec"]
    assert out[0]["path"] == "c" and abs(top["a"]["score"] - 1 / 61) < 1e-12 and top["a"]["why"] == ["bm25"]
