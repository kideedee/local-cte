from context_engine import config


def test_models_dir_precedence(tmp_path, monkeypatch):
    monkeypatch.setattr(config, "HOME", tmp_path / "home")
    monkeypatch.setattr(config, "CONFIG", tmp_path / "config.toml")
    monkeypatch.delenv("CONTEXT_ENGINE_MODELS", raising=False)
    dev = config.Path(config.__file__).resolve().parents[2] / "models"
    assert config._models_dir() == (dev if dev.is_dir() else tmp_path / "home" / "models")
    (tmp_path / "config.toml").write_text(f'models_dir = "{tmp_path / "toml"}"\n')
    assert config._models_dir() == tmp_path / "toml"
    (tmp_path / "config.toml").write_text('models_dir = "m"\n')  # relative: to the config folder, not the cwd
    monkeypatch.chdir("/")
    assert config._models_dir() == tmp_path / "m"
    monkeypatch.setenv("CONTEXT_ENGINE_MODELS", str(tmp_path / "env"))
    assert config._models_dir() == tmp_path / "env"


def test_threads(tmp_path, monkeypatch):
    monkeypatch.setattr(config, "CONFIG", tmp_path / "config.toml")
    monkeypatch.delenv("CONTEXT_ENGINE_THREADS", raising=False)
    assert config.load()["threads"] >= 1
    (tmp_path / "config.toml").write_text("threads = 3\n")
    assert config.load()["threads"] == 3
    monkeypatch.setenv("CONTEXT_ENGINE_THREADS", "2")
    assert config.load()["threads"] == 2
