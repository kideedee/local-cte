from context_engine.text import fold, parts, idents


def test_parts():
    assert parts("getRefundById") == ["get", "refund", "by", "id"] and parts("refund_service") == ["refund", "service"]
    assert parts("HTTPServer2") == ["http", "server", "2"]


def test_fold():
    assert fold("Hoàn tiền Đơn") == "hoan tien don"


def test_idents():
    assert sorted(idents("x = getUserName(max_retry); plain").split()) == sorted("get user name max retry".split())
