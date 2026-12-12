use context_engine::config::RrfWeights;
use context_engine::retrieve::Hit;
use context_engine::retrieve::fusion::fuse_with;

fn c(path: &str) -> Hit {
    Hit {
        repo: "r".into(),
        path: path.into(),
        start_line: 1,
        end_line: 2,
        kind: "code".into(),
        ..Hit::default()
    }
}

fn why(e: &Hit) -> Vec<&str> {
    e.why.iter().map(String::as_str).collect()
}

#[test]
fn test_rrf_both_layers_agree() {
    let w = RrfWeights {
        bm25: 1.0,
        vec: 1.0,
        sym: 1.0,
    };
    let out = fuse_with(
        &[
            ("bm25", vec![c("a"), c("b"), c("c")]),
            ("vec", vec![c("x"), c("y"), c("c")]),
        ],
        &w,
    );
    let top = |p: &str| out.iter().find(|e| e.path == p).unwrap();
    assert!(
        (top("c").score - (1.0 / 63.0 + 1.0 / 63.0)).abs() < 1e-12
            && why(top("c")) == ["bm25", "vec"]
    );
    assert!(
        out[0].path == "c"
            && (top("a").score - 1.0 / 61.0).abs() < 1e-12
            && why(top("a")) == ["bm25"]
    );
}

#[test]
fn test_rrf_weights() {
    let w = RrfWeights {
        bm25: 0.5,
        vec: 2.0,
        sym: 1.0,
    };
    let out = fuse_with(&[("bm25", vec![c("a")]), ("vec", vec![c("x")])], &w);
    assert_eq!(
        out.iter().map(|e| e.path.as_str()).collect::<Vec<_>>(),
        ["x", "a"]
    );
    assert!((out[0].score - 2.0 / 61.0).abs() < 1e-12);
}

#[test]
fn test_ties_ranked_by_location_not_input_order() {
    let w = RrfWeights {
        bm25: 1.0,
        vec: 1.0,
        sym: 1.0,
    };
    let paths = |o: Vec<Hit>| o.into_iter().map(|e| e.path).collect::<Vec<_>>();
    let a = fuse_with(&[("bm25", vec![c("b")]), ("vec", vec![c("a")])], &w); // equal scores
    let b = fuse_with(&[("bm25", vec![c("a")]), ("vec", vec![c("b")])], &w);
    assert_eq!(paths(a), ["a", "b"]);
    assert_eq!(paths(b), ["a", "b"]);
}
