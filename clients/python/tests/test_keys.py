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


def test_easy_ease_and_rove(tmp_path):
    with sx.doc("graph", 300, 200, out=str(tmp_path)):
        dot = sx.circle(10, 10, 4, fill="#3B5BDB")
        for t, x, y in [(0, 0, 0), (1, 30, 40), (2, 60, 40), (3, 60, 100)]:
            keys.key(dot, "x", t, x, ease="linear")
            keys.key(dot, "y", t, y, ease="linear")
        keys.motion_path(dot, mode="corner")              # straight pieces of 50, 30 and 60 pt
        assert keys.rove(dot)["retimed"] == 2
        times = [k["t"] for k in keys.listing(dot)["tracks"][0]["keys"]]
        assert abs(times[1] - 3 * 50 / 140) < 1e-9
        assert keys.easy_ease(dot, "x")["changed"] == 6
        assert keys.listing(dot)["tracks"][0]["keys"][1]["ease"] == "smooth"


def test_text_keys(tmp_path):
    with sx.doc("counter", 200, 80, out=str(tmp_path)):
        label = sx.session().ex("text.create", x=20, y=40, text="0", size=24)["id"]
        for k in range(4):
            keys.key(label, "text", k * 0.5, str(k * 10))
        assert keys.value_at(label, "text", 1.2) == "20"


def test_a_colour_expression_turns_the_fill_on_a_marker(tmp_path):
    from splinx.anim import markers
    with sx.doc("colour-expr", 120, 80, out=str(tmp_path)):
        card = sx.rect(20, 20, 40, 30, fill="#3B5BDB", stroke=None)
        markers.set("wrap", 1.0)
        keys.expression(card, "fill", "mix(value, '#E8590C', easeExpoOut(since('wrap'), 0, 0.5, 0, 1))")
        assert keys.value_at(card, "fill", 0.5) == "#3b5bdb"
        assert keys.value_at(card, "fill", 2.0) == "#e8590c"
        keys.key(card, "x", 0, 0, ease="expoIn")
        keys.key(card, "x", 1, 1023)
        assert keys.value_at(card, "x", 0.5) == pytest.approx(31.0)
