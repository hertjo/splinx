"""Keyframe velocity: typed speeds per key side and auto-Bézier keys."""
from splinx import draw as sx
from splinx.anim import keys


def test_velocity_and_auto_bezier(tmp_path):
    with sx.doc("speed", 300, 200, out=str(tmp_path)):
        box = sx.rect(20, 20, 20, 20, fill="#3B5BDB", stroke=None)
        for t, v in [(0, 0), (1, 90), (3, 150)]:
            keys.key(box, "rotation", t, v, ease="smooth")
        k = keys.velocity(box, "rotation", 1)[0]
        assert k["in"]["speed"] == 0 and k["out"]["speed"] == 0
        k = keys.velocity(box, "rotation", 1, speed_out=50, continuous=True)[0]
        assert k["in"]["speed"] == 50 and k["out"]["speed"] == 50
        assert keys.auto_bezier(box)["changed"] == 1
        assert keys.velocity(box, "rotation", 1)[0]["out"]["speed"] == 50   # (150 − 0) / 3
