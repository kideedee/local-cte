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
LOCK = HOME / "index.lock"  # flock: one index writer at a time (daemon pass or reindex)
LOCK_WAIT = 30  # seconds `reindex` waits for the lock
POLL_SECONDS = 5  # incremental scan interval (design D8); 15 if a poll costs > POLL_CPU_LIMIT
POLL_CPU_LIMIT = 0.2  # seconds of CPU per poll over all repos
CHUNK_MAX = 150  # max lines of a code / markdown chunk (design D7)
WIN, OVERLAP = 60, 10  # fallback line windows
ERR_RATIO = 0.3  # parse-error line share above which tree-sitter output is discarded
TS_LANGS = {"java": "java"}  # file lang -> tree-sitter grammar; only languages found by eval/inventory.py (inventory-complaint.md)
HTTP_METHODS = {"get", "put", "post", "delete", "patch", "head", "options", "trace"}
CANDIDATES = 100  # chunk hits fetched from FTS before grouping by file
FILE_CHUNKS = 3  # max chunks returned per file
SNIPPET_LINES = 3
MD_HEADING = re.compile(r"^(#{1,3})[ \t]+(.+?)[ \t#]*$")  # H1-H3
OPENAPI_HINT = re.compile(r"""^\s*\{?\s*["']?(openapi|swagger)["']?\s*:""", re.M)  # cheap pre-check before yaml parse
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
