"""Anchor points: a bar anchored at its bottom grows from its baseline."""
from splinx import draw as sx
from splinx.anim import keys, rig


def test_a_bar_grows_from_its_baseline(tmp_path):
    with sx.doc("bars", 200, 200, out=str(tmp_path)):
        bar = sx.rect(90, 40, 20, 120, fill="#3B5BDB", stroke=None)
        assert rig.anchor(bar, at="bottom")["anchor"] == [0.0, 60.0]
        keys.key(bar, "scaleY", 0, 0.25)
        keys.key(bar, "scaleY", 1, 1.0)
        b = rig.bounds_at(bar, 0)
        assert abs(b["y"] + b["height"] - 160) < 1e-6 and abs(b["height"] - 30) < 1e-6, b
        rig.anchor(bar, remove=True, keep=False)
        assert abs(rig.bounds_at(bar, 0)["y"] - 85) < 1e-6


def test_moving_the_anchor_keeps_a_turned_bar_still(tmp_path):
    with sx.doc("turned", 200, 200, out=str(tmp_path)):
        bar = sx.rect(90, 40, 20, 120, fill="#3B5BDB", stroke=None)
        keys.key(bar, "rotation", 1, 30)
        before = rig.bounds_at(bar, 1)
        rig.anchor(bar, at="bottom", t=1)
        after = rig.bounds_at(bar, 1)
        assert all(abs(before[k] - after[k]) < 1e-6 for k in ("x", "y", "width", "height")), (before, after)
