use context_engine::ingest::chunk::{Chunk, chunk_file};
use context_engine::sources::{file_meta, read_text};
use serde_json::Value;
use std::collections::BTreeSet;
use std::path::Path;
use std::sync::Mutex;
use streaming_iterator::StreamingIterator;

/// every non-blank line is inside some chunk
fn cover(ch: &[Chunk], text: &str) {
    let inside: BTreeSet<usize> = ch.iter().flat_map(|c| c.start..=c.end).collect();
    for (i, l) in text.trim_end_matches('\n').split('\n').enumerate() {
        assert!(
            l.trim().is_empty() || inside.contains(&(i + 1)),
            "line {} uncovered",
            i + 1
        );
    }
}

fn spans(ch: &[Chunk]) -> Vec<(usize, usize, Option<&str>)> {
    ch.iter()
        .map(|c| (c.start, c.end, c.symbol.as_deref()))
        .collect()
}

fn chunks(rel: &str, lang: &str, kind: &str, text: &str) -> Vec<Chunk> {
    chunk_file(rel, lang, kind, text).unwrap()
}

#[test]
fn tree_sitter_java_parses_and_tags_query_builds() {
    let lang: tree_sitter::Language = tree_sitter_java::LANGUAGE.into();
    let mut p = tree_sitter::Parser::new();
    p.set_language(&lang).unwrap();
    let tree = p.parse("class A { void f() {} }", None).unwrap();
    assert!(!tree.root_node().has_error());
    let q = tree_sitter::Query::new(&lang, tree_sitter_java::TAGS_QUERY).unwrap();
    assert!(q.capture_names().contains(&"name"));
    let mut names = vec![];
    let mut cur = tree_sitter::QueryCursor::new();
    let mut ms = cur.matches(&q, tree.root_node(), "class A { void f() {} }".as_bytes());
    while let Some(m) = ms.next() {
        names.extend(
            m.captures()
                .iter()
                .filter(|c| q.capture_names()[c.index as usize] == "name")
                .map(|c| c.node.kind()),
        );
    }
    assert_eq!(names, ["identifier", "identifier"]); // class A, method f
}

#[test]
fn test_java_small_and_large() {
    let small = "package a;\nimport b.C;\npublic class A {\n  void f() {}\n}\n";
    let ch = chunks("A.java", "java", "code", small);
    assert_eq!(spans(&ch), [(1, 5, Some("A"))]);
    let big = format!(
        "package a;\n/** doc */\npublic class Big {{\n{}}}\n",
        (0..10)
            .map(|i| format!(
                "  /** m{i} */\n  public void m{i}() {{\n{}  }}\n",
                "    int x = 1;\n".repeat(30)
            ))
            .collect::<String>()
    );
    let ch = chunks("Big.java", "java", "code", &big);
    assert!(
        ch.len() > 1 && ch.iter().all(|c| c.end - c.start < 150),
        "{ch:?}"
    );
    cover(&ch, &big);
    let lines: Vec<&str> = big.split('\n').collect();
    for i in 0..10 {
        // each method (with its javadoc) wholly inside one chunk
        let a = lines
            .iter()
            .position(|l| *l == format!("  /** m{i} */"))
            .unwrap()
            + 1;
        let b = a + 32;
        assert!(ch.iter().any(|c| c.start <= a && b <= c.end), "{i} {ch:?}");
    }
    assert_eq!(ch[0].symbol.as_deref(), Some("Big"));
    assert!(
        ch.iter()
            .all(|c| c.symbol.as_ref().unwrap().starts_with("Big"))
    );
}

#[test]
fn test_java_symbol_qualified_and_broken() {
    let src = format!(
        "class A {{\n{}}}\n",
        (0..5)
            .map(|i| format!("  void m{i}() {{\n{}  }}\n", "    int x;\n".repeat(40)))
            .collect::<String>()
    );
    let ch = chunks("A.java", "java", "code", &src);
    // symbol = first definition
    assert_eq!(spans(&ch), [(1, 127, Some("A")), (128, 212, Some("A.m3"))]);
    let junk = "}{ ) ( ;;; class\n".repeat(50); // >30% error lines: line windows
    let ch = chunks("J.java", "java", "code", &junk);
    assert_eq!(spans(&ch), [(1, 50, None)]); // one window, no AST symbols
}

#[test]
fn test_fallback_windows() {
    let t = (1..=120)
        .map(|i| format!("l{i}"))
        .collect::<Vec<_>>()
        .join("\n")
        + "\n";
    let ch = chunks("x.tf", "tf", "code", &t);
    assert_eq!(
        ch.iter().map(|c| (c.start, c.end)).collect::<Vec<_>>(),
        [(1, 60), (51, 110), (101, 120)]
    );
    assert_eq!(
        chunks("e.tf", "tf", "code", "")
            .iter()
            .map(|c| (c.start, c.end))
            .collect::<Vec<_>>(),
        [(1, 1)]
    );
}

const OAS: &str = "openapi: 3.0.0
info: {title: t}
paths:
  /refunds:
    post:
      summary: Create refund
      parameters:
        - name: orderId
          in: query
      requestBody:
        content:
          application/json:
            schema:
              $ref: '#/components/schemas/RefundReq'
    get:
      summary: List refunds
  /x/{id}:
    delete:
      summary: Del
components:
  schemas: {}
";

static LOGS: Mutex<Vec<String>> = Mutex::new(Vec::new());
struct Capture;
impl log::Log for Capture {
    fn enabled(&self, _: &log::Metadata) -> bool {
        true
    }
    fn log(&self, r: &log::Record) {
        LOGS.lock()
            .unwrap()
            .push(format!("{}: {}", r.level(), r.args()));
    }
    fn flush(&self) {}
}

#[test]
fn test_openapi() {
    log::set_logger(&Capture).unwrap();
    log::set_max_level(log::LevelFilter::Warn);
    let ch = chunks("openapi.yaml", "yaml", "api", OAS);
    assert_eq!(
        ch.iter()
            .map(|c| (c.symbol.clone().unwrap(), c.start, c.end, c.kind.clone()))
            .collect::<Vec<_>>(),
        [
            ("POST /refunds".to_string(), 5, 14, "api".to_string()),
            ("GET /refunds".to_string(), 15, 16, "api".to_string()),
            ("DELETE /x/{id}".to_string(), 18, 19, "api".to_string())
        ],
        "{ch:?}"
    );
    assert!(
        ch[0].text.contains("Create refund")
            && ch[0].text.contains("orderId")
            && ch[0].text.contains("RefundReq")
    );
    let js = "{\n\t\"openapi\": \"3.0.0\",\n\t\"paths\": {\"/a\": {\"get\": {\n\t\"summary\": \"S\"\n}}}\n}\n";
    assert_eq!(
        chunks("o.json", "json", "api", js)
            .iter()
            .map(|c| c.symbol.clone().unwrap())
            .collect::<Vec<_>>(),
        ["GET /a"]
    );
    assert_eq!(chunks("c.yml", "yaml", "code", "a: 1\nb: 2\n")[0].end, 2); // not OpenAPI: windows, silent
    assert!(LOGS.lock().unwrap().is_empty());
    let bad = chunks(
        "openapi.yaml",
        "yaml",
        "api",
        "openapi: 3\npaths: [\n  - : :\n",
    );
    assert_eq!(bad[0].start, 1);
    let logs = LOGS.lock().unwrap().join("\n");
    assert!(logs.contains("openapi.yaml"), "{logs}");
}

#[test]
fn test_chunks_match_python_fixture() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
    let want: Value =
        serde_json::from_str(&std::fs::read_to_string(dir.join("chunks.json")).unwrap()).unwrap();
    for (rel, f) in want.as_object().unwrap() {
        let text = read_text(&dir.join("chunks").join(rel).to_string_lossy(), None).unwrap();
        let (lang, kind) = file_meta(rel);
        assert_eq!(
            (lang.as_str(), kind),
            (f["lang"].as_str().unwrap(), f["kind"].as_str().unwrap()),
            "{rel}"
        );
        let got = chunks(rel, &lang, kind, &text);
        let exp = f["chunks"].as_array().unwrap();
        assert_eq!(got.len(), exp.len(), "{rel}: {got:?}");
        for (g, e) in got.iter().zip(exp) {
            let ctx = format!("{rel}: {g:?}");
            assert_eq!(g.start as u64, e["start"].as_u64().unwrap(), "{ctx}");
            assert_eq!(g.end as u64, e["end"].as_u64().unwrap(), "{ctx}");
            assert_eq!(g.kind, e["kind"].as_str().unwrap(), "{ctx}");
            assert_eq!(g.symbol.as_deref(), e["symbol"].as_str(), "{ctx}");
            let sha = hex::encode(<sha1::Sha1 as sha1::Digest>::digest(g.text.as_bytes()));
            assert_eq!(sha, e["sha1"].as_str().unwrap(), "{ctx}");
            if let Some(t) = e.get("text") {
                assert_eq!(g.text, t.as_str().unwrap(), "{ctx}");
            }
        }
    }
}
