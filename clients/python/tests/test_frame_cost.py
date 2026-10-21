"""What a frame costs in Python, counted rather than timed: work the client must not repeat per shape."""
import json

from splinx import client
from splinx.client import Session, _approx_size, _site


def _here():
    return _site(), _site(chain=False)


def test_the_short_walk_finds_the_same_line():
    full, short = _here()
    assert short[:2] == full[:2]
    assert short[2] is None and full[2] is not None


def test_queueing_encodes_no_json(monkeypatch):
    with Session() as s:
        s.ex("file.new", width=100, height=100)
        calls = []
        real = client.json.dumps
        monkeypatch.setattr(client.json, "dumps", lambda *a, **k: calls.append(1) or real(*a, **k))
        for i in range(50):
            s.queue("path.create", d=f"M{i},0 L{i},10", closed=False, appearance={"fill": None, "stroke": "#000000"})
        assert calls == [], "a queued call is encoded once, when the batch goes"
        s.flush()
        assert len(calls) == 1


def test_the_size_estimate_is_close():
    for params in ({"d": "M1.00,2.00 L3.00,4.00 " * 50, "closed": True, "appearance": {"fill": "#123456", "stroke": None}},
                   {"x": 1.5, "y": 2.25, "width": 10.0, "height": 4.0, "appearance": {"fill": None, "stroke": "#000"}},
                   {"ids": list(range(100)), "opacity": 50}):
        exact = len(json.dumps(params))
        assert 0.5 * exact <= _approx_size(params) <= 2 * exact
