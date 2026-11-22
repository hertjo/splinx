"""Motion paths: position keys moving together are points on a curve, auto by default, corners and handles."""
from splinx import draw as sx
from splinx.anim import keys


def test_motion_path_auto_corner_and_handles(tmp_path):
    with sx.doc("path", 300, 200, out=str(tmp_path)):
        dot = sx.circle(20, 20, 6, fill="#3B5BDB", stroke=None)
        for t, x, y in [(0, 0, 0), (1, 100, 0), (2, 100, 100)]:
            keys.key(dot, "x", t, x, ease="linear")
            keys.key(dot, "y", t, y, ease="linear")
        path = keys.motion_path(dot)[0]
        assert [k["auto"] for k in path["keys"]] == [True, True, True]
        assert keys.value_at(dot, "y", 0.75) < -1
        keys.motion_path(dot, mode="corner")
        assert abs(keys.value_at(dot, "y", 0.75)) < 1e-9
        k = keys.motion_path(dot, t=1, tangent_out=(0, 40))[0]["keys"][1]
        assert k["out"] == [0, 40] and not k["auto"]
