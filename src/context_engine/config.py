"""Settings and every named constant of the engine.

Paths under the home dir (~/.context-engine, override with CONTEXT_ENGINE_HOME), port, file-selection
constants (size limit, built-in excludes, generated-file marker), language map, identifier-split regex,
and reading/writing config.toml (port + [[repos]] name/path registry)."""
import json, os, re, tomllib
from pathlib import Path

HOME = Path(os.environ.get("CONTEXT_ENGINE_HOME", "~/.context-engine")).expanduser()
CONFIG = HOME / "config.toml"
DB = HOME / "index.db"
LOG = HOME / "daemon.log"
HOST = "127.0.0.1"  # not configurable: loopback only
DEFAULT_PORT = 6700
MAX_SIZE = 1 << 20
BUILTIN_EXCLUDE = ["**/node_modules/**", "**/vendor/**", "**/dist/**", "**/build/**", "**/target/**", "**/.venv/**",
                   "**/__pycache__/**", "*.min.js", "*.min.css", "*.map", "*.lock", "package-lock.json", "yarn.lock",
                   "pnpm-lock.yaml", "go.sum", "poetry.lock", "uv.lock", "Cargo.lock", "*.pb.go", "*_pb2.py", "*.g.dart",
                   "*.generated.*", "*.snap", "*.svg", "*.ipynb"]
GENERATED = re.compile(r"(?i)(code generated|do not edit|@generated|auto-generated)")
WINDOW = 40
DOC_EXT = {".md", ".txt", ".rst", ".adoc"}
LANGS = {".java": "java", ".py": "python", ".js": "javascript", ".ts": "typescript", ".tsx": "typescript", ".go": "go",
         ".kt": "kotlin", ".xml": "xml", ".yaml": "yaml", ".yml": "yaml", ".json": "json", ".md": "markdown",
         ".sql": "sql", ".properties": "properties", ".sh": "shell", ".gradle": "gradle", ".html": "html"}
IDENT_PARTS = re.compile(r"[A-Z]+(?=[A-Z][a-z])|[A-Z]?[a-z]+|[A-Z]+|\d+")


def load() -> dict:
    cfg = tomllib.loads(CONFIG.read_text()) if CONFIG.exists() else {}
    return {"port": int(cfg.get("port", DEFAULT_PORT)), "repos": cfg.get("repos", [])}


def _save(cfg: dict) -> None:
    HOME.mkdir(parents=True, exist_ok=True)
    out = [f"port = {cfg['port']}\n"]
    for r in cfg["repos"]:  # json strings are valid TOML basic strings
        out.append(f"\n[[repos]]\nname = {json.dumps(r['name'])}\npath = {json.dumps(r['path'])}\n")
    CONFIG.write_text("".join(out))


def add_repo(path: str, name: str | None = None) -> str:
    from . import sources  # lazy: sources.meta imports config
    p = Path(path).expanduser().resolve()
    name = name or p.name
    cfg = load()
    if any(r["name"] == name for r in cfg["repos"]):
        raise ValueError(f"repo name already registered: {name}")
    if not p.is_dir() or not sources.is_git_tree(str(p)):
        raise ValueError(f"not a git working tree: {p}")
    cfg["repos"].append({"name": name, "path": str(p)})
    _save(cfg)
    return name


def remove_repo(name: str) -> None:
    cfg = load()
    if not any(r["name"] == name for r in cfg["repos"]):
        raise ValueError(f"unknown repo: {name}")
    cfg["repos"] = [r for r in cfg["repos"] if r["name"] != name]
    _save(cfg)
