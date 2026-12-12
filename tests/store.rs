//! Store tests: version-marker isolation (spec "Index and cache isolation by version marker"), FTS5/bm25 smoke, row functions.
use context_engine::store::{self, ChunkIn, GraphIn, RouteIn};
use rusqlite::Connection;
use std::path::Path;

/// the Python index as it leaves Python's `ensure_schema` (schema_version 10) with one row of data
fn python_index(path: &Path) {
    let db = Connection::open(path).unwrap();
    db.execute_batch(
        "CREATE TABLE files(id INTEGER PRIMARY KEY, repo TEXT NOT NULL, path TEXT NOT NULL, size INT, mtime_ns INT,
           sha1 TEXT, lang TEXT, kind TEXT, indexed_at TEXT, UNIQUE(repo, path));
         CREATE TABLE chunks(id INTEGER PRIMARY KEY, file_id INT NOT NULL REFERENCES files(id), start_line INT, end_line INT, kind TEXT, symbol TEXT, hash TEXT);
         CREATE VIRTUAL TABLE chunks_fts USING fts5(path, body, idents, tokenize='unicode61 remove_diacritics 2');
         CREATE TABLE meta(key TEXT PRIMARY KEY, value TEXT);
         INSERT INTO meta VALUES('schema_version','10');
         INSERT INTO files(repo,path) VALUES('r','A.java');
         INSERT INTO chunks(file_id) VALUES(1);
         INSERT INTO chunks_fts(rowid,path,body,idents) VALUES(1,'a','b','c');",
    )
    .unwrap();
}

fn version(path: &Path) -> Option<String> {
    Connection::open(path)
        .unwrap()
        .query_row(
            "SELECT value FROM meta WHERE key='schema_version'",
            [],
            |r| r.get(0),
        )
        .ok()
}

#[test]
fn python_index_is_rebuilt_to_rust_1() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path().join("index.db");
    python_index(&p);
    let db = store::connect_at(&p, true).unwrap();
    assert_eq!(version(&p).as_deref(), Some("rust-1"));
    assert_eq!(store::file_count(&db).unwrap(), 0);
    let n: i64 = db
        .query_row("SELECT count(*) FROM chunks_fts", [], |r| r.get(0))
        .unwrap();
    assert_eq!(n, 0);
    store::connect_at(&p, false).unwrap(); // current now: no refusal
}

#[test]
fn rebuild_false_refuses_and_leaves_db_unchanged() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path().join("index.db");
    python_index(&p);
    let err = store::connect_at(&p, false).unwrap_err().to_string();
    assert_eq!(
        err,
        "the index has schema 10, this version of context-engine needs rust-1, and a daemon is running: stop it, start `context-engine serve` from this version, then run this command again"
    );
    assert_eq!(version(&p).as_deref(), Some("10"));
    let db = Connection::open(&p).unwrap();
    assert_eq!(store::file_count(&db).unwrap(), 1);
}

#[test]
fn cache_user_version_1_is_emptied_to_1001() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path().join("embed-cache.db");
    let db = Connection::open(&p).unwrap();
    db.execute_batch(
        "CREATE TABLE vectors(hash TEXT PRIMARY KEY, vec BLOB NOT NULL, last_used TEXT NOT NULL) WITHOUT ROWID;
         INSERT INTO vectors VALUES('k', x'01', '2020-01-01'); PRAGMA user_version=1;",
    )
    .unwrap();
    drop(db);
    let cache = store::connect_cache_at(&p).unwrap();
    assert_eq!(store::vector_count(&cache).unwrap(), 0);
    let v: i64 = cache
        .query_row("PRAGMA user_version", [], |r| r.get(0))
        .unwrap();
    assert_eq!(v, 1001);
}

fn chunk(body: &str, ids: &str, symbol: &str, a: i64, b: i64) -> ChunkIn {
    ChunkIn {
        start_line: a,
        end_line: b,
        kind: "code".into(),
        symbol: Some(symbol.into()),
        body: body.into(),
        idents: ids.into(),
        hash: format!("h{a}"),
    }
}

#[test]
fn fts5_bm25_weighted_search_and_filters() {
    let d = tempfile::tempdir().unwrap();
    let db = store::connect_at(&d.path().join("i.db"), true).unwrap();
    let f = store::insert_file(
        &db,
        "r",
        "pay/Refund.java",
        1,
        2,
        "s",
        Some("java"),
        "code",
        "t",
    )
    .unwrap();
    store::insert_chunks(
        &db,
        f,
        "pay refund",
        &[
            chunk("refund the order", "refund order", "refund", 1, 5),
            chunk("other text", "other", "other", 6, 9),
        ],
    )
    .unwrap();
    let g = store::insert_file(&db, "s", "x.md", 1, 2, "s", None, "doc", "t").unwrap();
    store::insert_chunks(&db, g, "x", &[chunk("refund policy", "", "x", 1, 2)]).unwrap();
    let toks = vec!["refund".to_string()];
    let hits = store::fts_search(&db, &toks, &[], &[], None, None, 10).unwrap();
    assert_eq!(hits.len(), 3); // both chunks of the file match on the path words
    assert_eq!(hits[0].path, "pay/Refund.java"); // path + idents weighted
    assert!(hits[0].score < 0.0);
    let only = store::fts_search(&db, &toks, &["s".into()], &[], None, None, 10).unwrap();
    assert_eq!(only.len(), 1);
    assert_eq!(
        store::fts_search(
            &db,
            &toks,
            &[],
            &["java".into()],
            Some("pay/*"),
            Some("code"),
            10
        )
        .unwrap()
        .len(),
        2
    );
    assert_eq!(store::chunk_sig(&db).unwrap().0, 3);
    assert_eq!(store::chunk_rows(&db).unwrap().len(), 3);

    store::delete_repo(&db, "r").unwrap();
    assert_eq!(store::file_count(&db).unwrap(), 1);
    assert_eq!(
        store::fts_search(&db, &toks, &[], &[], None, None, 10)
            .unwrap()
            .len(),
        1
    );
}

#[test]
fn graph_rows_roundtrip_and_delete_with_file() {
    let d = tempfile::tempdir().unwrap();
    let db = store::connect_at(&d.path().join("i.db"), true).unwrap();
    let f = store::insert_file(&db, "r", "A.java", 1, 2, "s", Some("java"), "code", "t").unwrap();
    store::insert_chunks(&db, f, "a", &[chunk("class Foo", "foo", "Foo", 1, 20)]).unwrap();
    let g = GraphIn {
        symbols: vec![(
            "FooService".into(),
            "p.FooService".into(),
            "class".into(),
            3,
            10,
        )],
        edges: vec![("call".into(), Some("m".into()), "bar".into(), None, 4)],
        routes: vec![RouteIn {
            role: "server".into(),
            method: Some("GET".into()),
            base: None,
            expr: None,
            path: Some("/a/{id}".into()),
            norm: Some("/a/{}".into()),
            symbol: Some("m".into()),
            line: 5,
        }],
        consts: vec![("X".into(), "\"/a\"".into())],
    };
    store::insert_graph(&db, f, &g).unwrap();
    let sym = store::symbols_named(&db, "fooservice").unwrap();
    assert_eq!((sym.len(), sym[0].repo.as_str()), (1, "r"));
    let sc = store::symbol_chunks(
        &db,
        &["fooservice".into()],
        &["foo".into()],
        &[],
        &[],
        None,
        None,
        5,
    )
    .unwrap();
    assert_eq!(sc.len(), 1);
    assert_eq!(store::edges_to(&db, "call", "bar").unwrap().len(), 1);
    assert_eq!(
        store::edges_from(&db, "call", f, "m").unwrap()[0]
            .dst
            .as_deref(),
        Some("bar")
    );
    assert_eq!(
        store::route_rows(&db, "server", "/a/{}", Some("r"))
            .unwrap()
            .len(),
        1
    );
    assert_eq!(store::all_consts(&db).unwrap().len(), 1);
    store::delete_file(&db, f).unwrap();
    assert!(store::symbols_named(&db, "fooservice").unwrap().is_empty());
    assert!(store::all_consts(&db).unwrap().is_empty());
}

#[test]
fn vectors_put_get_touch_prune() {
    let d = tempfile::tempdir().unwrap();
    let c = store::connect_cache_at(&d.path().join("c.db")).unwrap();
    store::put_vectors(&c, &[("a".into(), vec![1, 2]), ("b".into(), vec![3])]).unwrap();
    store::put_vectors(&c, &[("a".into(), vec![9])]).unwrap(); // existing key kept
    assert_eq!(
        store::get_vectors(&c, &["a".into(), "z".into()]).unwrap()["a"],
        vec![1, 2]
    );
    assert_eq!(store::cached_keys(&c).unwrap().len(), 2);
    c.execute(
        "UPDATE vectors SET last_used='2000-01-01' WHERE hash='b'",
        [],
    )
    .unwrap();
    assert_eq!(store::prune_vectors(&c, 30).unwrap(), 1);
    assert_eq!(store::vector_count(&c).unwrap(), 1);
}
