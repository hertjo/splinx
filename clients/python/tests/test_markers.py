"""Markers from Python: set, move, list, remove; words of the narration as markers that expressions read."""
import pytest

from splinx import draw as sx
from splinx.anim import keys, markers


def test_markers_drive_expressions_and_follow_the_narration(tmp_path):
    with sx.doc("markers", 120, 80, out=str(tmp_path)):
        ball = sx.circle(60, 20, 6, fill="#3B5BDB", stroke=None)
        assert markers.set("drop", 1.0) == [{"t": 1.0, "name": "drop"}]
        keys.expression(ball, "y", "linear(since('drop'), 0, 1, 0, 40)")
        assert keys.value_at(ball, "y", 1.5) == pytest.approx(20.0)
        markers.set("drop", 2.0)
        assert keys.value_at(ball, "y", 1.5) == pytest.approx(0.0)
        s = sx.session()
        s.ex("narration.add", text="First the agent, then the tool.")
        line = s.ex("narration.list")["lines"][0]["id"]
        assert markers.from_narration({line: 3.0}) == {"words": 6, "lines": 1}
        keys.expression(ball, "x", "marker('tool')")
        at = keys.value_at(ball, "x", 0)
        markers.from_narration({line: 6.0})                      # re-voiced at half the speed
        assert keys.value_at(ball, "x", 0) == pytest.approx(2 * at)
        assert [m["name"] for m in markers.listing()] == ["drop"]
        assert len(markers.listing(words=True)) == 7
        assert markers.remove(words=True) == 6 and markers.remove("drop") == 1
