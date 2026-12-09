from context_engine.ingest import graph


def test_extract_java_and_openapi():
    java = ('import a.b.Foo;\n@Path("/x")\nclass A extends B {\n  static final String K = "/k/" + Foo.M;\n  String c = "/c/{id}";\n'
            '  @GET @Path(K) void get2() { foo.go(1); get(); }\n}\n')
    r = graph.extract("java", "code", java, [])
    assert [(s[0], s[1], s[2]) for s in r.symbols] == [("get2", "A.get2", "method")]  # `A` is too short
    assert ("inherit", "A", "B", None, 3) not in r.edges  # B too short
    assert ("call", "A.get2", "foo", None, 6) not in r.edges and not any(e[2] == "get" for e in r.edges)  # stop-list
    assert r.routes[0][:4] == ("server", "GET", '"/x"', "K") and r.consts == [("K", '"/k/" + Foo.M')]
    assert [x[4:6] for x in r.routes if x[0] == "client"] == [("/c/{id}", "/c/{}")]  # constants and @Path literals are not clients
    api = [type("C", (), dict(kind="api", symbol="POST /refunds/{id}", start=7))]
    assert graph.extract("yaml", "api", "", api).routes == [("server", "POST", None, None, "/refunds/{id}", "/refunds/{}", "POST /refunds/{id}", 7)]


def _clients(src):
    return sorted((r[4], r[1]) for r in graph.extract("java", "code", src, []).routes if r[0] == "client")


def test_client_method_detection():
    src = '''class C {
  @ConfigProperty(name = "a", defaultValue = "/one/{id}") String one;
  @ConfigProperty(name = "b", defaultValue = "/two") String two;
  @ConfigProperty(name = "c", defaultValue = "/three") String three;
  @ConfigProperty(name = "d", defaultValue = "/four") String four;
  void f() {
    caller.getMono("/inline", X.class);
    caller.getMono(uriBuilder.build(base, one), X.class, h);
    caller.postMono(two); caller.deleteMono(this.two);
    caller.requestToMono(HttpMethod.PATCH, h, three, body);
    String p = "/local";
    webClient.putAbs(p);
    log.info(three + four.length());
  }
}'''
    assert _clients(src) == [("/four", None), ("/inline", "GET"), ("/local", "PUT"), ("/one/{id}", "GET"), ("/three", "PATCH"),
                             ("/two", "DELETE"), ("/two", "POST")]  # `four` is never an argument of a verb call -> unknown
    assert _clients('class C { void f() { map.get("/x/y"); } }') == [("/x/y", None)]  # bare get() is a Map method
