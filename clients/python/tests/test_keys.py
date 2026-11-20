"""Keyframes and expressions from Python: keys, a formula per property, checks, values at a time, the listing."""
import pytest

from splinx import draw as sx
from splinx.anim import keys
from splinx.client import SplinxError


def test_keys_and_expressions_animate_the_document(tmp_path):
    with sx.doc("keys", 300, 120, out=str(tmp_path)):
        ball = sx.circle(40, 60, 12, fill="#3B5BDB")
        other = sx.rect(200, 20, 20, 20, fill="#E8590C")
        assert keys.key(ball, "x", 0, 0, ease="linear")["keys"] == 1
        keys.key(ball, "x", 2, 200)
        assert keys.value_at(ball, "x", 1) == 100.0
        assert keys.expression(ball, "y", "-20 * abs(sin(pi * t))") == {"set": 1}
        assert keys.value_at(ball, "y", 0.5) == pytest.approx(-20.0)
        keys.expression(other, "y", f"prop({ball.id}, 'x') / 4")
        assert keys.value_at(other, "y", 2) == pytest.approx(50.0)
        tracks = keys.listing(ball)["tracks"]
        assert {t["prop"]: t.get("expr") for t in tracks} == {"x": None, "y": "-20 * abs(sin(pi * t))"}
        c = keys.check("wiggle(2, 5)", ball, "x", t=1)
        assert c["ok"] and abs(c["value"] - 100.0) <= 5.0
        bad = keys.check("value +")
        assert (bad["ok"], bad["line"]) == (False, 1)
        with pytest.raises(SplinxError, match="circle"):
            keys.expression(ball, "x", f"prop({other.id}, 'y')")
        assert any(f["name"] == "loop" for f in keys.language()["functions"])
        assert keys.expression(ball, "y", None) == {"removed": 1}
        assert keys.settings(duration=3)["duration"] == 3
        assert keys.clear(other)["removed"] == 1
