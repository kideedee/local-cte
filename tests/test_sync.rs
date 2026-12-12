mod common;
use anyhow::bail;
use common::{commit_all, repo, write};
use context_engine::config::Repo;
use context_engine::ingest::select::read_if_indexable;
use context_engine::ingest::sync::{State, Syncer, index_file};
use context_engine::store;
use rusqlite::Connection;
use std::collections::BTreeSet;
use std::path::Path;
use std::sync::Mutex;

fn open(tmp: &Path) -> Connection {
    store::connect_at(&tmp.join("i.db"), true).unwrap()
}

fn files(db: &Connection, repo: &str) -> BTreeSet<String> {
    store::repo_files(db, repo).unwrap().into_keys().collect()
}

fn set(v: &[&str]) -> BTreeSet<String> {
    v.iter().map(|s| s.to_string()).collect()
}

fn count(db: &Connection, sql: &str) -> i64 {
    db.query_row(sql, [], |r| r.get(0)).unwrap()
}

fn sync(s: &mut Syncer, db: &Connection, r: &Path, full: bool) -> usize {
    s.sync_repo(db, "r", r.to_str().unwrap(), full).unwrap()
}

#[test]
fn test_edit_add_delete() {
    let tmp = tempfile::tempdir().unwrap();
    let r = repo(
        tmp.path(),
        "r",
        &[
            ("A.java", "class A {}\n".into()),
            ("n.yml", "# hi\n".into()),
        ],
    );
    commit_all(&r);
    let (db, mut s) = (open(tmp.path()), Syncer::new());
    assert_eq!(sync(&mut s, &db, &r, false), 2);
    assert_eq!(sync(&mut s, &db, &r, false), 0);
    write(&r, "A.java", "class A { int chargebackWindow; }\n");
    write(&r, "B.java", "class B {}\n");
    std::fs::remove_file(r.join("n.yml")).unwrap();
    assert_eq!(sync(&mut s, &db, &r, false), 3);
    assert_eq!(files(&db, "r"), set(&["A.java", "B.java"]));
    assert_eq!(
        count(
            &db,
            "SELECT count(*) FROM chunks_fts WHERE chunks_fts MATCH 'chargebackWindow'"
        ),
        1
    );
    std::fs::OpenOptions::new()
        .append(true)
        .open(r.join("A.java"))
        .unwrap()
        .set_modified(std::time::SystemTime::now())
        .unwrap(); // stat change, same sha1 -> no reindex
    assert_eq!(sync(&mut s, &db, &r, false), 0);
}

#[test]
fn test_edit_one_method_changes_one_chunk_hash() {
    let tmp = tempfile::tempdir().unwrap();
    let body: String = (0..5)
        .map(|i| {
            format!(
                "  void m{i}() {{\n{}  }}\n",
                (0..70)
                    .map(|j| format!("    int v{j} = {i};\n"))
                    .collect::<String>()
            )
        })
        .collect();
    let r = repo(
        tmp.path(),
        "r",
        &[("A.java", format!("class A {{\n{body}}}\n"))],
    );
    let (db, mut s) = (open(tmp.path()), Syncer::new());
    sync(&mut s, &db, &r, false);
    let q = |db: &Connection| -> Vec<(i64, String)> {
        let mut st = db
            .prepare("SELECT start_line,hash FROM chunks ORDER BY start_line")
            .unwrap();
        st.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap()
    };
    let before = q(&db);
    assert!(before.len() >= 3);
    let text = std::fs::read_to_string(r.join("A.java"))
        .unwrap()
        .replacen("v3 = 2;", "v3 = 99;", 1);
    write(&r, "A.java", &text);
    sync(&mut s, &db, &r, false);
    let after = q(&db);
    assert!(
        after.iter().zip(&before).any(|(a, b)| a != b)
            && after
                .iter()
                .zip(&before)
                .filter(|(a, b)| a.1 != b.1)
                .count()
                == 1
    );
}

#[test]
fn test_write_during_read_is_picked_up_next_poll() {
    let tmp = tempfile::tempdir().unwrap();
    let r = repo(tmp.path(), "r", &[("A.java", "class A {}\n".into())]);
    let (db, mut s) = (open(tmp.path()), Syncer::new());
    sync(&mut s, &db, &r, false);
    write(&r, "A.java", "class A { int v1; }\n");
    let root = r.clone();
    s.read = Box::new(move |a, b, c, d| {
        // editor saves again right after we read the old text
        let text = read_if_indexable(a, b, c, d);
        write(&root, "A.java", "class A { int raceWinner; }\n");
        text
    });
    sync(&mut s, &db, &r, false);
    s.read = Box::new(read_if_indexable);
    assert_eq!(sync(&mut s, &db, &r, false), 1); // newer stat on disk -> re-indexed
    assert_eq!(
        count(
            &db,
            "SELECT count(*) FROM chunks_fts WHERE chunks_fts MATCH 'raceWinner'"
        ),
        1
    );
}

#[test]
fn test_override_change_rechecks_unchanged_files() {
    let tmp = tempfile::tempdir().unwrap();
    let r = repo(
        tmp.path(),
        "r",
        &[
            ("gen/G.java", "class G {}\n".into()),
            ("skip/S.java", "class S {}\n".into()),
            ("A.java", "class A {}\n".into()),
            (".context-engine.toml", "exclude = [\"skip/**\"]\n".into()),
        ],
    );
    let (db, mut s) = (open(tmp.path()), Syncer::new());
    sync(&mut s, &db, &r, false);
    assert_eq!(
        files(&db, "r"),
        set(&["gen/G.java", "A.java", ".context-engine.toml"])
    );
    write(&r, ".context-engine.toml", "exclude = [\"gen/**\"]\n"); // G and S themselves untouched
    sync(&mut s, &db, &r, false);
    assert_eq!(
        files(&db, "r"),
        set(&["skip/S.java", "A.java", ".context-engine.toml"])
    );
    assert_eq!(sync(&mut s, &db, &r, false), 0); // rules stable again -> stat shortcut back
}

#[test]
fn test_full_rebuild_keeps_rows_on_bad_repo() {
    let tmp = tempfile::tempdir().unwrap();
    let r = repo(tmp.path(), "r", &[("A.java", "class A {}\n".into())]);
    let (db, mut s) = (open(tmp.path()), Syncer::new());
    sync(&mut s, &db, &r, false);
    assert!(
        s.sync_repo(&db, "r", tmp.path().join("missing").to_str().unwrap(), true)
            .is_err()
    );
    assert_eq!(files(&db, "r"), set(&["A.java"]));
    assert_eq!(sync(&mut s, &db, &r, true), 1);
}

#[test]
fn test_bm25_after_edits_equals_fresh_index() {
    // Deleted/replaced chunks must leave the BM25 statistics, or scores drift with the index history.
    let tmp = tempfile::tempdir().unwrap();
    let init: Vec<(String, String)> = (0..6)
        .map(|i| {
            (
                format!("F{i}.java"),
                format!("class F{i} {{ void refund{i}() {{ int chargeback; }} }}\n"),
            )
        })
        .collect();
    let init: Vec<(&str, String)> = init.iter().map(|(a, b)| (a.as_str(), b.clone())).collect();
    let r = repo(tmp.path(), "r", &init);
    let (db, mut s) = (open(tmp.path()), Syncer::new());
    sync(&mut s, &db, &r, false);
    for i in 1..6 {
        write(
            &r,
            &format!("F{i}.java"),
            &format!("class F{i} {{ void other{i}() {{}} }}\n"),
        ); // chunks replaced
    }
    std::fs::remove_file(r.join("F5.java")).unwrap(); // file deleted
    sync(&mut s, &db, &r, false);
    sync(&mut s, &db, &r, true); // plus a full rebuild
    let q = |db: &Connection| -> Vec<f64> {
        let mut st = db.prepare("SELECT round(bm25(chunks_fts),9) FROM chunks_fts WHERE chunks_fts MATCH 'chargeback'").unwrap();
        st.query_map([], |r| r.get(0))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap()
    };
    let old = q(&db);
    let fresh = store::connect_at(&tmp.path().join("fresh.db"), true).unwrap();
    sync(&mut Syncer::new(), &fresh, &r, false);
    assert_eq!(old, q(&fresh));
    assert_eq!(old.len(), 1);
}

#[test]
fn test_reindex_readers_never_see_fewer_files() {
    let tmp = tempfile::tempdir().unwrap();
    let init: Vec<(String, String)> = (0..6)
        .map(|i| (format!("A{i}.java"), format!("class A{i} {{}}\n")))
        .collect();
    let init: Vec<(&str, String)> = init.iter().map(|(a, b)| (a.as_str(), b.clone())).collect();
    let r = repo(tmp.path(), "r", &init);
    let (db, mut s) = (open(tmp.path()), Syncer::new());
    sync(&mut s, &db, &r, false);
    let reader = Mutex::new(open(tmp.path()));
    let seen = std::sync::Arc::new(Mutex::new(vec![]));
    let log = seen.clone();
    s.index = Box::new(move |db, a, b, c, d, e, f| {
        index_file(db, a, b, c, d, e, f)?;
        log.lock().unwrap().push(count(
            &reader.lock().unwrap(),
            "SELECT count(*) FROM files WHERE repo='r'",
        ));
        Ok(())
    });
    sync(&mut s, &db, &r, true);
    assert_eq!(*seen.lock().unwrap(), vec![6; 6]);
    assert_eq!(files(&open(tmp.path()), "r").len(), 6);
}

#[test]
fn test_failed_reindex_rolls_back() {
    let tmp = tempfile::tempdir().unwrap();
    let init: Vec<(String, String)> = (0..3)
        .map(|i| (format!("A{i}.java"), format!("class A{i} {{}}\n")))
        .collect();
    let init: Vec<(&str, String)> = init.iter().map(|(a, b)| (a.as_str(), b.clone())).collect();
    let r = repo(tmp.path(), "r", &init);
    let db = open(tmp.path());
    let repos = [Repo {
        name: "r".into(),
        path: r.to_string_lossy().into(),
    }];
    let (state, mut s) = (Mutex::new(State::default()), Syncer::new());
    s.sync_all(&state, &repos, &db, None, false);
    s.index = Box::new(|_, _, _, _, _, _, _| bail!("disk"));
    s.sync_all(&state, &repos, &db, None, true);
    store::commit(&db).unwrap();
    assert!(!state.lock().unwrap().errors["r"].is_empty());
    assert_eq!(files(&db, "r").len(), 3);
}

fn fixture(name: &str) -> serde_json::Value {
    let f = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
    serde_json::from_str(&std::fs::read_to_string(f.join(name)).unwrap()).unwrap()
}

#[test]
fn test_index_rows_match_python_fixture() {
    let want = fixture("index_rows.json");
    let chunks = fixture("chunks.json");
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/chunks");
    let tmp = tempfile::tempdir().unwrap();
    let db = open(tmp.path());
    for rel in chunks.as_object().unwrap().keys() {
        let text =
            context_engine::sources::read_text(&dir.join(rel).to_string_lossy(), None).unwrap();
        index_file(&db, "repo", &format!("x/{rel}"), &text, 1, 2, "now").unwrap();
    }
    let mut st = db
        .prepare(
            "SELECT f.path,f.lang,f.kind,f.sha1,c.start_line,c.end_line,c.kind,c.symbol,c.hash,t.path,t.body,t.idents FROM chunks c JOIN files f ON f.id=c.file_id \
             JOIN chunks_fts t ON t.rowid=c.id ORDER BY f.path,c.start_line",
        )
        .unwrap();
    let got: Vec<Vec<serde_json::Value>> = st
        .query_map([], |r| {
            Ok((0..12)
                .map(|i| match r.get_ref(i).unwrap() {
                    rusqlite::types::ValueRef::Integer(n) => n.into(),
                    rusqlite::types::ValueRef::Text(t) => {
                        String::from_utf8_lossy(t).into_owned().into()
                    }
                    _ => serde_json::Value::Null,
                })
                .collect())
        })
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap();
    let exp = want["rows"].as_array().unwrap();
    assert_eq!(got.len(), exp.len());
    let words = |v: &serde_json::Value| {
        let mut w: Vec<String> = v.as_str().unwrap().split(' ').map(String::from).collect();
        w.sort();
        w
    };
    for (g, e) in got.iter().zip(exp) {
        let e = e.as_array().unwrap();
        for i in 0..11 {
            assert_eq!(g[i], e[i], "column {i} of {} line {}", e[0], e[4]);
        }
        assert_eq!(
            words(&g[11]),
            words(&e[11]),
            "idents of {} line {}",
            e[0],
            e[4]
        ); // set order differs, content must not
    }
}

#[test]
fn test_chunk_hash_matches_python_fixture() {
    use context_engine::ingest::sync::{chunk_hash, embed_text, sha1};
    let want = fixture("index_rows.json");
    for h in want["hashes"].as_array().unwrap() {
        let s = |i: usize| h[i].as_str().unwrap();
        let sym = h[2].as_str();
        assert_eq!(embed_text(s(0), s(1), sym, s(3)), s(4));
        assert_eq!(chunk_hash(s(0), s(1), sym, s(3)), s(5));
    }
    for h in want["sha1"].as_array().unwrap() {
        assert_eq!(sha1(h[0].as_str().unwrap()), h[1].as_str().unwrap());
    }
}
