"""Repeaters from Python: making them, their options, and keys and expressions on their numbers."""
from splinx import draw as sx
from splinx.anim import repeaters


def _value(rep, name, t):
    return sx.session().ex("anim.valueAt", id=rep, prop="repeat:" + name, t=t)


def test_repeaters(tmp_path):
    with sx.doc("repeaters", 300, 200, out=str(tmp_path)):
        dot = sx.circle(100, 50, 9, fill="#3B5BDB")
        ring = repeaters.radial(dot, 8, radius=50)
        repeaters.options(ring, end_opacity=15)
        repeaters.expression(ring, "offset", "floor(t * 8)")
        assert _value(ring, "offset", 0.3) == 2.0
        assert _value(ring, "endOpacity", 0) == 15.0
        sq = sx.rect(20, 150, 10, 10, fill="#E8590C")
        trail = repeaters.step(sq, copies=4, dx=30, rotate=20, scale=0.9)
        repeaters.key(trail, "copies", 0, 0, ease="linear")
        repeaters.key(trail, "copies", 1, 4)
        assert abs(_value(trail, "copies", 0.5) - 2.0) < 1e-9
        repeaters.options(trail, start_opacity=100, end_opacity=30, reverse_overlap=True)
