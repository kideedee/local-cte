from context_engine.text import drop_vi, fold, parts, idents


def test_parts():
    assert parts("getRefundById") == ["get", "refund", "by", "id"] and parts("refund_service") == ["refund", "service"]
    assert parts("HTTPServer2") == ["http", "server", "2"]


def test_fold():
    assert fold("Café Über") == "cafe uber"


def test_drop_vi_keeps_code():
    assert drop_vi('log.error("Lỗi đơn", e); // kiểm tra unlockOrder') == 'log.error(" ", e); //  tra unlockOrder'


def test_idents():
    assert sorted(idents("x = getUserName(max_retry); plain").split()) == sorted("get user name max retry".split())


def test_route_norm():
    from context_engine.text import route_norm
    assert route_norm("/refunds/{refundId}/") == route_norm("${BASE}/refunds/${id}") == "/refunds/{}"
    assert route_norm("https://Host:8080/Refunds/12?x=1#f") == "/refunds/{}"
    assert route_norm("/a/:id/b/<uid>/{n:int}/%s") == "/a/{}/b/{}/{}/{}"
    assert route_norm("/") == route_norm("") == "/"
