mod common;
use common::{git, repo, write};
use context_engine::ingest::sync::Syncer;
use context_engine::retrieve::{related, symbol};
use context_engine::store::{self, Connection};
use serde_json::Value;
use std::path::PathBuf;

const API: &str = "package a;\nimport jakarta.ws.rs.*;\nimport a.RefundService;\n@Path(Uris.ROOT)\npublic class RefundApi {\n  private RefundService refundService;\n  @POST @Path(\"/{refundId}/\")\n  public void create(String refundId) { refundService.create(refundId); }\n  @GET\n  public void list() { helper(); }\n}\n";

struct Fx {
    db: Connection,
    root: PathBuf,
    s: Syncer,
    _tmp: tempfile::TempDir,
}

fn db_root() -> Fx {
    let tmp = tempfile::tempdir().unwrap();
    let files = [
        ("Uris.java", "package a;\npublic class Uris { public static final String ROOT = \"/refunds\"; }\n".to_string()),
        ("RefundApi.java", API.to_string()),
        ("RefundService.java", "package a;\npublic class RefundService {\n  public void create(String id) {}\n  void helper() {}\n}\nclass AuditService { void create(String id) {} }\n".to_string()),
        ("RefundServiceImpl.java", "package a;\nclass RefundServiceImpl extends RefundService {}\n".to_string()),
        ("Client.java", "package b;\npublic class Client {\n  String url = \"${BASE}/ignored\";\n  String p = \"http://h/Refunds/12\";\n  String q = \"/refunds/\";\n  void f() { caller.getMono(p); }\n}\n".to_string()),
    ];
    let root = repo(tmp.path(), "repo", &files);
    git(&root, &["add", "-A"]);
    let db = store::connect_at(&tmp.path().join("t.db"), true).unwrap();
    let mut f = Fx {
        db,
        root,
        s: Syncer::new(),
        _tmp: tmp,
    };
    sync(&mut f);
    f
}

fn sync(f: &mut Fx) {
    git(&f.root, &["add", "-A"]);
    f.s.sync_repo(&f.db, "r", f.root.to_str().unwrap(), false)
        .unwrap();
}

fn put(f: &Fx, rel: &str, text: &str) {
    write(&f.root, rel, text);
}

fn route(f: &Fx, spec: &str) -> Value {
    related::route(&f.db, "r", spec).unwrap()
}

fn sym(f: &Fx, name: &str) -> Value {
    related::symbol(&f.db, "r", name).unwrap()
}

/// `key` of every item of list `list`
fn col(v: &Value, list: &str, key: &str) -> Vec<Value> {
    v[list]
        .as_array()
        .unwrap()
        .iter()
        .map(|x| x[key].clone())
        .collect()
}

fn strs(v: &[&str]) -> Vec<Value> {
    v.iter().map(|s| Value::from(*s)).collect()
}

fn pairs(v: &Value, list: &str, a: &str, b: &str) -> Vec<(Value, Value)> {
    v[list]
        .as_array()
        .unwrap()
        .iter()
        .map(|x| (x[a].clone(), x[b].clone()))
        .collect()
}

fn pv(a: &str, b: &str) -> (Value, Value) {
    (Value::from(a), Value::from(b))
}

#[test]
fn test_route_handlers_and_clients() {
    let f = db_root();
    let out = route(&f, "POST /refunds/{id}");
    assert!(out["found"] == true && out["route"] == "/refunds/{}");
    assert_eq!(
        pairs(&out, "handlers", "symbol", "method"),
        [pv("RefundApi.create", "POST")]
    ); // constant ROOT resolved across files
    assert!(out["clients"].as_array().unwrap().is_empty()); // the only client calls GET, not POST
    assert_eq!(
        pairs(&route(&f, "/refunds/{id}"), "clients", "literal", "method"),
        [pv("http://h/Refunds/12", "GET")]
    ); // host, case and number normalised away
    assert!(
        route(&f, "PATCH /refunds/{id}")["clients"]
            .as_array()
            .unwrap()
            .is_empty()
    ); // the only client calls GET
    assert_eq!(
        route(&f, "GET /refunds/{id}")["clients"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    let both = route(&f, "/refunds");
    assert_eq!(col(&both, "handlers", "symbol"), strs(&["RefundApi.list"]));
    assert_eq!(col(&both, "clients", "literal"), strs(&["/refunds/"]));
    assert_eq!(route(&f, "DELETE /refunds")["found"], false);
}

#[test]
fn test_route_follows_constant_change() {
    let mut f = db_root();
    put(
        &f,
        "Uris.java",
        "package a;\npublic class Uris { public static final String ROOT = \"/returns\"; }\n",
    );
    sync(&mut f);
    assert!(
        route(&f, "GET /returns")["found"] == true && route(&f, "GET /refunds")["found"] == false
    );
}

#[test]
fn test_symbol_callers_callees_preference() {
    let f = db_root();
    let out = sym(&f, "RefundService.create");
    assert_eq!(
        col(&out, "definitions", "symbol"),
        strs(&["RefundService.create"])
    );
    assert_eq!(col(&out, "callers", "symbol"), strs(&["RefundApi.create"])); // receiver refundService -> RefundService, not AuditService.create
    assert!(
        sym(&f, "AuditService.create")["callers"]
            .as_array()
            .unwrap()
            .is_empty()
    );
    assert_eq!(
        col(&sym(&f, "RefundApi.list"), "callees", "symbol"),
        strs(&["RefundService.helper"])
    );
    let cls = sym(&f, "RefundService");
    assert_eq!(
        col(&cls, "inherited_by", "symbol"),
        strs(&["RefundServiceImpl"])
    );
    assert!(cls["imported_by"].as_array().unwrap().is_empty()); // `import a.RefundService` -> a/RefundService.java, repo path has no `a/`
    assert_eq!(sym(&f, "Nope")["found"], false);
}

fn sym_hits(f: &Fx, q: &str, kw: &[&str]) -> Vec<String> {
    let kw: Vec<String> = kw.iter().map(|s| s.to_string()).collect();
    symbol::hits(&f.db, q, &kw, &[], &[], None, None)
        .unwrap()
        .into_iter()
        .map(|h| h.path)
        .collect()
}

#[test]
fn test_symbol_hits_and_delete() {
    let mut f = db_root();
    let got = sym_hits(&f, "where is refund created", &["RefundService"]);
    assert_eq!(got[0], "RefundService.java");
    assert!(got.contains(&"RefundServiceImpl.java".to_string()));
    std::fs::remove_file(f.root.join("RefundApi.java")).unwrap();
    sync(&mut f);
    assert_eq!(route(&f, "POST /refunds/{id}")["found"], false);
    let orphans: i64 =
        f.db.query_row(
            "SELECT count(*) FROM symbols s LEFT JOIN files f ON f.id=s.file_id WHERE f.id IS NULL",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(orphans, 0);
}

#[test]
fn test_symbol_hits_ignore_plain_words() {
    let f = db_root();
    assert!(sym_hits(&f, "where is the refund service created", &[]).is_empty()); // plain English words
    assert_eq!(
        sym_hits(&f, "who calls RefundService.create", &[])[..1],
        ["RefundService.java".to_string()]
    );
}

#[test]
fn test_client_templates_with_constants_and_variables() {
    let mut f = db_root();
    put(
        &f,
        "Paths.java",
        "package c;\npublic interface Paths { String ITEMS = \"refunds/{refundId}/items\"; }\n",
    );
    put(
        &f,
        "TemplateCaller.java",
        "package c;\nclass TemplateCaller {\n  String BASE;\n  void items(String id) {\n    String uri = BASE + \"/\" + Paths.ITEMS.replace(\"{refundId}\", id);\n    caller.getUni(uri, headers);\n  }\n  void changes(String type) {\n    String uri = baseUrl + \"/refunds/\" + type.name() + \"/changes\";\n    caller.postUni(uri, body);\n  }\n  void log(String x) { log.info(\"refund \" + x + \" done\"); }\n}\n",
    );
    sync(&mut f);
    let items = route(&f, "GET /refunds/{id}/items");
    assert_eq!(
        pairs(&items, "clients", "literal", "method"),
        [pv("/refunds/{refundId}/items", "GET")],
        "{items}"
    );
    assert!(
        route(&f, "POST /refunds/{id}/items")["clients"]
            .as_array()
            .unwrap()
            .is_empty()
    ); // only a GET call uses it
    let ch = route(&f, "POST /refunds/{type}/changes");
    assert_eq!(
        pairs(&ch, "clients", "literal", "method"),
        [pv("/refunds/{}/changes", "POST")],
        "{ch}"
    );
    let all = route(&f, "/refunds");
    assert!(
        !col(&all, "clients", "literal")
            .iter()
            .any(|l| l.as_str().is_some_and(|s| s.contains("done")))
    );
}

#[test]
fn test_static_call_to_unindexed_class_is_not_a_caller() {
    let mut f = db_root();
    put(
        &f,
        "Actor.java",
        "package a;\npublic class Actor {\n  static Actor from(String s) { return null; }\n}\n",
    );
    put(
        &f,
        "Repo.java",
        "package a;\nclass Repo {\n  void q(Object p) { run(Tuple.from(p)); }\n  void r() { Actor.from(\"x\"); }\n}\n",
    );
    sync(&mut f);
    assert_eq!(
        col(&sym(&f, "Actor.from"), "callers", "symbol"),
        strs(&["Repo.r"])
    ); // not Repo.q: Tuple is not indexed
    assert_eq!(
        col(&sym(&f, "RefundService.create"), "callers", "symbol"),
        strs(&["RefundApi.create"])
    ); // lower-case hint kept
}

#[test]
fn test_call_on_variable_of_unindexed_type_is_not_a_caller() {
    let mut f = db_root();
    put(
        &f,
        "Cart.java",
        "package a;\npublic class Cart {\n  void store(String s) {}\n}\n",
    );
    put(
        &f,
        "Shop.java",
        "package a;\nimport java.util.*;\nclass Shop {\n  private Cart cart;\n  void a(Map<String, String> m) { m.store(\"k\", \"v\"); }\n  void b() { cart.store(\"x\"); }\n  void c() { var v = cart; v.store(\"y\"); }\n}\n",
    ); // java.util.Map: not indexed; `var`: type unknown, falls back to file/repo
    sync(&mut f);
    assert_eq!(
        col(&sym(&f, "Cart.store"), "callers", "symbol"),
        strs(&["Shop.b", "Shop.c"])
    );
    assert!(sym(&f, "Shop.a")["callees"].as_array().unwrap().is_empty());
}
