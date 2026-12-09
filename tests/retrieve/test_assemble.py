from context_engine import config
from context_engine.retrieve import assemble


def c(path, a, b, snippet=""):
    return {"repo": "r", "path": path, "start_line": a, "end_line": b, "snippet": snippet}


def test_dedupe_drops_overlap_keeps_order():
    out = assemble.dedupe([c("a", 1, 50), c("b", 1, 5), c("a", 40, 80), c("a", 81, 90)])
    assert [(x["path"], x["start_line"]) for x in out] == [("a", 1), ("b", 1), ("a", 81)]


def test_fit_drops_tail_and_flags(monkeypatch):
    monkeypatch.setattr(config, "RESPONSE_CHARS", 700)
    rs = [c("p%d" % i, 1, 2, "x" * 200) for i in range(10)]
    out, trunc = assemble.fit(rs, {"indexing": False})
    assert trunc and 0 < len(out) < 10 and out == rs[:len(out)]
    assert assemble.fit(rs[:1], {"indexing": False}) == (rs[:1], False)
