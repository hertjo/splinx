"""Parenting from Python: nulls, chains, bounds at a time, refusals."""
import pytest

from splinx import draw as sx
from splinx.anim import keys, rig
from splinx.client import SplinxError


def test_parents_and_nulls(tmp_path):
    with sx.doc("rig", 200, 200, out=str(tmp_path)):
        planet = sx.circle(160, 100, 5, fill="#3B5BDB")
        pivot = rig.null(100, 100, name="Pivot", children=[planet])
        keys.expression(pivot, "rotation", "90 * t")
        c = rig.bounds_at(planet, 1)["center"]
        assert c == pytest.approx([100, 40])
        with pytest.raises(SplinxError, match="circle"):
            rig.parent(pivot, planet)
        assert rig.parent(planet, None) == {"cleared": 1}
        assert rig.bounds_at(planet, 1)["center"] == pytest.approx([160, 100])


def test_follow_live(tmp_path):
    from splinx.anim import keys, rig
    with sx.doc("follow", 300, 200, out=str(tmp_path)):
        dot = sx.circle(40, 100, 5, fill="#3B5BDB")
        route = sx.poly([(20, 150), (220, 150)], stroke="#999999")
        assert rig.follow(dot, route, 0, 2)["live"]
        c = rig.bounds_at(dot, 1)["center"]
        assert abs(c[0] - 120) < 1e-6 and abs(c[1] - 150) < 1e-6
        keys.expression(dot, "along", "25")
        assert abs(rig.bounds_at(dot, 1)["center"][0] - 70) < 1e-6
        assert rig.unfollow(dot)["stopped"] == 1
