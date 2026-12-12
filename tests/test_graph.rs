use context_engine::ingest::chunk::Chunk;
use context_engine::ingest::graph::extract;
use context_engine::ingest::resolve::resolve_routes;
use context_engine::ingest::sync::index_file;
use context_engine::sources::{file_meta, read_text};
use context_engine::store::{self, Connection, RouteIn};
use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::path::PathBuf;

fn fixtures() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures")
}

#[test]
fn test_extract_java_and_openapi() {
    let java = "import a.b.Foo;\n@Path(\"/x\")\nclass A extends B {\n  static final String K = \"/k/\" + Foo.M;\n  String c = \"/c/{id}\";\n  @GET @Path(K) void get2() { foo.go(1); get(); }\n}\n";
    let r = extract("java", java, &[]).unwrap();
    let syms: Vec<_> = r
        .symbols
        .iter()
        .map(|s| (&s.0[..], &s.1[..], &s.2[..]))
        .collect();
    assert_eq!(syms, [("get2", "A.get2", "method")]); // `A` is too short
    let has = |kind: &str, src: &str, dst: &str, line: i64| {
        r.edges.iter().any(|e| {
            (
                e.0.as_str(),
                e.1.as_deref(),
                e.2.as_str(),
                e.3.as_deref(),
                e.4,
            ) == (kind, Some(src), dst, None, line)
        })
    };
    assert!(!has("inherit", "A", "B", 3)); // B too short
    assert!(!has("call", "A.get2", "foo", 6) && !r.edges.iter().any(|e| e.2 == "get")); // stop-list
    let first = &r.routes[0];
    assert_eq!(
        (
            first.role.as_str(),
            first.method.as_deref(),
            first.base.as_deref(),
            first.expr.as_deref()
        ),
        ("server", Some("GET"), Some("\"/x\""), Some("K"))
    );
    assert_eq!(r.consts, [("K".to_string(), "\"/k/\" + Foo.M".to_string())]);
    let clients: Vec<_> = r
        .routes
        .iter()
        .filter(|x| x.role == "client")
        .map(|x| (x.path.as_deref(), x.norm.as_deref()))
        .collect();
    assert_eq!(clients, [(Some("/c/{id}"), Some("/c/{}"))]); // constants and @Path literals are not clients
    let api = [Chunk {
        start: 7,
        end: 7,
        kind: "api".into(),
        symbol: Some("POST /refunds/{id}".into()),
        text: String::new(),
    }];
    let o = extract("yaml", "", &api).unwrap().routes;
    assert_eq!(o.len(), 1);
    let o = &o[0];
    assert_eq!(
        (
            &o.role[..],
            o.method.as_deref(),
            o.base.as_deref(),
            o.expr.as_deref(),
            o.path.as_deref(),
            o.norm.as_deref(),
            o.symbol.as_deref(),
            o.line
        ),
        (
            "server",
            Some("POST"),
            None,
            None,
            Some("/refunds/{id}"),
            Some("/refunds/{}"),
            Some("POST /refunds/{id}"),
            7
        )
    );
}

fn clients(src: &str) -> Vec<(String, Option<String>)> {
    let mut v: Vec<_> = extract("java", src, &[])
        .unwrap()
        .routes
        .into_iter()
        .filter(|r| r.role == "client")
        .map(|r| (r.path.unwrap_or_default(), r.method))
        .collect();
    v.sort();
    v
}

#[test]
fn test_client_method_detection() {
    let src = r#"class C {
  @ConfigProperty(name = "a", defaultValue = "/one/{id}") String one;
  @ConfigProperty(name = "b", defaultValue = "/two") String two;
  @ConfigProperty(name = "c", defaultValue = "/three") String three;
  @ConfigProperty(name = "d", defaultValue = "/four") String four;
  void f() {
    caller.getMono("/inline", X.class);
    caller.getMono(uriBuilder.build(base, one), X.class, h);
    caller.postMono(two); caller.deleteMono(this.two);
    caller.requestToMono(HttpMethod.PATCH, h, three, body);
    String p = "/local";
    webClient.putAbs(p);
    log.info(three + four.length());
  }
}"#;
    let want = |v: &[(&str, Option<&str>)]| -> Vec<(String, Option<String>)> {
        v.iter()
            .map(|(p, m)| (p.to_string(), m.map(String::from)))
            .collect()
    };
    assert_eq!(
        clients(src),
        want(&[
            ("/four", None),
            ("/inline", Some("GET")),
            ("/local", Some("PUT")),
            ("/one/{id}", Some("GET")),
            ("/three", Some("PATCH")),
            ("/two", Some("DELETE")),
            ("/two", Some("POST"))
        ])
    ); // `four` is never an argument of a verb call -> unknown
    assert_eq!(
        clients("class C { void f() { map.get(\"/x/y\"); } }"),
        want(&[("/x/y", None)])
    ); // bare get() is a Map method
}

fn rows(db: &Connection, sql: &str, n: usize) -> BTreeSet<Vec<String>> {
    let mut st = db.prepare(sql).unwrap();
    st.query_map([], |r| {
        (0..n)
            .map(|i| {
                Ok(r.get::<_, Option<rusqlite::types::Value>>(i)?.map_or(
                    "\u{0}null".to_string(),
                    |v| match v {
                        rusqlite::types::Value::Integer(i) => i.to_string(),
                        rusqlite::types::Value::Text(t) => t,
                        other => format!("{other:?}"),
                    },
                ))
            })
            .collect::<Result<Vec<_>, _>>()
    })
    .unwrap()
    .collect::<Result<_, _>>()
    .unwrap()
}

fn expected(v: &Value) -> BTreeSet<Vec<String>> {
    v.as_array()
        .unwrap()
        .iter()
        .map(|r| {
            r.as_array()
                .unwrap()
                .iter()
                .map(|x| match x {
                    Value::Null => "\u{0}null".to_string(),
                    Value::String(s) => s.clone(),
                    other => other.to_string(),
                })
                .collect()
        })
        .collect()
}

/// Graph rows of the fixture project (the chunk samples under `x/` of repo `repo`, the Java files of repo `r`) after
/// `index_file` and `resolve_routes` equal what Python stored.
#[test]
fn graph_rows_match_python() {
    let fx: Value = serde_json::from_str(include_str!("fixtures/graph.json")).unwrap();
    let d = tempfile::tempdir().unwrap();
    let db = store::connect_at(&d.path().join("i.db"), true).unwrap();
    store::begin(&db).unwrap();
    let chunks: Value = serde_json::from_str(include_str!("fixtures/chunks.json")).unwrap();
    for rel in chunks.as_object().unwrap().keys() {
        let t = read_text(&fixtures().join("chunks").join(rel).to_string_lossy(), None).unwrap();
        index_file(&db, "repo", &format!("x/{rel}"), &t, 1, 2, "now").unwrap();
    }
    for (rel, per) in fx["extract"].as_object().unwrap() {
        let t = read_text(&fixtures().join("graph").join(rel).to_string_lossy(), None).unwrap();
        index_file(&db, "r", rel, &t, 1, 2, "now").unwrap();
        // per-file extract output (before resolve): symbols, edges, routes, consts
        let (lang, kind) = file_meta(rel);
        let chunks = context_engine::ingest::chunk::chunk_file(rel, &lang, kind, &t).unwrap();
        let g = extract(&lang, &t, &chunks).unwrap();
        let s = |o: &Option<String>| o.as_ref().map_or(Value::Null, |x| json!(x));
        assert_eq!(
            per[0],
            json!(
                g.symbols
                    .iter()
                    .map(|x| json!([x.0, x.1, x.2, x.3, x.4]))
                    .collect::<Vec<_>>()
            ),
            "{rel} symbols"
        );
        assert_eq!(
            per[1],
            json!(
                g.edges
                    .iter()
                    .map(|x| json!([x.0, s(&x.1), x.2, s(&x.3), x.4]))
                    .collect::<Vec<_>>()
            ),
            "{rel} edges"
        );
        let routes = |r: &RouteIn| {
            json!([
                r.role,
                s(&r.method),
                s(&r.base),
                s(&r.expr),
                s(&r.path),
                s(&r.norm),
                s(&r.symbol),
                r.line
            ])
        };
        assert_eq!(
            per[2],
            json!(g.routes.iter().map(routes).collect::<Vec<_>>()),
            "{rel} routes"
        );
        assert_eq!(
            per[3],
            json!(
                g.consts
                    .iter()
                    .map(|c| json!([c.0, c.1]))
                    .collect::<Vec<_>>()
            ),
            "{rel} consts"
        );
    }
    resolve_routes(&db).unwrap();
    store::commit(&db).unwrap();
    let want = |k: &str| expected(&fx[k]);
    assert_eq!(
        rows(
            &db,
            "SELECT f.path,s.name,s.lname,s.qual,s.kind,s.start_line,s.end_line FROM symbols s JOIN files f ON f.id=s.file_id",
            7
        ),
        want("symbols")
    );
    assert_eq!(
        rows(
            &db,
            "SELECT f.path,e.kind,e.src,e.dst,e.hint,e.line FROM edges e JOIN files f ON f.id=e.file_id",
            6
        ),
        want("edges")
    );
    assert_eq!(
        rows(
            &db,
            "SELECT f.path,r.role,r.method,r.base,r.expr,r.path,r.norm,r.symbol,r.line FROM routes r JOIN files f ON f.id=r.file_id",
            9
        ),
        want("routes")
    );
    assert_eq!(
        rows(
            &db,
            "SELECT f.path,c.name,c.expr FROM consts c JOIN files f ON f.id=c.file_id",
            3
        ),
        want("consts")
    );
}
