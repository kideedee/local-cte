import subprocess
import pytest
from context_engine import config, store
from context_engine.ingest import sync, sync_repo
from context_engine.retrieve import related, symbol

API = '''package a;
import jakarta.ws.rs.*;
import a.RefundService;
@Path(Uris.ROOT)
public class RefundApi {
  private RefundService refundService;
  @POST @Path("/{refundId}/")
  public void create(String refundId) { refundService.create(refundId); }
  @GET
  public void list() { helper(); }
}
'''
FILES = {
    "Uris.java": 'package a;\npublic class Uris { public static final String ROOT = "/refunds"; }\n',
    "RefundApi.java": API,
    "RefundService.java": "package a;\npublic class RefundService {\n  public void create(String id) {}\n  void helper() {}\n}\n"
                          "class AuditService { void create(String id) {} }\n",
    "RefundServiceImpl.java": "package a;\nclass RefundServiceImpl extends RefundService {}\n",
    "Client.java": 'package b;\npublic class Client {\n  String url = "${BASE}/ignored";\n  String p = "http://h/Refunds/12";\n  String q = "/refunds/";\n'
                   '  void f() { caller.getMono(p); }\n}\n',
}


@pytest.fixture
def db_root(tmp_path, monkeypatch):
    r = tmp_path / "repo"; r.mkdir()
    subprocess.run(["git", "init", "-q", str(r)], check=True)
    for rel, c in FILES.items():
        (r / rel).write_text(c)
    subprocess.run(["git", "-C", str(r), "add", "-A"], check=True)
    monkeypatch.setattr(config, "HOME", tmp_path)
    monkeypatch.setattr(config, "DB", tmp_path / "t.db")
    monkeypatch.setattr(sync, "_skipped", {})
    monkeypatch.setattr(sync, "_rules", {})
    db = store.connect()
    sync_repo(db, "r", str(r))
    return db, r


def test_route_handlers_and_clients(db_root):
    db, root = db_root
    out = related.route(db, "r", "POST /refunds/{id}")
    assert out["found"] and out["route"] == "/refunds/{}"
    assert [(h["symbol"], h["method"]) for h in out["handlers"]] == [("RefundApi.create", "POST")]  # constant ROOT resolved across files
    assert out["clients"] == []  # the only client calls GET, not POST
    assert [(c["literal"], c["method"]) for c in related.route(db, "r", "/refunds/{id}")["clients"]] == [("http://h/Refunds/12", "GET")]  # host, case and number normalised away
    assert related.route(db, "r", "PATCH /refunds/{id}")["clients"] == []  # the only client calls GET
    assert len(related.route(db, "r", "GET /refunds/{id}")["clients"]) == 1
    both = related.route(db, "r", "/refunds")
    assert [h["symbol"] for h in both["handlers"]] == ["RefundApi.list"] and [c["literal"] for c in both["clients"]] == ["/refunds/"]
    assert related.route(db, "r", "DELETE /refunds")["found"] is False


def test_route_follows_constant_change(db_root):
    db, root = db_root
    (root / "Uris.java").write_text('package a;\npublic class Uris { public static final String ROOT = "/returns"; }\n')
    sync_repo(db, "r", str(root))
    assert related.route(db, "r", "GET /returns")["found"] and not related.route(db, "r", "GET /refunds")["found"]


def test_symbol_callers_callees_preference(db_root):
    db, root = db_root
    out = related.symbol(db, "r", "RefundService.create")
    assert [d["symbol"] for d in out["definitions"]] == ["RefundService.create"]
    assert [c["symbol"] for c in out["callers"]] == ["RefundApi.create"]  # receiver refundService -> RefundService, not AuditService.create
    assert related.symbol(db, "r", "AuditService.create")["callers"] == []
    api = related.symbol(db, "r", "RefundApi.list")
    assert [c["symbol"] for c in api["callees"]] == ["RefundService.helper"]
    cls = related.symbol(db, "r", "RefundService")
    assert [c["symbol"] for c in cls["inherited_by"]] == ["RefundServiceImpl"]
    assert [c["path"] for c in cls["imported_by"]] == []  # `import a.RefundService` -> a/RefundService.java, repo path has no `a/`
    assert related.symbol(db, "r", "Nope")["found"] is False


def test_symbol_hits_and_delete(db_root):
    db, root = db_root
    got = symbol.hits(db, "where is refund created", ["RefundService"], None, None, None, None)
    assert [h["path"] for h in got][0] == "RefundService.java" and {h["path"] for h in got} >= {"RefundServiceImpl.java"}
    (root / "RefundApi.java").unlink()
    sync_repo(db, "r", str(root))
    assert related.route(db, "r", "POST /refunds/{id}")["found"] is False
    assert db.execute("SELECT count(*) FROM symbols s LEFT JOIN files f ON f.id=s.file_id WHERE f.id IS NULL").fetchone()[0] == 0


def test_symbol_hits_ignore_plain_words(db_root):
    db, _ = db_root
    assert symbol.hits(db, "where is the refund service created", None, None, None, None, None) == []  # plain English words
    assert [h["path"] for h in symbol.hits(db, "who calls RefundService.create", None, None, None, None, None)][:1] == ["RefundService.java"]


def test_client_templates_with_constants_and_variables(db_root):
    db, root = db_root
    (root / "Paths.java").write_text('package c;\npublic interface Paths { String ITEMS = "refunds/{refundId}/items"; }\n')
    (root / "TemplateCaller.java").write_text(
        'package c;\nclass TemplateCaller {\n'
        '  String BASE;\n'
        '  void items(String id) {\n'
        '    String uri = BASE + "/" + Paths.ITEMS.replace("{refundId}", id);\n'  # base + shared constant, in another file
        '    caller.getUni(uri, headers);\n'
        '  }\n'
        '  void changes(String type) {\n'
        '    String uri = baseUrl + "/refunds/" + type.name() + "/changes";\n'  # variable in the middle of the path
        '    caller.postUni(uri, body);\n'
        '  }\n'
        '  void log(String x) { log.info("refund " + x + " done"); }\n'  # not a path: no client
        '}\n')
    subprocess.run(["git", "-C", str(root), "add", "-A"], check=True)
    sync_repo(db, "r", str(root))
    items = related.route(db, "r", "GET /refunds/{id}/items")["clients"]
    assert [(c["literal"], c["method"]) for c in items] == [("/refunds/{refundId}/items", "GET")], items
    assert related.route(db, "r", "POST /refunds/{id}/items")["clients"] == []  # only a GET call uses it
    ch = related.route(db, "r", "POST /refunds/{type}/changes")["clients"]
    assert [(c["literal"], c["method"]) for c in ch] == [("/refunds/{}/changes", "POST")], ch
    assert not any("done" in (c["literal"] or "") for c in related.route(db, "r", "/refunds")["clients"])


def test_static_call_to_unindexed_class_is_not_a_caller(db_root):
    db, root = db_root
    (root / "Actor.java").write_text("package a;\npublic class Actor {\n  static Actor from(String s) { return null; }\n}\n")
    (root / "Repo.java").write_text("package a;\nclass Repo {\n  void q(Object p) { run(Tuple.from(p)); }\n  void r() { Actor.from(\"x\"); }\n}\n")
    subprocess.run(["git", "-C", str(root), "add", "-A"], check=True)
    sync_repo(db, "r", str(root))
    assert [c["symbol"] for c in related.symbol(db, "r", "Actor.from")["callers"]] == ["Repo.r"]  # not Repo.q: Tuple is not indexed
    assert [c["symbol"] for c in related.symbol(db, "r", "RefundService.create")["callers"]] == ["RefundApi.create"]  # lower-case hint kept


def test_call_on_variable_of_unindexed_type_is_not_a_caller(db_root):
    db, root = db_root
    (root / "Cart.java").write_text("package a;\npublic class Cart {\n  void store(String s) {}\n}\n")
    (root / "Shop.java").write_text("package a;\nimport java.util.*;\nclass Shop {\n  private Cart cart;\n"
                                    "  void a(Map<String, String> m) { m.store(\"k\", \"v\"); }\n"  # java.util.Map: not indexed
                                    "  void b() { cart.store(\"x\"); }\n"
                                    "  void c() { var v = cart; v.store(\"y\"); }\n}\n")  # `var`: type unknown, falls back to file/repo
    subprocess.run(["git", "-C", str(root), "add", "-A"], check=True)
    sync_repo(db, "r", str(root))
    assert [c["symbol"] for c in related.symbol(db, "r", "Cart.store")["callers"]] == ["Shop.b", "Shop.c"]
    assert [c["symbol"] for c in related.symbol(db, "r", "Shop.a")["callees"]] == []
