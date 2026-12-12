mod common;
use common::{git, repo, write};
use context_engine::config;
use context_engine::ingest::sync::Syncer;
use context_engine::retrieve::fusion::search;
use context_engine::retrieve::lexical::tokens;
use context_engine::retrieve::semantic::Off;
use context_engine::store;
use std::collections::{BTreeSet, HashMap};

#[test]
fn test_tokens() {
    assert_eq!(tokens("NOT \"a\" OR (b*", &[]), ["not", "or"]);
    let t = tokens("x", &["getRefundById".to_string()]);
    assert!(t.contains(&"refund".to_string()) && t.contains(&"getrefundbyid".to_string()));
}

#[test]
fn test_index_search_delete() {
    let tmp = tempfile::tempdir().unwrap();
    let r = repo(tmp.path(), "repo", &[]);
    let mut body = vec!["x".to_string(); 600];
    body[210..215].fill("chargeback".into());
    write(
        &r,
        "Svc.java",
        &format!(
            "class Svc {{\n{}\n  void getRefundById() {{}}\n  // chargeback\n}}\n",
            (0..300)
                .map(|i| format!("  void m{i}() {{ int x{i}; }}"))
                .collect::<Vec<_>>()
                .join("\n")
        ),
    );
    write(&r, "notes.tf", &(body.join("\n") + "\n"));
    write(&r, "vi.java", "// Chính sách hoàn tiền cho khách\n");
    write(&r, "README.md", "refund chargeback docs\n"); // documents are not indexed
    git(&r, &["add", "-A"]);
    let db = store::connect_at(&tmp.path().join("t.db"), true).unwrap();
    assert_eq!(
        Syncer::new()
            .sync_repo(&db, "repo", r.to_str().unwrap(), false)
            .unwrap(),
        3
    );
    assert!(
        !store::repo_files(&db, "repo")
            .unwrap()
            .contains_key("README.md")
    );
    let paths = HashMap::from([("repo".to_string(), r.to_string_lossy().into_owned())]);
    let s = |q: &str, repos: &[&str], g: Option<&str>, kind: Option<&str>| {
        let repos: Vec<String> = repos.iter().map(|s| s.to_string()).collect();
        search(&db, &Off, &paths, q, &[], &repos, &[], g, kind, 10).unwrap()
    };
    let q = |q: &str| s(q, &[], None, None);
    let names =
        |v: &[context_engine::retrieve::Hit]| v.iter().map(|x| x.path.clone()).collect::<Vec<_>>();
    assert_eq!(names(&q("refund")), ["Svc.java"]); // identifier split
    assert!(q("hoan tien").is_empty() && q("chinh sach").is_empty()); // Vietnamese words are not indexed
    q("NOT \"a\" OR (b*"); // operators: no FTS error
    let hs = q("chargeback");
    assert_eq!(
        names(&hs).into_iter().collect::<BTreeSet<_>>(),
        BTreeSet::from(["Svc.java".to_string(), "notes.tf".to_string()]),
        "{hs:?}"
    );
    let h = hs.iter().find(|x| x.path == "notes.tf").unwrap();
    assert!(
        h.start_line <= 211 && h.end_line >= 215 && h.end_line - h.start_line < config::WIN as i64,
        "{h:?}"
    );
    let j = &q("getRefundById")[0]; // last chunk of the class
    assert!(
        j.symbol.as_ref().unwrap().starts_with("Svc") && j.snippet.contains("getRefundById"),
        "{j:?}"
    );
    let v = q("void");
    assert!(v.len() <= 3 && v.iter().map(|x| &x.path).collect::<BTreeSet<_>>().len() == 1); // <=3 chunks per file
    assert!(
        s("refund", &[], None, Some("api")).is_empty()
            && s("refund", &[], Some("*.md"), None).is_empty()
            && !s("refund", &[], Some("*.java"), None).is_empty()
    );
    assert!(s("refund", &["nope"], None, None).is_empty());
    store::begin(&db).unwrap();
    store::delete_repo(&db, "repo").unwrap();
    store::commit(&db).unwrap();
    assert!(store::file_count(&db).unwrap() == 0 && q("refund").is_empty());
}

#[test]
fn test_equal_bm25_scores_rank_by_path_on_every_rebuild() {
    let tmp = tempfile::tempdir().unwrap();
    let r = repo(tmp.path(), "repo", &[]);
    for n in ["Zeta", "Alpha", "Mid"] {
        // identical bodies: identical bm25
        write(
            &r,
            &format!("{n}.java"),
            "class X { void chargebackWindow() {} }\n",
        );
    }
    git(&r, &["add", "-A"]);
    for i in 0..2 {
        let db = store::connect_at(&tmp.path().join(format!("t{i}.db")), true).unwrap();
        Syncer::new()
            .sync_repo(&db, "repo", r.to_str().unwrap(), true)
            .unwrap();
        let paths = HashMap::from([("repo".to_string(), r.to_string_lossy().into_owned())]);
        let got: Vec<String> = search(
            &db,
            &Off,
            &paths,
            "chargebackWindow",
            &[],
            &[],
            &[],
            None,
            None,
            10,
        )
        .unwrap()
        .into_iter()
        .map(|x| x.path)
        .collect();
        assert_eq!(got, ["Alpha.java", "Mid.java", "Zeta.java"]);
    }
}
