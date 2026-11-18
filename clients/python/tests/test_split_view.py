"""Session.split_view: the desktop app's Window › Split View as one call (the app itself is tested in
crates/ui-egui/src/tests_split.rs)."""
from splinx.client import Session


class _Socket:
    def close(self):
        pass


def _session(replies):
    s = Session.__new__(Session)
    s._proc, s._sock, s.kind = None, _Socket(), "app test"
    s._init(3_000_000)
    sent = []

    def send(method, params):
        sent.append((method, params))
        return {"ok": True, "result": replies.pop(0)}

    s._send = send
    return s, sent


def test_split_view_sends_view_split_with_the_given_options():
    s, sent = _session([{"mode": "horizontal", "active": 0}, {"mode": "off"}])
    assert s.split_view(ratio=0.6, detail=True)["mode"] == "horizontal"
    assert sent[0] == ("engine.execute", {"command": "view.split", "params": {"mode": "horizontal", "ratio": 0.6,
                                                                              "detail": True}})
    s.split_view("off")
    assert sent[1][1]["params"] == {"mode": "off"}, "options left out are not sent"
