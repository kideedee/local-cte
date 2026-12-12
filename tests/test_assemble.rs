use context_engine::retrieve::Hit;
use context_engine::retrieve::assemble::{dedupe, fit_with};
use serde_json::{Value, json};

fn c(path: &str, a: i64, b: i64) -> Hit {
    Hit {
        repo: "r".into(),
        path: path.into(),
        start_line: a,
        end_line: b,
        ..Hit::default()
    }
}

#[test]
fn test_dedupe_drops_overlap_keeps_order() {
    let out = dedupe(vec![
        c("a", 1, 50),
        c("b", 1, 5),
        c("a", 40, 80),
        c("a", 81, 90),
    ]);
    assert_eq!(
        out.iter()
            .map(|x| (x.path.as_str(), x.start_line))
            .collect::<Vec<_>>(),
        [("a", 1), ("b", 1), ("a", 81)]
    );
}

fn cj(path: &str, a: i64, b: i64, snippet: &str) -> Value {
    json!({"repo": "r", "path": path, "start_line": a, "end_line": b, "snippet": snippet})
}

#[test]
fn test_fit_drops_tail_and_flags() {
    let rs: Vec<Value> = (0..10)
        .map(|i| cj(&format!("p{i}"), 1, 2, &"x".repeat(200)))
        .collect();
    let status = json!({"indexing": false});
    let (out, trunc) = fit_with(&rs, &status, 700);
    assert!(trunc && !out.is_empty() && out.len() < 10 && out == rs[..out.len()]);
    assert_eq!(fit_with(&rs[..1], &status, 700), (rs[..1].to_vec(), false));
}
