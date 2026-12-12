mod common;
use anyhow::Result;
use common::{git, repo, write};
use context_engine::config::Repo;
use context_engine::embedding::Embed;
use context_engine::ingest::embed;
use context_engine::ingest::sync::{State, Syncer};
use context_engine::retrieve::semantic::Semantic;
use context_engine::retrieve::{Hit, lexical};
use context_engine::store;
use rusqlite::Connection;
use std::collections::BTreeSet;
use std::path::Path;
use std::sync::Mutex;

struct Fake;

impl Embed for Fake {
    fn name(&self) -> &str {
        "fake"
    }

    /// deterministic per text, unit length
    fn embed(&self, texts: &[String], _query: bool) -> Result<Vec<Vec<f32>>> {
        Ok(texts
            .iter()
            .map(|t| {
                let n = t.chars().count();
                let v = [(n % 7 + 1) as f32, (n % 5 + 1) as f32, 1.0, 1.0];
                let norm = v.iter().map(|x| x * x).sum::<f32>().sqrt();
                v.iter().map(|x| x / norm).collect()
            })
            .collect())
    }
}

fn add_repo(tmp: &Path, name: &str, files: &[(&str, &str)]) -> Repo {
    let files: Vec<(&str, String)> = files.iter().map(|(p, t)| (*p, t.to_string())).collect();
    let r = repo(tmp, name, &files);
    git(&r, &["add", "-A"]);
    Repo {
        name: name.into(),
        path: r.to_string_lossy().into(),
    }
}

fn index(repos: &[Repo], db: &Connection, cache: &Connection) {
    Syncer::new().sync_all(&Mutex::new(State::default()), repos, db, None, false);
    embed::embed_pass(db, cache, repos, &Fake).unwrap();
}

#[derive(Default)]
struct F<'a> {
    repos: &'a [&'a str],
    langs: &'a [&'a str],
    g: Option<&'a str>,
    kind: Option<&'a str>,
}

fn h(sem: &Semantic, db: &Connection, f: F) -> BTreeSet<(String, String)> {
    let own = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    let hits: Vec<Hit> = sem
        .hits_with(
            db,
            &Fake,
            "refund",
            &[],
            &own(f.repos),
            &own(f.langs),
            f.g,
            f.kind,
        )
        .unwrap();
    hits.into_iter().map(|x| (x.repo, x.path)).collect()
}

fn set(v: &[(&str, &str)]) -> BTreeSet<(String, String)> {
    v.iter()
        .map(|(a, b)| (a.to_string(), b.to_string()))
        .collect()
}

#[test]
fn test_filters_and_incremental_matrix() {
    let tmp = tempfile::tempdir().unwrap();
    let a = add_repo(
        tmp.path(),
        "a",
        &[
            ("A.java", "class A { void refund() {} }\n"),
            (
                "openapi.yaml",
                "openapi: 3.0.0\npaths:\n  /refunds:\n    post:\n      summary: create refund\n",
            ),
            ("a.md", "# Refund docs\n"),
        ],
    );
    let b = add_repo(
        tmp.path(),
        "b",
        &[("B.java", "class B { void refund() {} }\n")],
    );
    let repos = vec![a, b];
    let db = store::connect_at(&tmp.path().join("i.db"), true).unwrap();
    let cache = store::connect_cache_at(&tmp.path().join("c.db")).unwrap();
    let sem = Semantic::at(tmp.path().join("c.db"));
    index(&repos, &db, &cache);
    assert_eq!(
        h(&sem, &db, F::default()),
        set(&[("a", "A.java"), ("a", "openapi.yaml"), ("b", "B.java")])
    );
    assert_eq!(
        h(
            &sem,
            &db,
            F {
                repos: &["a"],
                ..F::default()
            }
        ),
        set(&[("a", "A.java"), ("a", "openapi.yaml")])
    );
    assert_eq!(
        h(
            &sem,
            &db,
            F {
                kind: Some("api"),
                ..F::default()
            }
        ),
        set(&[("a", "openapi.yaml")])
    );
    assert_eq!(
        h(
            &sem,
            &db,
            F {
                g: Some("*.java"),
                repos: &["b"],
                ..F::default()
            }
        ),
        set(&[("b", "B.java")])
    );
    assert_eq!(
        h(
            &sem,
            &db,
            F {
                langs: &["java"],
                ..F::default()
            }
        ),
        set(&[("a", "A.java"), ("b", "B.java")])
    );
    let (before_rows, before_m, dim) = sem.snapshot().unwrap();
    write(
        Path::new(&repos[1].path),
        "C.java",
        "class C { void chargeback() {} }\n",
    );
    git(Path::new(&repos[1].path), &["add", "-A"]);
    index(&repos, &db, &cache);
    assert!(h(&sem, &db, F::default()).contains(&("b".to_string(), "C.java".to_string()))); // new chunk picked up
    let (rows, m, _) = sem.snapshot().unwrap();
    assert_eq!(rows.len(), before_rows.len() + 1); // old rows copied from the previous matrix, one new row
    for (k, j) in &before_rows {
        let i = rows[k];
        assert_eq!(m[i * dim..(i + 1) * dim], before_m[j * dim..(j + 1) * dim]);
    }
}

#[test]
fn test_path_glob_same_as_lexical() {
    let tmp = tempfile::tempdir().unwrap();
    let r = add_repo(
        tmp.path(),
        "a",
        &[("A.java", "class A { void refund() {} }\n")],
    );
    let root = Path::new(&r.path);
    write(root, "src/B.java", "class B { void refund() {} }\n");
    write(root, "src/x/C.java", "class C { void refund() {} }\n");
    git(root, &["add", "-A"]);
    let db = store::connect_at(&tmp.path().join("i.db"), true).unwrap();
    let cache = store::connect_cache_at(&tmp.path().join("c.db")).unwrap();
    let sem = Semantic::at(tmp.path().join("c.db"));
    index(&[r], &db, &cache);
    for g in ["*.java", "src/*.java", "src/**/*.java", "A.java", "*/x/*"] {
        let vec: BTreeSet<String> = h(
            &sem,
            &db,
            F {
                g: Some(g),
                ..F::default()
            },
        )
        .into_iter()
        .map(|x| x.1)
        .collect();
        let lex: BTreeSet<String> =
            lexical::hits(&db, &["refund".to_string()], &[], &[], Some(g), None)
                .unwrap()
                .into_iter()
                .map(|x| x.path)
                .collect();
        assert_eq!(vec, lex, "{g}");
    }
}
