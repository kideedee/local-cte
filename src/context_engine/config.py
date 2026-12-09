"""Settings and every named constant of the engine.

Paths under the home dir (~/.context-engine, override with CONTEXT_ENGINE_HOME) and the model dir (see _models_dir), port, file-selection
constants (size limit, built-in excludes, generated-file marker), language map, identifier-split regex,
and reading/writing config.toml (port + [[repos]] name/path registry)."""
import json, os, re, tomllib
from pathlib import Path

HOME = Path(os.environ.get("CONTEXT_ENGINE_HOME", "~/.context-engine")).expanduser()
CONFIG = HOME / "config.toml"
DB = HOME / "index.db"
CACHE_DB = HOME / "embed-cache.db"  # content-addressed vectors; survives index.db rebuilds (design D9)


def _models_dir() -> Path:
    """Model dir: env CONTEXT_ENGINE_MODELS > config.toml `models_dir` (relative = to config.toml's folder) > ./models beside the source tree (dev checkout) > HOME/models."""
    if env := os.environ.get("CONTEXT_ENGINE_MODELS"):
        return Path(env).expanduser()
    if CONFIG.exists() and (d := tomllib.loads(CONFIG.read_text()).get("models_dir")):
        p = Path(d).expanduser()
        return p if p.is_absolute() else CONFIG.parent / p  # relative to config.toml, not to the daemon's working dir
    dev = Path(__file__).resolve().parents[2] / "models"
    return dev if dev.is_dir() else HOME / "models"


MODELS_DIR = _models_dir()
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
CHUNK_MAX = 150  # max lines of a code chunk (design D7)
WIN, OVERLAP = 60, 10  # fallback line windows
ERR_RATIO = 0.3  # parse-error line share above which tree-sitter output is discarded
TS_LANGS = {"java": "java"}  # file lang -> tree-sitter grammar; only languages found by eval/inventory.py (inventory-complaint.md)
HTTP_METHODS = {"get", "put", "post", "delete", "patch", "head", "options", "trace"}
CANDIDATES = 100  # chunk hits fetched from FTS before grouping by file
FILE_CHUNKS = 3  # max chunks returned per file
SNIPPET_LINES = 3
# Semantic layer (phase 4, design D9). pooling: mean | cls | last; files: what download-models fetches (first = the ONNX graph,
# external-data files and tokenizer.json follow). licence is the model card's.
# revision: the Hugging Face commit downloaded; it is part of the vector cache key, so new weights never mix with cached vectors.
MODEL = "qwen3-embedding-0.6b"  # bake-off winner (eval/results/phase4-bakeoff.md); config.toml `model` / env CONTEXT_ENGINE_MODEL override
MODEL_SPECS = {
    "multilingual-e5-small": dict(repo="intfloat/multilingual-e5-small", revision="614241f622f53c4eeff9890bdc4f31cfecc418b3", graph="onnx/model_qint8_avx512_vnni.onnx", tokenizer="onnx/tokenizer.json",
                                  files=[], pooling="mean", query_prefix="query: ", doc_prefix="passage: ", licence="MIT"),
    "multilingual-e5-base": dict(repo="intfloat/multilingual-e5-base", revision="d128750597153bb5987e10b1c3493a34e5a4502a", graph="onnx/model_qint8_avx512_vnni.onnx", tokenizer="onnx/tokenizer.json",
                                 files=[], pooling="mean", query_prefix="query: ", doc_prefix="passage: ", licence="MIT"),
    "bge-m3": dict(repo="BAAI/bge-m3", revision="5617a9f61b028005a4858fdac845db406aefb181", graph="onnx/model.onnx", tokenizer="onnx/tokenizer.json",
                   files=["onnx/model.onnx_data", "onnx/Constant_7_attr__value"], pooling="cls", query_prefix="", doc_prefix="", licence="MIT"),
    # cross-encoder reranker (phase 7, design D10); community ONNX conversion of BAAI/bge-reranker-v2-m3, int8 = 571 MB; licence inherited from BAAI
    "bge-reranker-v2-m3": dict(repo="onnx-community/bge-reranker-v2-m3-ONNX", revision="6f5ff65298512715a1e669753bc754d2bc8f367b", graph="onnx/model_int8.onnx", tokenizer="tokenizer.json",
                               files=[], licence="Apache-2.0 (BAAI/bge-reranker-v2-m3)"),
    "qwen3-embedding-0.6b": dict(repo="onnx-community/Qwen3-Embedding-0.6B-ONNX", revision="c25a394dd583836952667c12f008335071b3f43d", graph="onnx/model_int8.onnx", tokenizer="tokenizer.json",
                                 files=[], pooling="last", doc_prefix="", licence="Apache-2.0 (base model Qwen/Qwen3-Embedding-0.6B; the ONNX repo declares none)",
                                 query_prefix="Instruct: Given a question about a software system, retrieve the code or documentation that answers it\nQuery:"),
}
EMBED_MAX_TOKENS = 512  # chunk text is truncated to this many tokens (path + symbol come first)
EMBED_BATCH = 4  # texts per model call; peak RSS grows with it (16: 4.8 GB cold embed on machine A, 4: about 2 GB, see eval/results/phase8-gate.md)
EMBED_FLUSH = 64  # texts embedded and committed to the cache together
KEY_BATCH = 500  # keys per IN (...) query on the cache
EMBED_POLL_SECONDS = 5
TOUCH_SECONDS = 3600  # how often the worker refreshes last_used of cached vectors in use
CACHE_PRUNE_DAYS = 30  # vectors unused this long are dropped at daemon start
VEC_CANDIDATES = 100  # vector hits taken before fusion
RRF_K = 60
RRF_WEIGHTS = {"bm25": 0.5, "vec": 2.0, "sym": 1.0}  # per-list weight in fusion, tuned in phase 7 (eval/results/phase7-gate.md; sym 0.5-2 makes no difference)
BM25_WEIGHTS = (2.0, 1.0, 0.5)  # FTS columns path, body, idents (design D6)
RERANK_MODEL = "bge-reranker-v2-m3"
RERANK_TOP = 20  # fused chunks sent to the reranker
RERANK_CHARS = 2000  # chunk text given to the reranker (it truncates to EMBED_MAX_TOKENS tokens anyway)
RESPONSE_CHARS = 16000  # whole serialized `search` response (design D10)
MD_HEADING = re.compile(r"^(#{1,3})[ \t]+(.+?)[ \t#]*$")  # H1-H3
OPENAPI_HINT = re.compile(r"""^\s*\{?\s*["']?(openapi|swagger)["']?\s*:""", re.M)  # cheap pre-check before yaml parse
DOC_EXT = {".md", ".markdown", ".txt", ".rst", ".adoc", ".pdf", ".docx", ".doc"}  # documents: never indexed (code-only scope)
LANGS = {".java": "java", ".py": "python", ".js": "javascript", ".ts": "typescript", ".tsx": "typescript", ".go": "go",
         ".kt": "kotlin", ".xml": "xml", ".yaml": "yaml", ".yml": "yaml", ".json": "json",
         ".sql": "sql", ".properties": "properties", ".sh": "shell", ".gradle": "gradle", ".html": "html"}
# Vietnamese-only letters (Latin letters with Vietnamese diacritics, đ); words containing one are dropped from indexed/embedded text
VI_CHAR = re.compile(r"[ăâđêôơưàáảãạằắẳẵặầấẩẫậèéẻẽẹềếểễệìíỉĩịòóỏõọồốổỗộờớởỡợùúủũụừứửữựỳýỷỹỵ]", re.I)
# Code graph (phase 5, design D11)
MIN_SYMBOL = 4  # shorter names are never graph edges or symbol-match terms
STOP_NAMES = {"get", "set", "init", "main", "run", "handle", "new", "test", "string", "self", "this"}
SYMBOL_CANDIDATES = 50  # symbol matches taken before fusion
RELATED_LIMIT = 50  # max locations per list returned by `related`
GRAPH_TABLES = ("symbols", "edges", "routes", "consts")  # tables whose rows belong to a file
JAVA_DECLS = {"class_declaration", "interface_declaration", "enum_declaration", "record_declaration", "method_declaration", "constructor_declaration"}
JAXRS = {m.upper() for m in HTTP_METHODS}  # JAX-RS verb annotations (@GET ...); the only server framework in the corpus inventory
# a string literal is a client route candidate when it is a path (optionally behind scheme://host) without whitespace
CLIENT_LITERAL = re.compile(r"^(?:[a-z][a-z0-9+.-]*://[^/\s]*)?/[^\s]+$", re.I)
ROUTE_HOST = re.compile(r"^[a-z][a-z0-9+.-]*://[^/]*", re.I)
ROUTE_PARAM = re.compile(r"^(?:\{.*\}|\$\{.*\}|:\w.*|<.*>|%[sd]|\d+)$")  # {id} {id:int} ${id} :id <id> %s 12 as one path segment
ROUTE_TOKEN = re.compile(r'"(?:[^"\\]|\\.)*"|[A-Za-z_][\w.]*|[+()]')  # tokens of a Java string-constant expression
# client call whose name carries the HTTP verb (getMono, postAbs, putFlux ...); bare get/put/delete are Map / List methods, so not matched.
# A call with an `HttpMethod.X` argument (requestToMono, getFlux) takes X from it instead.
VERB_CALL = re.compile(r"^(get|post|put|patch|delete|head|options)(Mono|Flux|Uni|Multi|Abs|Json|WithAccessToken)+$")
CONST_NAME = re.compile(r"^(?:[A-Z]\w*\.)*[A-Z][A-Z0-9_]+$")  # CONST or Cls.CONST: a `+` expression with one is a client path candidate
PATH_KEEPING_CALLS = {"replace", "replaceAll", "formatted", "trim", "toString"}  # `Uri.X.replace("{id}", id)` keeps X's route
IDENT_PARTS = re.compile(r"[A-Z]+(?=[A-Z][a-z])|[A-Z]?[a-z]+|[A-Z]+|\d+")


def load() -> dict:
    cfg = tomllib.loads(CONFIG.read_text()) if CONFIG.exists() else {}
    return {"port": int(cfg.get("port", DEFAULT_PORT)), "repos": cfg.get("repos", []),
            "model": os.environ.get("CONTEXT_ENGINE_MODEL") or cfg.get("model", MODEL), "device": cfg.get("device", "cpu"),
            "threads": int(os.environ.get("CONTEXT_ENGINE_THREADS") or cfg.get("threads", os.cpu_count() or 4)),
            "rerank": os.environ.get("CONTEXT_ENGINE_RERANK", str(cfg.get("rerank", False))).lower() in ("1", "true", "yes")}


def _save(cfg: dict) -> None:
    HOME.mkdir(parents=True, exist_ok=True)
    out = [f"port = {cfg['port']}\n"]
    raw = tomllib.loads(CONFIG.read_text()) if CONFIG.exists() else {}
    out += [f"{k} = {json.dumps(raw[k])}\n" for k in ("model", "device", "threads", "models_dir") if k in raw]
    out += [f"rerank = {str(raw['rerank']).lower()}\n"] if "rerank" in raw else []  # keep user-set keys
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
