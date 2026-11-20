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
