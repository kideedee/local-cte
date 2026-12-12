use context_engine::config::{self, Config, Repo};
use serde_json::Value;
use std::path::{Path, PathBuf};

fn fixture(name: &str) -> Value {
    serde_json::from_str(
        &std::fs::read_to_string(
            Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("tests/fixtures")
                .join(name),
        )
        .unwrap(),
    )
    .unwrap()
}

fn no_env(_: &str) -> Option<String> {
    None
}

#[test]
fn test_models_dir_precedence() {
    let t = tempfile::tempdir().unwrap();
    let (home, cfg) = (t.path().join("home"), t.path().join("config.toml"));
    let dir =
        |env: &dyn Fn(&str) -> Option<String>| config::models_dir_with(&home, &cfg, env).unwrap();
    assert_eq!(dir(&no_env), home.join("models")); // no dev-checkout fallback
    std::fs::write(
        &cfg,
        format!("models_dir = \"{}\"\n", t.path().join("toml").display()),
    )
    .unwrap();
    assert_eq!(dir(&no_env), t.path().join("toml"));
    std::fs::write(&cfg, "models_dir = \"m\"\n").unwrap(); // relative: to the config folder, not the cwd
    assert_eq!(dir(&no_env), t.path().join("m"));
    let env = t.path().join("env").to_string_lossy().to_string();
    assert_eq!(
        dir(&|k| (k == "CONTEXT_ENGINE_MODELS").then(|| env.clone())),
        t.path().join("env")
    );
}

#[test]
fn test_threads() {
    let t = tempfile::tempdir().unwrap();
    let cfg = t.path().join("config.toml");
    assert!(config::load_with(&cfg, &no_env).unwrap().threads >= 1);
    std::fs::write(&cfg, "threads = 3\n").unwrap();
    assert_eq!(config::load_with(&cfg, &no_env).unwrap().threads, 3);
    assert_eq!(
        config::load_with(&cfg, &|k| (k == "CONTEXT_ENGINE_THREADS")
            .then(|| "2".into()))
        .unwrap()
        .threads,
        2
    );
}

#[test]
fn test_config_written_by_rust_is_readable_by_python() {
    let f = fixture("config.json");
    let t = tempfile::tempdir().unwrap();
    let cfg = t.path().join("config.toml");
    std::fs::write(&cfg, f["pre"].as_str().unwrap()).unwrap();
    let repos = f["repos"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| Repo {
            name: r["name"].as_str().unwrap().into(),
            path: r["path"].as_str().unwrap().into(),
        })
        .collect::<Vec<_>>();
    let c = Config {
        port: f["port"].as_u64().unwrap() as u16,
        repos: repos.clone(),
        model: String::new(),
        device: String::new(),
        threads: 0,
    };
    config::save_at(&cfg, &c).unwrap();
    assert_eq!(
        std::fs::read_to_string(&cfg).unwrap(),
        f["out"].as_str().unwrap()
    ); // byte-identical to Python's `_save`
    let back = config::load_with(&cfg, &no_env).unwrap();
    assert_eq!(
        (back.repos, back.model.as_str(), back.threads, back.port),
        (repos, "multilingual-e5-small", 3, 6701)
    );
}

#[test]
fn test_config_written_by_python_is_used_as_is() {
    let t = tempfile::tempdir().unwrap();
    let cfg = t.path().join("config.toml");
    std::fs::write(&cfg, "port = 6701\n\n[[repos]]\nname = \"b\"\npath = \"/y\"\n\n[[repos]]\nname = \"a\"\npath = \"/x\"\n").unwrap();
    let names: Vec<_> = config::load_with(&cfg, &no_env)
        .unwrap()
        .repos
        .into_iter()
        .map(|r| r.name)
        .collect();
    assert_eq!(names, ["b", "a"]); // file order
}

#[test]
fn test_repo_registry_errors() {
    let t = tempfile::tempdir().unwrap();
    let cfg: PathBuf = t.path().join("config.toml");
    let err = |r: anyhow::Result<_>| r.map(|_: String| ()).unwrap_err().to_string();
    assert_eq!(
        err(config::add_repo_at(&cfg, t.path().to_str().unwrap(), None)),
        format!(
            "not a git working tree: {}",
            std::fs::canonicalize(t.path()).unwrap().display()
        )
    );
    assert_eq!(
        config::remove_repo_at(&cfg, "nope")
            .unwrap_err()
            .to_string(),
        "unknown repo: nope"
    );
    std::fs::write(&cfg, "[[repos]]\nname = \"a\"\npath = \"/x\"\n").unwrap();
    assert_eq!(
        err(config::add_repo_at(&cfg, "/", Some("a"))),
        "repo name already registered: a"
    );
    config::remove_repo_at(&cfg, "a").unwrap();
    assert!(config::load_with(&cfg, &no_env).unwrap().repos.is_empty());
}
