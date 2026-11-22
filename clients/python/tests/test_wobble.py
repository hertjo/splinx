"""Wobbling outlines: a roughen or zig zag whose phase runs with time."""
from splinx import draw as sx
from splinx.anim import keys


def test_wobble(tmp_path):
    with sx.doc("wobble", 200, 120, out=str(tmp_path)):
        blob = sx.circle(60, 60, 30, fill="#3B5BDB", stroke=None)
        line = sx.line(110, 60, 190, 60, stroke="#E8590C", width=3)
        assert keys.wobble(blob, speed=3)[0]["effect"] == "distort.roughen"
        assert keys.wobble(line, kind="zigZag", speed=-1, size=6, ridges=8)[0]["speed"] == -1
        assert keys.value_at(blob, "effect:distort.roughen:/phase", 2) == 6
        assert keys.wobble(blob, remove=True) == []
