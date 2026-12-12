use context_engine::text::{drop_vi, fold, idents, parts, route_norm};
use serde_json::Value;
use std::path::Path;

fn fixture(key: &str) -> Vec<Vec<Value>> {
    let f = std::fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/text.json"),
    )
    .unwrap();
    serde_json::from_str::<Value>(&f).unwrap()[key]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r.as_array().unwrap().clone())
        .collect()
}

fn v(p: &[&str]) -> Vec<String> {
    p.iter().map(|s| s.to_string()).collect()
}

#[test]
fn test_parts() {
    assert_eq!(parts("getRefundById"), v(&["get", "refund", "by", "id"]));
    assert_eq!(parts("refund_service"), v(&["refund", "service"]));
    assert_eq!(parts("HTTPServer2"), v(&["http", "server", "2"]));
}

#[test]
fn test_fold() {
    assert_eq!(fold("Café Über"), "cafe uber");
}

#[test]
fn test_drop_vi_keeps_code() {
    assert_eq!(
        drop_vi("log.error(\"Lỗi đơn\", e); // kiểm tra unlockOrder"),
        "log.error(\" \", e); //  tra unlockOrder"
    );
}

#[test]
fn test_idents() {
    let mut got: Vec<_> = idents("x = getUserName(max_retry); plain")
        .split(' ')
        .map(String::from)
        .collect();
    got.sort();
    assert_eq!(got, v(&["get", "max", "name", "retry", "user"]));
}

#[test]
fn test_route_norm() {
    assert_eq!(route_norm("/refunds/{refundId}/"), "/refunds/{}");
    assert_eq!(route_norm("${BASE}/refunds/${id}"), "/refunds/{}");
    assert_eq!(
        route_norm("https://Host:8080/Refunds/12?x=1#f"),
        "/refunds/{}"
    );
    assert_eq!(route_norm("/a/:id/b/<uid>/{n:int}/%s"), "/a/{}/b/{}/{}/{}");
    assert_eq!(route_norm("/"), "/");
    assert_eq!(route_norm(""), "/");
}

#[test]
fn test_text_matches_python_fixture() {
    let s = |x: &Value| x.as_str().unwrap().to_string();
    for r in fixture("fold") {
        assert_eq!(fold(&s(&r[0])), s(&r[1]), "fold {:?}", r[0]);
    }
    for r in fixture("parts") {
        let want: Vec<String> = r[1].as_array().unwrap().iter().map(s).collect();
        assert_eq!(parts(&s(&r[0])), want, "parts {:?}", r[0]);
    }
    for r in fixture("idents") {
        // Python builds the string from a set (hash order); compare as word sets
        let (mut a, mut b): (Vec<_>, Vec<_>) = (
            idents(&s(&r[0])).split(' ').map(String::from).collect(),
            s(&r[1]).split(' ').map(String::from).collect(),
        );
        a.sort();
        b.sort();
        assert_eq!(a, b, "idents {:?}", r[0]);
    }
    for r in fixture("drop_vi") {
        assert_eq!(drop_vi(&s(&r[0])), s(&r[1]), "drop_vi {:?}", r[0]);
    }
    for r in fixture("route_norm") {
        assert_eq!(route_norm(&s(&r[0])), s(&r[1]), "route_norm {:?}", r[0]);
    }
}
