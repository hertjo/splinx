"""Connectors and auto-layout from Python (sx.connect, sx.layout) against a headless engine."""
import pytest

from splinx import Session
from splinx import draw as sx


@pytest.fixture
def fresh(tmp_path):
    sx.use(Session())
    sx.OUT = str(tmp_path)
    yield tmp_path
    sx.session().close()
    sx._S = None


def test_connected_boxes_lay_out_in_layers_and_their_connectors_follow(fresh):
    def draw():
        a, b, c = (sx.rect(x, y, 80, 40) for x, y in [(200, 150), (10, 10), (150, 10)])
        ab = sx.connect(a, b, label="calls")
        sx.connect(a, c, route="elbow")
        assert ab.result["label"] is not None
        sx.layout(direction="down", gap=30, layer_gap=50).result
        s = sx.session()
        ids = {o["id"]: o for o in s.call("document.inspect")["layers"][0]["children"]}
        top, l, r = (ids[h.id]["bounds"] for h in (a, b, c))
        left, right = sorted([l, r], key=lambda q: q["x"])
        # a on top, b and c side by side under it, 50 pt down, 30 apart
        assert left["y"] == pytest.approx(top["y"] + top["height"] + 50)
        assert right["y"] == pytest.approx(left["y"])
        assert right["x"] - (left["x"] + left["width"]) == pytest.approx(30)
        cs = s.ex("connector.list")
        assert [(x["from"], x["to"]) for x in cs] == [(a.id, b.id), (a.id, c.id)]
        assert cs[1]["route"] == "elbow" and cs[0]["labelAt"] == 0.5

    sx.single("diagram", 400, 300, draw)
    assert (fresh / "diagram.pdf").read_bytes().startswith(b"%PDF")


def test_connect_needs_objects(fresh):
    with pytest.raises(Exception):
        sx.connect("a", "b")
