import asyncio, subprocess
from context_engine import config, embedding, store
from context_engine.ingest import sync
from context_engine.server import mcp


def test_search_text_sent_to_client_fits_budget(tmp_path, monkeypatch):
    monkeypatch.setattr(config, "HOME", tmp_path); monkeypatch.setattr(config, "CONFIG", tmp_path / "config.toml")
    monkeypatch.setattr(config, "DB", tmp_path / "i.db"); monkeypatch.setattr(config, "CACHE_DB", tmp_path / "c.db")
    monkeypatch.setattr(embedding, "get", lambda name=None: None)  # lexical only, no model
    monkeypatch.setattr(config, "RESPONSE_CHARS", 4000)
    r = tmp_path / "r"; r.mkdir(); subprocess.run(["git", "init", "-q", str(r)], check=True)
    for i in range(40):
        (r / f"RefundService{i}.java").write_text(f"class RefundService{i} {{\n  // refund handling, ünïcode\n  void refund{i}() {{}}\n}}\n")
    subprocess.run(["git", "-C", str(r), "add", "-A"], check=True)
    config.add_repo(str(r), "r")
    db = store.connect(); sync.sync_all(db); db.close()
    res = asyncio.run(mcp.call_tool("search", {"query": "refund", "k": 50}))
    text = "".join(c.text for c in res.content if hasattr(c, "text"))
    assert '"truncated": true' in text and len(text) <= config.RESPONSE_CHARS, len(text)
