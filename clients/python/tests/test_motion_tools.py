"""Wiggler, smoother and motion sketch."""
import math

from splinx import draw as sx
from splinx.anim import keys


def test_wiggle_smooth_and_sketch(tmp_path):
    with sx.doc("tools", 300, 200, out=str(tmp_path)):
        a = sx.rect(0, 90, 20, 20, fill="#3B5BDB", stroke=None)
        keys.key(a, "x", 0, 0, ease="linear")
        keys.key(a, "x", 2, 200)
        assert keys.wiggle(a, "position", frequency=4, amount=8, seed=1)[0]["added"] == 7
        r = keys.smooth(a, "position", tolerance=20)[0]
        assert r["before"] == 9 and r["after"] < 9
        b = sx.rect(0, 0, 10, 10, fill="#E8590C", stroke=None)
        pts = [(k / 20, 50 + 100 * math.cos(math.pi * k / 40), 100 - 60 * math.sin(math.pi * k / 40)) for k in range(41)]
        r = keys.sketch(b, pts, tolerance=1)
        assert r["from"] == 0 and r["to"] == 2 and r["keys"] <= 6
