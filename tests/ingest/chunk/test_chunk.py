import logging
from context_engine.ingest.chunk import chunk_file


def cover(ch, text):  # every non-blank line is inside some chunk
    n = text.rstrip("\n").split("\n")
    inside = {i for c in ch for i in range(c.start, c.end + 1)}
    assert all(i + 1 in inside for i, l in enumerate(n) if l.strip())


def test_java_small_and_large():
    small = "package a;\nimport b.C;\npublic class A {\n  void f() {}\n}\n"
    ch = chunk_file("A.java", "java", "code", small)
    assert [(c.start, c.end, c.symbol) for c in ch] == [(1, 5, "A")]
    big = "package a;\n/** doc */\npublic class Big {\n" + "".join(
        f"  /** m{i} */\n  public void m{i}() {{\n" + "    int x = 1;\n" * 30 + "  }\n" for i in range(10)) + "}\n"
    ch = chunk_file("Big.java", "java", "code", big)
    assert len(ch) > 1 and all(c.end - c.start + 1 <= 150 for c in ch), ch
    cover(ch, big)
    lines = big.split("\n")
    for i in range(10):  # each method (with its javadoc) wholly inside one chunk
        a = lines.index(f"  /** m{i} */") + 1
        b = a + 32
        assert any(c.start <= a and b <= c.end for c in ch), (i, ch)
    assert ch[0].symbol == "Big" and all(c.symbol.startswith("Big") for c in ch)


def test_java_symbol_qualified_and_broken():
    src = "class A {\n" + "".join(f"  void m{i}() {{\n" + "    int x;\n" * 40 + "  }\n" for i in range(5)) + "}\n"
    ch = chunk_file("A.java", "java", "code", src)
    assert [(c.start, c.end, c.symbol) for c in ch] == [(1, 127, "A"), (128, 212, "A.m3")]  # symbol = first definition
    junk = "}{ ) ( ;;; class\n" * 50  # >30% error lines: line windows
    ch = chunk_file("J.java", "java", "code", junk)
    assert [(c.start, c.end, c.symbol) for c in ch] == [(1, 50, None)]  # one window, no AST symbols


def test_fallback_windows():
    t = "\n".join(f"l{i}" for i in range(1, 121)) + "\n"
    ch = chunk_file("x.tf", "tf", "code", t)
    assert [(c.start, c.end) for c in ch] == [(1, 60), (51, 110), (101, 120)]
    assert [(c.start, c.end) for c in chunk_file("e.txt", "txt", "doc", "")] == [(1, 1)]


def test_markdown():
    t = "intro\n# Payments\n## Refunds\n" + "text\n" * 20 + "## Other\nx\n```\n# not heading\n```\n#### deep\ny\n"
    ch = chunk_file("R.md", "markdown", "doc", t)
    assert [c.symbol for c in ch] == [None, "Payments > Refunds", "Payments > Other"], ch
    assert (ch[1].start, ch[1].end) == (3, 23)
    long = "# T\n" + "para\nmore\n\n" * 80
    ch = chunk_file("L.md", "markdown", "doc", long)
    assert len(ch) > 1 and all(c.end - c.start + 1 <= 150 for c in ch) and all(c.symbol == "T" for c in ch)


OAS = """openapi: 3.0.0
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
"""


def test_openapi(caplog):
    ch = chunk_file("openapi.yaml", "yaml", "api", OAS)
    assert [(c.symbol, c.start, c.end, c.kind) for c in ch] == [
        ("POST /refunds", 5, 14, "api"), ("GET /refunds", 15, 16, "api"), ("DELETE /x/{id}", 18, 19, "api")], ch
    assert "Create refund" in ch[0].text and "orderId" in ch[0].text and "RefundReq" in ch[0].text
    js = '{\n\t"openapi": "3.0.0",\n\t"paths": {"/a": {"get": {\n\t"summary": "S"\n}}}\n}\n'
    assert [c.symbol for c in chunk_file("o.json", "json", "api", js)] == ["GET /a"]
    assert chunk_file("c.yml", "yaml", "code", "a: 1\nb: 2\n")[0].end == 2   # not OpenAPI: windows, silent
    with caplog.at_level(logging.WARNING, logger="context_engine"):
        bad = chunk_file("openapi.yaml", "yaml", "api", "openapi: 3\npaths: [\n  - : :\n")
    assert bad[0].start == 1 and "openapi.yaml" in caplog.text
