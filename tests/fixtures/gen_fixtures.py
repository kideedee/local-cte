"""Generate the golden fixtures of the Rust tests by running the Python implementation (the oracle, design R8).

uv run --project W/context-engine-python python tests/fixtures/gen_fixtures.py --python-src W/context-engine-python/src

Writes graph.json (+ graph/), text.json, sources.json, config.json, chunks.json, index_rows.json, tools.json and embeddings.json (+ the sample files under chunks/) beside this script.
Later groups extend it (graph, embeddings, tools)."""
import argparse, fnmatch, hashlib, itertools, json, os, sys, tempfile
from pathlib import Path

ap = argparse.ArgumentParser()
ap.add_argument("--python-src", required=True)
ap.add_argument("--out", default=str(Path(__file__).parent))
args = ap.parse_args()
sys.path.insert(0, args.python_src)
os.environ["CONTEXT_ENGINE_HOME"] = tempfile.mkdtemp()  # config reads it at import; nothing real is touched
from context_engine import config, sources, text  # noqa: E402
from context_engine.ingest.chunk import chunk_file  # noqa: E402

out = Path(args.out)


def dump(name, obj):
    (out / name).write_text(json.dumps(obj, ensure_ascii=False, indent=1) + "\n")


FOLD = ["Café Über", "Hà Nội: Đường Nguyễn Huệ, Thành phố Hồ Chí Minh", "ĐÀO TẠO đào tạo", "İstanbul İSTANBUL", "ΟΔΥΣΣΕΥΣ Σίσυφος ΑΣ", "ǅ ẞ Straße",
        "é é ậ", "नमस्ते हिन्दी", "ｆｕｌｌ ＷＩＤＴＨ", "ﬁ ﬂ № ㎏", "", "plain ascii 123"]
IDS = ["getRefundById", "refund_service", "HTTPServer", "HTTPServer2", "parseXMLFile", "v2Api", "XMLHttpRequest", "ABC", "abc", "aB", "a1b2", "x_y__z",
       "CONSTANT_NAME", "getUserName", "ĐơnHàng", "caféLatte", "٣٤abc", "ünicodeNameX", "", "_", "__init__", "A", "Ab", "ABc", "ABCd1E"]
IDENTS = ["x = getUserName(max_retry); plain", "HTTPServer parseXMLFile v2Api", "Đơn hàng getOrderById tạo", "a_b c-d e.f camelCase 12ab 3dX", "", "$ref_id @Path(\"/x\")",
          "über_cool fooBar\nbazQux\tlast_one", "٣٤abc xY"]
VI = ['log.error("Lỗi đơn", e); // kiểm tra unlockOrder', "Hà Nội unlockOrder", "ĐƠN đơn Đơn", "plain code only", "", "ăn ÂN a_ă b"]
ROUTES = ["/refunds/{refundId}/", "${BASE}/refunds/${id}", "https://Host:8080/Refunds/12?x=1#f", "/a/:id/b/<uid>/{n:int}/%s", "/", "", "/Users/{id}/Orders/%d",
          "http://h", "ftp://host/Path/x/", "/x/y?z=/q", "{id}/x", "${BASE}x/y", "api/v1/Items/42", "/ a b /", "  /pad/{x}  ", "/v1/{a}/{b}/", "x/y/z", "//double//slash/",
          "/a#frag", ":id/rest", "<id>/rest", "%s/rest", "12/rest", "/Éé/ĐĐ", "https://h.example/%s/y", "/{}/x", "/a/{b/c}/d"]
dump("text.json", {
    "fold": [[s, text.fold(s)] for s in FOLD], "parts": [[s, text.parts(s)] for s in IDS],
    "idents": [[s, text.idents(s)] for s in IDENTS], "drop_vi": [[s, text.drop_vi(s)] for s in VI],
    "route_norm": [[s, text.route_norm(s)] for s in ROUTES]})

GLOBS = ["**/dist/**", "*.min.js", "package-lock.json", "*.generated.*", "src/*.java", "src/**/*.java", "**/node_modules/**", "a?c", "docs/**", "**", "*", "x/**/y", "*_pb2.py", "a.b", "[x]*", "a+b"]
PATHS = ["a/dist/x", "distx/a", "dist/x", "app.min.js", "a/b/app.min.js", "package-lock.json", "web/package-lock.json", "A.generated.java", "src/A.java", "src/a/b/A.java",
         "src/x/A.java.bak", "n/node_modules/m/i.js", "abc", "a/abc", "a/b/c", "docs/x/y.txt", "x/y", "x/q/y", "x/q/r/y", "m_pb2.py", "a.b", "axb", "xy", "a+b", "ÉÀ/ü.java"]
FN_PAT = ["*.java", "src/*", "src/*/A.java", "[abc]*", "[!abc]*", "[a-c]x", "[]a]x", "[!]a]x", "a[", "a[]", "[a-]x", "[--0]", "[z-a]", "[^a]x", "[[]x", "[a&&b]", "[a||b]", "[a~~b]", "[\\]x", "[a\\-c]",
          "?", "??", "a*b*c", "**/x", "*", "", "[!]", "[a-c-e]x", "x[0-9][0-9]", "[a-cx-z]", "a\\b", "src/**/*.java"]
FN_NAME = ["A.java", "src/A.java", "src/x/A.java", "bx", "ax", "dx", "!x", "]x", "ax]", "-x", "^x", "[x", "&", "|", "~", "a", "ab", "abc", "axbxc", "a/b", "x1", "x12", "a\\b", "\\x", "y", "b", "e", "", "\n", "src/a/b/c.java"]
dump("sources.json", {
    "glob": [[g, p, bool(sources.glob_re(g).match(p))] for g, p in itertools.product(GLOBS, PATHS)],
    "fnmatch": [[p, n, fnmatch.fnmatchcase(n, p)] for p, n in itertools.product(FN_PAT, FN_NAME)],
    "file_meta": [[p, *sources.file_meta(p)] for p in ["A.java", "a/B.PY", "x.yaml", "openapi.yaml", "dir/Swagger.JSON", "api/openapi-v2.yml", "openapi.txt", "Makefile", ".bashrc", ".gitignore.bak",
                                                      "a.b.c", "x.", "dir.d/file", "dir.d/.hidden", "a/b/c.TSX", "x.unknownext", "web/app.html", "pom.xml", "..x", "build.gradle", ".yaml", "x.proto"]]})

# config.toml written by Python `_save` on top of a preexisting file (design: "Config written by Rust is readable by Python")
pre = 'port = 1\nmodel = "multilingual-e5-small"\ndevice = "cpu"\nthreads = 3\nmodels_dir = "m"\nother = "dropped"\n'
cfg_file = Path(os.environ["CONTEXT_ENGINE_HOME"]) / "config.toml"
cfg_file.write_text(pre)
repos = [{"name": "a", "path": "/tmp/a"}, {"name": 'Việt "q"', "path": "/tmp/Việt\\x\ty"}]
config._save({"port": 6701, "repos": repos})
dump("config.json", {"pre": pre, "port": 6701, "repos": repos, "out": cfg_file.read_text()})

# ---- chunks: sample files (written here, so the generator is the single source) and what the Python chunkers make of them
CH = out / "chunks"
CH.mkdir(exist_ok=True)
JAVA_BIG = ("package com.example.refund;\n\nimport java.util.List;\n\n/** Refund service: the class doc. */\n@Service\npublic class RefundService {\n    private static final String BASE = \"/refunds\";\n\n"
            + "".join(f"    /**\n     * Method {i} javadoc.\n     */\n    @Override\n    public int method{i}(int a) {{\n" + "".join(f"        int v{j} = a + {j}; // step\n" for j in range(25))
                      + "        return a;\n    }\n\n" for i in range(12))
            + "    public static class Inner {\n        void deep() {}\n    }\n\n    enum Status { OPEN, CLOSED }\n\n    interface Hook { void run(); }\n}\n")
JAVA_HUGE = "class Huge {\n    String s = \"\"\"\n" + "".join(f"        line {i} of a text block\n" for i in range(400)) + "    \"\"\";\n}\n"
JAVA_BIG_METHOD = "class Wide {\n    void giant() {\n" + "".join(f"        call{i}();\n" for i in range(320)) + "    }\n    void after() {}\n}\n"
SAMPLES = {
    "Small.java": "package a;\nimport b.C;\npublic class Small {\n  void f() {}\n}\n",
    "RefundService.java": JAVA_BIG,
    "Huge.java": JAVA_HUGE,
    "Wide.java": JAVA_BIG_METHOD,
    "Controller.java": 'package a;\n\n@Path("/orders")\npublic class OrderController {\n  // Chính sách hoàn tiền\n  @GET @Path("/{id}")\n  public Order get(@PathParam("id") String id) { return repo.find(id); }\n\n'
                       '  @POST\n  public Response create(Order o) {\n    return Response.ok().build();\n  }\n}\n',
    "Mild.java": "class Mild {\n" + "".join(f"  void m{i}() {{ int x{i}; }}\n" for i in range(30)) + "  void broken( {\n" + "".join(f"  void n{i}() {{}}\n" for i in range(30)) + "}\n",
    "Broken.java": "}{ ) ( ;;; class\n" * 50,
    "Empty.java": "",
    "NoNewline.java": "class N { void f() {} }",
    "Crlf.java": "package a;\r\npublic class Crlf {\r\n  void f() {}\r\n}\r\n",
    "Unicode.java": "class Ünï {\n  String s = \"héllo wörld 😀\";\n  void ñ() {}\n}\n",
    "main.tf": "".join(f'resource "x" "r{i}" {{\n  name = "n{i}"\n}}\n' for i in range(50)),
    "app.properties": "a=1\nb=2\n",
    "script.sh": "#!/bin/sh\necho hi",
    "blank.sql": "\n\n\n",
    "plain.yaml": "a: 1\nb:\n  - x\n",
    "plain.json": '{"a": 1, "paths": {}}\n',
    "openapi.yaml": """openapi: 3.0.0
info:
  title: Refunds
  description: |
    # not a comment line
    multi-line
paths:
  # refunds
  /refunds:
    parameters:
      - name: shared
        in: query
    post:
      operationId: createRefund
      summary: Create refund
      description: >-
        Creates a refund
        for an order.
      parameters:
        - name: orderId
          in: query
        - $ref: '#/components/parameters/Trace'
      requestBody:
        content:
          application/json:
            schema:
              $ref: '#/components/schemas/RefundReq'
      responses:
        '200':
          content:
            application/json:
              schema:
                $ref: '#/components/schemas/Refund'
        '400':
          $ref: '#/components/responses/Bad'

      # trailing comment of post

    get:
      summary: List refunds
      responses: {200: {description: ok}}
    x-internal: true

  /refunds/{id}:
    delete: {summary: "Del", responses: {204: {description: gone}}}
    put:
      summary: Put
      description: |
        Block literal
        # looks like a comment
  /empty:
    options:
components:
  schemas:
    Refund: {type: object}
""",
    "swagger.yaml": "swagger: '2.0'\ninfo: {title: t}\npaths:\n  /a:\n    get:\n      summary: A\n      parameters:\n        - name: q\n          in: query\n    HEAD:\n      summary: H\n  /b:\n    patch:\n      summary: B\n",
    "openapi.json": json.dumps({"openapi": "3.0.0", "paths": {"/pets": {"get": {"summary": "List", "parameters": [{"name": "limit"}], "responses": {"200": {"content": {"application/json": {"schema": {"$ref": "#/components/schemas/Pets"}}}}}},
                                                                  "post": {"summary": "Create"}}, "/pets/{id}": {"delete": {"summary": "Del"}}}}, indent=2) + "\n",
    "tabbed.json": '{\n\t"openapi": "3.0.0",\n\t"paths": {\n\t\t"/a": {\n\t\t\t"get": {\n\t\t\t\t"summary": "S"\n\t\t\t},\n\t\t\t"post": {"summary": "P"}\n\t\t}\n\t}\n}\n',
    "compact.json": '{"openapi":"3.0.0","paths":{"/a":{"get":{"summary":"S"},"put":{"summary":"P"}}}}',
    "crlf-openapi.yaml": "openapi: 3.0.0\r\npaths:\r\n  /a:\r\n    get:\r\n      summary: A\r\n\r\n    post:\r\n      summary: B\r\n",
    "nonewline-openapi.yaml": "openapi: 3.0.0\npaths:\n  /a:\n    get:\n      summary: A",
    "anchors-openapi.yaml": "openapi: 3.0.0\npaths:\n  /a:\n    get: &g\n      summary: Shared\n      description: &d text\n    post: *g\n  /b:\n    get:\n      summary: *d\n",
    "nopaths-openapi.yaml": "openapi: 3.0.0\ninfo: {title: t}\n",
    "emptypaths-openapi.yaml": "openapi: 3.0.0\npaths: {}\n",
    "broken-openapi.yaml": "openapi: 3\npaths: [\n  - : :\n",
    "multidoc-openapi.yaml": "openapi: 3.0.0\npaths:\n  /a:\n    get:\n      summary: A\n---\nother: 1\n",
    "api/openapi.yml": "openapi: 3.1.0\npaths:\n  /v1/{id}:\n    get:\n      operationId: getOne\n      summary: 'Quoted: yes'\n      parameters:\n        - {name: id, in: path}\n",
}
chunks = {}
for rel, body in SAMPLES.items():
    f = CH / rel
    f.parent.mkdir(parents=True, exist_ok=True)
    f.write_bytes(body.encode())
    t = sources.read_text(str(f))
    lang, kind = sources.file_meta(rel)
    cs = chunk_file(rel, lang, kind, t)
    chunks[rel] = {"lang": lang, "kind": kind, "chunks": [
        {"start": c.start, "end": c.end, "kind": c.kind, "symbol": c.symbol, "sha1": hashlib.sha1(c.text.encode()).hexdigest(), **({"text": c.text} if c.kind == "api" else {})} for c in cs]}
dump("chunks.json", chunks)

# ---- index rows: what `sync.index_file` stores for those files (files, chunks, FTS) and the embed text / chunk hash
from context_engine import store  # noqa: E402
from context_engine.ingest import sync  # noqa: E402
db = store.connect()
for rel in SAMPLES:
    sync.index_file(db, "repo", f"x/{rel}", sources.read_text(str(CH / rel)), 1, 2, "now")
db.commit()
rows = db.execute("SELECT f.path,f.lang,f.kind,f.sha1,c.start_line,c.end_line,c.kind,c.symbol,c.hash,t.path,t.body,t.idents FROM chunks c JOIN files f ON f.id=c.file_id "
                  "JOIN chunks_fts t ON t.rowid=c.id ORDER BY f.path,c.start_line").fetchall()
HASHES = [("repo", "a/B.java", "B.m", "int x;\n// Chính sách hoàn tiền\nreturn 1;"), ("r", "x.tf", None, ""), ("r", "Ü.java", "Ü", "héllo 😀 getUserName"), ("repo", "a/B.java", "", "plain")]
dump("index_rows.json", {"rows": rows, "hashes": [[*h, sync.embed_text(*h), sync.chunk_hash(*h)] for h in HASHES], "sha1": [[t, sync.sha1(t)] for t in ["", "abc", "Chính sách 😀"]]})
# ---- MCP surface: server name, instructions, tool list with input schemas, and the validation errors (tools.json)
import asyncio  # noqa: E402
from context_engine.server import mcp  # noqa: E402


async def _errors():
    cases = [("search", {"query": "x", "k": 0}), ("search", {}), ("search", {"query": "a", "repos": ["zz"]}), ("search", {"query": "a", "path_glob": "a[b"}),
             ("related", {"repo": "x", "symbol": "a"})]
    res = []
    for name, a in cases:
        try:
            await mcp.call_tool(name, a)
        except Exception as e:
            res.append([name, a, str(e)])  # wire text: the framework prefixes `Error executing tool <name>: `
    return res


dump("tools.json", {"name": mcp.name, "instructions": mcp.instructions,
                    "tools": [{"name": t.name, "description": t.description, "inputSchema": t.input_schema} for t in asyncio.run(mcp.list_tools())],
                    "errors": asyncio.run(_errors())})
# ---- embeddings (embeddings.json): 20 texts embedded by the real qwen3 model (queries with the query prefix, documents with the doc prefix)
from context_engine import embedding  # noqa: E402
if not embedding.available(config.MODEL):  # the temp HOME above has no models: use the shared model dir
    config.MODELS_DIR = Path.home() / ".context-engine" / "models"
LONG = "public void process() {\n" + "".join(f"    int value{i} = compute(item{i}) + offset;\n" for i in range(400)) + "}"  # > EMBED_MAX_TOKENS: truncated
QUERIES = ["where are refunds handled", "how is the order status changed", "cách tính phí vận chuyển", "RefundService.cancel", "POST /api/v1/orders", "x",
           "database connection pool settings", "ünïcode Straße İstanbul", "retry with exponential backoff", "which class validates the JWT token"]
DOCS = ["repo/src/RefundService.java\nRefundService.cancel\npublic void cancel(Long id) { repo.delete(id); }", "repo/README.md\n\n# Orders\nCreate an order with POST /orders.",
        "repo/a/B.java\nB.m\nint x = 1;\nreturn x;", "repo/openapi.yaml\nGET /refunds/{id}\nget: summary: fetch a refund", "repo/x.tf\n\n", LONG,
        "repo/app.properties\n\nspring.datasource.hikari.maximum-pool-size=20", "repo/Ü.java\nÜ\nclass Ü { String héllo = \"😀\"; }",
        "repo/Retry.java\nRetry.run\nfor (int i = 0; i < 5; i++) { try { return call(); } catch (Exception e) { sleep(100L << i); } }", "a"]
embs = embedding.get(config.MODEL)
assert embs is not None, "qwen3 model files missing"
vq, vd = embs.embed(QUERIES, query=True), embs.embed(DOCS)
dump("embeddings.json", {"model": config.MODEL, "revision": config.MODEL_SPECS[config.MODEL]["revision"],
                         "texts": [[t, True, [round(float(x), 7) for x in v]] for t, v in zip(QUERIES, vq)] + [[t, False, [round(float(x), 7) for x in v]] for t, v in zip(DOCS, vd)],
                         "keys": [[m, h, embedding.key(m, h)] for m in config.MODEL_SPECS for h in ("abc", "")],
                         "int8": [[[0.5, -0.5, 0.0039, 0.0118, 1.0, -1.0, 0.999, 0.00393700787], embedding.to_int8(__import__("numpy").array([0.5, -0.5, 0.0039, 0.0118, 1.0, -1.0, 0.999, 0.00393700787], __import__("numpy").float32)).tolist()]]})
# ---- code graph (graph.json): symbols, edges, routes, consts of a fixture Java project (+ one OpenAPI file) after index_file and resolve_routes
from context_engine.ingest import resolve  # noqa: E402
GR = out / "graph"
GRAPH_FILES = {
    "Uris.java": 'package a;\npublic class Uris { public static final String ROOT = "/refunds"; static final String SUB = ROOT + "/sub"; }\n',
    "Paths.java": 'package c;\npublic interface Paths { String ITEMS = "refunds/{refundId}/items"; String OTHER = Uris.ROOT + "/other/" + MISSING; }\n',
    "RefundApi.java": "package a;\nimport jakarta.ws.rs.*;\nimport a.RefundService;\nimport java.util.List;\nimport a.util.*;\n@Path(Uris.ROOT)\npublic class RefundApi {\n  private RefundService refundService;\n"
                      "  @POST @Path(\"/{refundId}/\")\n  public void create(String refundId) { refundService.create(refundId); this.refundService.audit(); }\n  @GET\n  public void list() { helper(); }\n"
                      "  @GET @PUT @Path(Uris.SUB)\n  void multi() {}\n  @DELETE @Path(\"x\" + Uris.ROOT)\n  void weird() {}\n  @Path(value = \"/v\", name = \"n\") @HEAD void head() {}\n"
                      "  class Inner { @OPTIONS void opt() { new Helper(); } }\n}\n",
    "RefundService.java": "package a;\npublic class RefundService {\n  public void create(String id) {}\n  void helper() {}\n  void audit() {}\n}\nclass AuditService { void create(String id) {} }\n"
                          "interface Marker {}\nenum Color { RED; void paint() {} }\nrecord Pair(int a) { void swap() {} }\n",
    "RefundServiceImpl.java": "package a;\nclass RefundServiceImpl extends RefundService implements Marker, Comparable<RefundService> { RefundServiceImpl() { super(); } }\n",
    "Client.java": 'package b;\npublic class Client {\n  String url = "${BASE}/ignored";\n  String p = "http://h/Refunds/12";\n  String q = "/refunds/";\n  static final String K = "/const/path";\n'
                  '  void f() { caller.getMono(p); }\n}\n',
    "TemplateCaller.java": 'package c;\nclass TemplateCaller {\n  String BASE;\n  @ConfigProperty(name = "a", defaultValue = "/cfg/{id}") String cfg;\n  void items(String id) {\n'
                           '    String uri = BASE + "/" + Paths.ITEMS.replace("{refundId}", id);\n    caller.getUni(uri, headers);\n  }\n  void changes(String type) {\n'
                           '    String uri = baseUrl + "/refunds/" + type.name() + "/changes";\n    caller.postUni(uri, body);\n  }\n  void log(String x) { log.info("refund " + x + " done"); }\n'
                           '  void other() { caller.putAbs(Paths.OTHER); caller.requestToMono(HttpMethod.PATCH, h, cfg, body); String t = (Uris.ROOT + "/p\\"q/Ü"); }\n'
                           '  void m(Map<String, String> m, List<Item> l, var v) { m.store("/x/y", 1); l.add(null); Actor.from("/a/b"); String[] arr; for (Cart c : carts) { c.store(null); } }\n}\n',
    "Shop.java": "package a;\nimport java.util.*;\nclass Shop {\n  private Cart cart;\n  void a(Map<String, String> m) { m.store(\"k\", \"v\"); }\n  void b() { cart.store(\"x\"); }\n"
                 "  void c() { var v = cart; v.store(\"y\"); }\n  void d() { try (Cart r = new Cart()) { r.store(\"z\"); } catch (Exception e) { e.printStackTrace(); } }\n}\n",
    "Cart.java": "package a;\npublic class Cart {\n  void store(String s) {}\n}\n",
    "Broken.java": "package a;\nclass Broken { void f( { }\n",
    "openapi.yaml": "openapi: 3.0.0\npaths:\n  /refunds/{id}:\n    get:\n      summary: Get\n    post:\n      summary: Create\n  /pets:\n    delete:\n      summary: D\n",
}
GR.mkdir(exist_ok=True)
gdb = store.connect()
graph_rows = {}
for rel, body in GRAPH_FILES.items():
    (GR / rel).write_text(body)
    t = sources.read_text(str(GR / rel))
    lang, kind = sources.file_meta(rel)
    graph_rows[rel] = [list(map(lambda r: list(r), x)) for x in sync.graph.extract(lang, kind, t, chunk_file(rel, lang, kind, t))]
    sync.index_file(gdb, "r", rel, t, 1, 2, "now")
resolve.resolve_routes(gdb)
gdb.commit()
q = lambda sql: [list(r) for r in gdb.execute(sql).fetchall()]
dump("graph.json", {"extract": graph_rows,
    "symbols": q("SELECT f.path,s.name,s.lname,s.qual,s.kind,s.start_line,s.end_line FROM symbols s JOIN files f ON f.id=s.file_id ORDER BY 1,2,3,4,5,6,7"),
    "edges": q("SELECT f.path,e.kind,e.src,e.dst,e.hint,e.line FROM edges e JOIN files f ON f.id=e.file_id ORDER BY 1,2,3,4,5,6"),
    "routes": q("SELECT f.path,r.role,r.method,r.base,r.expr,r.path,r.norm,r.symbol,r.line FROM routes r JOIN files f ON f.id=r.file_id ORDER BY 1,2,3,4,5,6,7,8,9"),
    "consts": q("SELECT f.path,c.name,c.expr FROM consts c JOIN files f ON f.id=c.file_id ORDER BY 1,2,3")})
print("fixtures written to", out)
