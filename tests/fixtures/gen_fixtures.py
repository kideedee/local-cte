"""Generate the golden fixtures of the Rust tests by running the Python implementation (the oracle, design R8).

uv run --project W/context-engine-python python tests/fixtures/gen_fixtures.py --python-src W/context-engine-python/src

Writes text.json, sources.json and config.json beside this script. Later groups extend it (chunks, graph, embeddings, tools)."""
import argparse, fnmatch, itertools, json, os, sys, tempfile
from pathlib import Path

ap = argparse.ArgumentParser()
ap.add_argument("--python-src", required=True)
ap.add_argument("--out", default=str(Path(__file__).parent))
args = ap.parse_args()
sys.path.insert(0, args.python_src)
os.environ["CONTEXT_ENGINE_HOME"] = tempfile.mkdtemp()  # config reads it at import; nothing real is touched
from context_engine import config, sources, text  # noqa: E402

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
print("fixtures written to", out)
