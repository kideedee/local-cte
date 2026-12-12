package c;
class TemplateCaller {
  String BASE;
  @ConfigProperty(name = "a", defaultValue = "/cfg/{id}") String cfg;
  void items(String id) {
    String uri = BASE + "/" + Paths.ITEMS.replace("{refundId}", id);
    caller.getUni(uri, headers);
  }
  void changes(String type) {
    String uri = baseUrl + "/refunds/" + type.name() + "/changes";
    caller.postUni(uri, body);
  }
  void log(String x) { log.info("refund " + x + " done"); }
  void other() { caller.putAbs(Paths.OTHER); caller.requestToMono(HttpMethod.PATCH, h, cfg, body); String t = (Uris.ROOT + "/p\"q/Ü"); }
  void m(Map<String, String> m, List<Item> l, var v) { m.store("/x/y", 1); l.add(null); Actor.from("/a/b"); String[] arr; for (Cart c : carts) { c.store(null); } }
}
