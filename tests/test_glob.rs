use context_engine::sources::{file_meta, fnmatchcase, glob_re};
use serde_json::Value;
use std::path::Path;

fn fixture(key: &str) -> Vec<Vec<Value>> {
    let f = std::fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/sources.json"),
    )
    .unwrap();
    serde_json::from_str::<Value>(&f).unwrap()[key]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r.as_array().unwrap().clone())
        .collect()
}

#[test]
fn test_glob_re() {
    assert!(
        glob_re("**/dist/**").is_match("a/dist/x") && !glob_re("**/dist/**").is_match("distx/a")
    );
}

#[test]
fn test_glob_matches_python_fixture() {
    for r in fixture("glob") {
        let (g, p) = (r[0].as_str().unwrap(), r[1].as_str().unwrap());
        assert_eq!(
            glob_re(g).is_match(p),
            r[2].as_bool().unwrap(),
            "glob {g:?} vs {p:?}"
        );
    }
}

#[test]
fn test_fnmatchcase_matches_python_fixture() {
    for r in fixture("fnmatch") {
        let (p, n) = (r[0].as_str().unwrap(), r[1].as_str().unwrap());
        assert_eq!(
            fnmatchcase(n, p),
            r[2].as_bool().unwrap(),
            "fnmatchcase {n:?} vs {p:?}"
        );
    }
}

#[test]
fn test_file_meta_matches_python_fixture() {
    for r in fixture("file_meta") {
        let (lang, kind) = file_meta(r[0].as_str().unwrap());
        assert_eq!(
            (lang.as_str(), kind),
            (r[1].as_str().unwrap(), r[2].as_str().unwrap()),
            "file_meta {:?}",
            r[0]
        );
    }
}
