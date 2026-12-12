//! Settings and every named constant of the engine.
//!
//! Paths under the home dir (`~/.context-engine`, override with `CONTEXT_ENGINE_HOME`) and the model dir (see
//! [`models_dir`]), port, file-selection constants, language map, identifier regexes, and reading/writing
//! `config.toml` (port + `[[repos]]` name/path registry). Mirrors Python's `config.py`.
use anyhow::{Context, Result, bail};
use regex::Regex;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;
use std::time::Duration;

fn re(p: &str) -> Regex {
    Regex::new(p).expect("constant regex")
}

pub const HOST: &str = "127.0.0.1"; // not configurable: loopback only
pub const DEFAULT_PORT: u16 = 6700;
pub const MAX_SIZE: u64 = 1 << 20;
pub const BUILTIN_EXCLUDE: &[&str] = &[
    "**/node_modules/**",
    "**/vendor/**",
    "**/dist/**",
    "**/build/**",
    "**/target/**",
    "**/.venv/**",
    "**/__pycache__/**",
    "*.min.js",
    "*.min.css",
    "*.map",
    "*.lock",
    "package-lock.json",
    "yarn.lock",
    "pnpm-lock.yaml",
    "go.sum",
    "poetry.lock",
    "uv.lock",
    "Cargo.lock",
    "*.pb.go",
    "*_pb2.py",
    "*.g.dart",
    "*.generated.*",
    "*.snap",
    "*.svg",
    "*.ipynb",
];
pub static GENERATED: LazyLock<Regex> =
    LazyLock::new(|| re(r"(?i)(code generated|do not edit|@generated|auto-generated)"));
pub const LOCK_WAIT: Duration = Duration::from_secs(30); // how long `reindex` waits for the lock
pub const POLL_SECONDS: u64 = 5; // incremental scan interval
pub const CHUNK_MAX: usize = 150; // max lines of a code chunk
pub const WIN: usize = 60; // fallback line window
pub const OVERLAP: usize = 10; // fallback line window overlap
pub const ERR_RATIO: f64 = 0.3; // parse-error line share above which tree-sitter output is discarded
pub const TS_LANGS: &[(&str, &str)] = &[("java", "java")]; // file lang -> tree-sitter grammar
pub const HTTP_METHODS: &[&str] = &[
    "get", "put", "post", "delete", "patch", "head", "options", "trace",
];
pub const CANDIDATES: usize = 100; // chunk hits fetched from FTS before grouping by file
pub const FILE_CHUNKS: usize = 3; // max chunks returned per file
pub const SNIPPET_LINES: usize = 3;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pooling {
    Mean,
    Cls,
    Last,
}

pub struct ModelSpec {
    pub name: &'static str,
    pub repo: &'static str,
    pub revision: &'static str, // Hugging Face commit; part of the vector cache key
    pub graph: &'static str,
    pub tokenizer: &'static str,
    pub files: &'static [&'static str], // extra files (external data) next to the graph
    pub pooling: Pooling,
    pub query_prefix: &'static str,
    pub doc_prefix: &'static str,
    pub licence: &'static str,
}
pub const MODEL: &str = "qwen3-embedding-0.6b"; // config.toml `model` / env CONTEXT_ENGINE_MODEL override
pub const MODEL_SPECS: &[ModelSpec] = &[
    ModelSpec {
        name: "multilingual-e5-small",
        repo: "intfloat/multilingual-e5-small",
        revision: "614241f622f53c4eeff9890bdc4f31cfecc418b3",
        graph: "onnx/model_qint8_avx512_vnni.onnx",
        tokenizer: "onnx/tokenizer.json",
        files: &[],
        pooling: Pooling::Mean,
        query_prefix: "query: ",
        doc_prefix: "passage: ",
        licence: "MIT",
    },
    ModelSpec {
        name: "qwen3-embedding-0.6b",
        repo: "onnx-community/Qwen3-Embedding-0.6B-ONNX",
        revision: "c25a394dd583836952667c12f008335071b3f43d",
        graph: "onnx/model_int8.onnx",
        tokenizer: "tokenizer.json",
        files: &[],
        pooling: Pooling::Last,
        query_prefix: "Instruct: Given a question about a software system, retrieve the code or documentation that answers it\nQuery:",
        doc_prefix: "",
        licence: "Apache-2.0 (base model Qwen/Qwen3-Embedding-0.6B; the ONNX repo declares none)",
    },
];
pub const EMBED_MAX_TOKENS: usize = 512; // chunk text is truncated to this many tokens (path + symbol come first)
pub const EMBED_BATCH: usize = 4; // texts per model call; peak RSS grows with it
pub const EMBED_FLUSH: usize = 64; // texts embedded and committed to the cache together
pub const KEY_BATCH: usize = 500; // keys per IN (...) query on the cache
pub const EMBED_POLL_SECONDS: u64 = 5;
pub const TOUCH_SECONDS: u64 = 3600; // how often the worker refreshes last_used of cached vectors in use
pub const CACHE_PRUNE_DAYS: u64 = 30; // vectors unused this long are dropped at daemon start
pub const VEC_CANDIDATES: usize = 100; // vector hits taken before fusion
pub const RRF_K: f64 = 60.0;
pub struct RrfWeights {
    pub bm25: f64,
    pub vec: f64,
    pub sym: f64,
}
impl RrfWeights {
    /// weight of a fusion signal (`bm25`, `vec`, `sym`)
    pub fn of(&self, signal: &str) -> f64 {
        match signal {
            "bm25" => self.bm25,
            "vec" => self.vec,
            _ => self.sym,
        }
    }
}
pub const RRF_WEIGHTS: RrfWeights = RrfWeights {
    bm25: 0.5,
    vec: 2.0,
    sym: 1.0,
}; // per-list weight in fusion
pub const BM25_WEIGHTS: (f64, f64, f64) = (2.0, 1.0, 0.5); // FTS columns path, body, idents
pub const RESPONSE_CHARS: usize = 16000; // whole serialized `search` response
pub static OPENAPI_HINT: LazyLock<Regex> =
    LazyLock::new(|| re(r#"(?m)^\s*\{?\s*["']?(openapi|swagger)["']?\s*:"#)); // cheap pre-check before yaml parse
pub const DOC_EXT: &[&str] = &[
    ".md",
    ".markdown",
    ".txt",
    ".rst",
    ".adoc",
    ".pdf",
    ".docx",
    ".doc",
]; // never indexed (code-only scope)
pub const LANGS: &[(&str, &str)] = &[
    (".java", "java"),
    (".py", "python"),
    (".js", "javascript"),
    (".ts", "typescript"),
    (".tsx", "typescript"),
    (".go", "go"),
    (".kt", "kotlin"),
    (".xml", "xml"),
    (".yaml", "yaml"),
    (".yml", "yaml"),
    (".json", "json"),
    (".sql", "sql"),
    (".properties", "properties"),
    (".sh", "shell"),
    (".gradle", "gradle"),
    (".html", "html"),
];
/// Vietnamese-only letters; words containing one are dropped from indexed/embedded text
pub static VI_CHAR: LazyLock<Regex> = LazyLock::new(|| {
    re(r"(?i)[ăâđêôơưàáảãạằắẳẵặầấẩẫậèéẻẽẹềếểễệìíỉĩịòóỏõọồốổỗộờớởỡợùúủũụừứửữựỳýỷỹỵ]")
});
/// Unicode nonspacing marks (category Mn): what `text::fold` drops after NFD (Python filters `unicodedata.category == "Mn"`)
pub static MARK_NONSPACING: LazyLock<Regex> = LazyLock::new(|| re(r"\p{Mn}"));
pub static WORD: LazyLock<Regex> = LazyLock::new(|| re(r"\w+"));
/// letters and digits without `_`: the words of a search query (`retrieve::lexical::tokens`)
pub static TOKEN_WORD: LazyLock<Regex> = LazyLock::new(|| re(r"[^\W_]+"));
/// start of a compound identifier (a letter, then word characters), for `text::idents`
pub static IDENT_WORD: LazyLock<Regex> = LazyLock::new(|| re(r"[^\W\d_]\w*"));
pub static DIGIT: LazyLock<Regex> = LazyLock::new(|| re(r"^\d$"));
// Code graph
pub const MIN_SYMBOL: usize = 4; // shorter names are never graph edges or symbol-match terms
pub const STOP_NAMES: &[&str] = &[
    "get", "set", "init", "main", "run", "handle", "new", "test", "string", "self", "this",
];
/// identifier-shaped words of a query, for the symbol retriever
pub static SYMBOL_WORD: LazyLock<Regex> = LazyLock::new(|| re(r"[A-Za-z][A-Za-z0-9_]*"));
/// camelCase or snake_case: the words of a query that may name a symbol without a keyword
pub static SYMBOL_SHAPED: LazyLock<Regex> = LazyLock::new(|| re(r"[a-z][A-Z]|_"));
pub const SYMBOL_CANDIDATES: usize = 50; // symbol matches taken before fusion
pub const RELATED_LIMIT: usize = 50; // max locations per list returned by `related`
pub const GRAPH_TABLES: &[&str] = &["symbols", "edges", "routes", "consts"]; // tables whose rows belong to a file
pub const JAVA_DECLS: &[&str] = &[
    "class_declaration",
    "interface_declaration",
    "enum_declaration",
    "record_declaration",
    "method_declaration",
    "constructor_declaration",
];
pub const JAXRS: &[&str] = &[
    "GET", "PUT", "POST", "DELETE", "PATCH", "HEAD", "OPTIONS", "TRACE",
]; // JAX-RS verb annotations
/// a string literal is a client route candidate when it is a path (optionally behind scheme://host) without whitespace
pub static CLIENT_LITERAL: LazyLock<Regex> =
    LazyLock::new(|| re(r"(?i)^(?:[a-z][a-z0-9+.-]*://[^/\s]*)?/[^\s]+$"));
pub static ROUTE_HOST: LazyLock<Regex> = LazyLock::new(|| re(r"(?i)^[a-z][a-z0-9+.-]*://[^/]*"));
/// `{id}` `{id:int}` `${id}` `:id` `<id>` `%s` `12` as one path segment
pub static ROUTE_PARAM: LazyLock<Regex> =
    LazyLock::new(|| re(r"^(?:\{.*\}|\$\{.*\}|:\w.*|<.*>|%[sd]|\d+)$"));
/// tokens of a Java string-constant expression
pub static ROUTE_TOKEN: LazyLock<Regex> =
    LazyLock::new(|| re(r#""(?:[^"\\]|\\.)*"|[A-Za-z_][\w.]*|[+()]"#));
/// client call whose name carries the HTTP verb (getMono, postAbs ...); bare get/put/delete are Map / List methods
pub static VERB_CALL: LazyLock<Regex> = LazyLock::new(|| {
    re(r"^(get|post|put|patch|delete|head|options)(Mono|Flux|Uni|Multi|Abs|Json|WithAccessToken)+$")
});
/// CONST or Cls.CONST: a `+` expression with one is a client path candidate
pub static CONST_NAME: LazyLock<Regex> = LazyLock::new(|| re(r"^(?:[A-Z]\w*\.)*[A-Z][A-Z0-9_]+$"));
pub const PATH_KEEPING_CALLS: &[&str] = &["replace", "replaceAll", "formatted", "trim", "toString"]; // `Uri.X.replace("{id}", id)` keeps X's route

// ---- server text (the MCP contract, copied from Python) -----------------------------------------------------

pub const SEARCH_DESCRIPTION: &str = "Search all indexed repos; returns ranked chunks {repo, path, start_line, end_line, symbol, kind, score, why, snippet}, grouped by file (<=3 chunks per file).";
pub const RELATED_DESCRIPTION: &str = "Code graph lookup. With `symbol`: {found, definitions, callers, callees, inherited_by, imported_by}; with `route`: {found, route, handlers, clients}\n(clients = string literals in any repo that normalise to the same path; client `method` is the verb of the call that receives the literal, e.g. `caller.getMono(...)` -> GET, or null when no verb call is found - a null-method client is returned for every method). Locations are {repo, path, line, symbol}. Unknown names give found=false.";
pub const INDEX_STATUS_DESCRIPTION: &str = "Per-repo file/chunk counts, last scan time and errors.";
pub const SERVER_NAME: &str = "context-engine";
pub const SERVER_INSTRUCTIONS: &str =
    "Search registered code repos. Pass likely English identifiers in `keywords`.";
pub const INDEXER_BUSY: &str =
    "indexer is busy (daemon initial index in progress), try again later";

// ---- paths -------------------------------------------------------------------------------------------------

/// `~` / `~/x` -> `$HOME` / `$HOME/x` (Python's `Path.expanduser`)
pub fn expand_user(p: &str) -> PathBuf {
    match (p.strip_prefix('~'), std::env::var_os("HOME")) {
        (Some(rest), Some(h)) if rest.is_empty() || rest.starts_with('/') => {
            PathBuf::from(h).join(rest.trim_start_matches('/'))
        }
        _ => PathBuf::from(p),
    }
}

/// `CONTEXT_ENGINE_HOME`, default `~/.context-engine`; read on each call so tests can point it elsewhere
pub fn home() -> PathBuf {
    expand_user(
        &std::env::var("CONTEXT_ENGINE_HOME").unwrap_or_else(|_| "~/.context-engine".into()),
    )
}
pub fn config_path() -> PathBuf {
    home().join("config.toml")
}
pub fn db_path() -> PathBuf {
    home().join("index.db")
}
/// content-addressed vectors; survives index.db rebuilds
pub fn cache_db_path() -> PathBuf {
    home().join("embed-cache.db")
}
pub fn log_path() -> PathBuf {
    home().join("daemon.log")
}
/// flock: one index writer at a time (daemon pass or reindex)
pub fn lock_path() -> PathBuf {
    home().join("index.lock")
}

type Env<'a> = &'a dyn Fn(&str) -> Option<String>;
fn process_env(k: &str) -> Option<String> {
    std::env::var(k).ok().filter(|v| !v.is_empty())
}

fn read_table(cfg_path: &Path) -> Result<toml::Table> {
    if !cfg_path.exists() {
        return Ok(toml::Table::new());
    }
    let text = std::fs::read_to_string(cfg_path)
        .with_context(|| format!("read {}", cfg_path.display()))?;
    text.parse()
        .with_context(|| format!("parse {}", cfg_path.display()))
}

/// Model dir: env `CONTEXT_ENGINE_MODELS` > config.toml `models_dir` (relative = to config.toml's folder) > `home/models`.
/// No dev-checkout fallback: this tree never looks at a Python folder.
pub fn models_dir_with(home: &Path, cfg_path: &Path, env: Env) -> Result<PathBuf> {
    if let Some(e) = env("CONTEXT_ENGINE_MODELS") {
        return Ok(expand_user(&e));
    }
    if let Some(d) = read_table(cfg_path)?
        .get("models_dir")
        .and_then(|v| v.as_str())
        .filter(|d| !d.is_empty())
    {
        let p = expand_user(d);
        return Ok(if p.is_absolute() {
            p
        } else {
            cfg_path.parent().unwrap_or(Path::new("")).join(p)
        });
    }
    Ok(home.join("models"))
}
pub fn models_dir() -> Result<PathBuf> {
    models_dir_with(&home(), &config_path(), &process_env)
}

// ---- config.toml -------------------------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Repo {
    pub name: String,
    pub path: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Config {
    pub port: u16,
    pub repos: Vec<Repo>,
    pub model: String,
    pub device: String,
    pub threads: usize,
}

pub fn load_with(cfg_path: &Path, env: Env) -> Result<Config> {
    let t = read_table(cfg_path)?;
    let text = |k: &str| t.get(k).and_then(|v| v.as_str()).map(String::from);
    let int = |k: &str| t.get(k).and_then(|v| v.as_integer());
    let threads = match env("CONTEXT_ENGINE_THREADS") {
        Some(v) => v
            .trim()
            .parse()
            .with_context(|| format!("CONTEXT_ENGINE_THREADS: {v}"))?,
        None => int("threads")
            .map(|n| n as usize)
            .unwrap_or_else(|| std::thread::available_parallelism().map_or(4, |n| n.get())),
    };
    let mut repos = vec![];
    for r in t
        .get("repos")
        .and_then(|v| v.as_array())
        .into_iter()
        .flatten()
    {
        match (
            r.get("name").and_then(|v| v.as_str()),
            r.get("path").and_then(|v| v.as_str()),
        ) {
            (Some(name), Some(path)) => repos.push(Repo {
                name: name.into(),
                path: path.into(),
            }),
            _ => bail!(
                "{}: every [[repos]] needs name and path",
                cfg_path.display()
            ),
        }
    }
    Ok(Config {
        port: int("port").map_or(DEFAULT_PORT, |p| p as u16),
        repos,
        model: env("CONTEXT_ENGINE_MODEL")
            .or_else(|| text("model"))
            .unwrap_or_else(|| MODEL.into()),
        device: text("device").unwrap_or_else(|| "cpu".into()),
        threads,
    })
}
pub fn load() -> Result<Config> {
    load_with(&config_path(), &process_env)
}

/// Python's `json.dumps` (ensure_ascii) form of a string: a valid TOML basic string. Astral chars use `\U`
/// (Python writes a surrogate pair, which TOML rejects).
fn quote(s: &str) -> String {
    let mut o = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => o.push_str("\\\""),
            '\\' => o.push_str("\\\\"),
            '\n' => o.push_str("\\n"),
            '\r' => o.push_str("\\r"),
            '\t' => o.push_str("\\t"),
            '\u{8}' => o.push_str("\\b"),
            '\u{c}' => o.push_str("\\f"),
            ' '..='~' => o.push(c),
            c if (c as u32) < 0x10000 => o.push_str(&format!("\\u{:04x}", c as u32)),
            c => o.push_str(&format!("\\U{:08x}", c as u32)),
        }
    }
    o + "\""
}

/// Write `config.toml` in Python's `config._save` format: port line, preserved `model`/`device`/`threads`/`models_dir`
/// lines, one `[[repos]]` table per repo.
pub fn save_at(cfg_path: &Path, cfg: &Config) -> Result<()> {
    let raw = read_table(cfg_path)?;
    let mut out = format!("port = {}\n", cfg.port);
    for k in ["model", "device", "threads", "models_dir"] {
        match raw.get(k) {
            Some(toml::Value::String(s)) => out += &format!("{k} = {}\n", quote(s)),
            Some(v) => out += &format!("{k} = {v}\n"),
            None => {}
        }
    }
    for r in &cfg.repos {
        out += &format!(
            "\n[[repos]]\nname = {}\npath = {}\n",
            quote(&r.name),
            quote(&r.path)
        );
    }
    if let Some(dir) = cfg_path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    std::fs::write(cfg_path, out).with_context(|| format!("write {}", cfg_path.display()))
}

pub fn add_repo_at(cfg_path: &Path, path: &str, name: Option<&str>) -> Result<String> {
    let expanded = expand_user(path);
    let p = std::fs::canonicalize(&expanded).or_else(|_| std::path::absolute(&expanded))?;
    let name = name.map(String::from).unwrap_or_else(|| {
        p.file_name()
            .map_or(String::new(), |n| n.to_string_lossy().into())
    });
    let mut cfg = load_with(cfg_path, &process_env)?;
    if cfg.repos.iter().any(|r| r.name == name) {
        bail!("repo name already registered: {name}");
    }
    if !p.is_dir() || !crate::sources::is_git_tree(&p.to_string_lossy()) {
        bail!("not a git working tree: {}", p.display());
    }
    cfg.repos.push(Repo {
        name: name.clone(),
        path: p.to_string_lossy().into(),
    });
    save_at(cfg_path, &cfg)?;
    Ok(name)
}
pub fn add_repo(path: &str, name: Option<&str>) -> Result<String> {
    add_repo_at(&config_path(), path, name)
}

pub fn remove_repo_at(cfg_path: &Path, name: &str) -> Result<()> {
    let mut cfg = load_with(cfg_path, &process_env)?;
    if !cfg.repos.iter().any(|r| r.name == name) {
        bail!("unknown repo: {name}");
    }
    cfg.repos.retain(|r| r.name != name);
    save_at(cfg_path, &cfg)
}
pub fn remove_repo(name: &str) -> Result<()> {
    remove_repo_at(&config_path(), name)
}
