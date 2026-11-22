"""Live puppet pins: pins on an outline bend it, keyed over time."""
from splinx import draw as sx
from splinx.anim import keys


def test_puppet(tmp_path):
    with sx.doc("puppet", 400, 200, out=str(tmp_path)):
        bar = sx.rect(50, 90, 300, 20, fill="#3B5BDB", stroke=None)
        out = keys.puppet(bar, pins=[(60, 100), (340, 100)])
        assert len(out[0]["pins"]) == 2
        keys.puppet(bar, pin=1, to=(340, 100), t=0)
        out = keys.puppet(bar, pin=1, to=(330, 40), t=1)
        assert out[0]["pins"][1]["keyed"]
        assert abs(keys.value_at(bar, "effect:distort.puppet:/pins/1/dy", 1) + 60) < 1e-6
        assert keys.puppet(bar, remove=True) == []
