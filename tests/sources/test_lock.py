import subprocess, sys, time
from context_engine import sources

HOLD = "import sys,time; from context_engine import sources\nwith sources.index_lock() as g:\n print(g, flush=True); time.sleep(60)"


def test_lock_held_by_other_process_then_killed(tmp_path, monkeypatch):
    monkeypatch.setenv("CONTEXT_ENGINE_HOME", str(tmp_path))
    monkeypatch.setattr("context_engine.config.HOME", tmp_path)
    monkeypatch.setattr("context_engine.config.LOCK", tmp_path / "index.lock")
    p = subprocess.Popen([sys.executable, "-c", HOLD], stdout=subprocess.PIPE, text=True)
    assert p.stdout.readline().strip() == "True"
    t = time.time()
    with sources.index_lock(0.5) as got:
        assert got is False and time.time() - t >= 0.5
    p.kill(); p.wait()
    with sources.index_lock() as got:
        assert got is True
