"""The work area: set, read back and cleared through keys.settings."""
from splinx import draw as sx
from splinx.anim import keys


def test_the_work_area_is_set_and_cleared(tmp_path):
    with sx.doc("work", 200, 200, out=str(tmp_path)):
        dot = sx.circle(40, 100, 10, fill="#3B5BDB", stroke=None)
        keys.key(dot, "x", 0, 0)
        keys.key(dot, "x", 4, 100)
        assert keys.settings(work_area=(1, 2.5))["workArea"] == [1.0, 2.5]
        assert keys.settings()["workArea"] == [1.0, 2.5]
        assert keys.settings(work_area=False).get("workArea") is None
