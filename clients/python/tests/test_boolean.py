"""Boolean operations through the engine's Pathfinder."""
import numpy as np
import pytest

from splinx import draw as sx
from splinx.morph import capture


def box(fn):
    return np.round(capture(fn).bbox(), 1)


A = lambda: sx.rect(0, 0, 40, 40)  # noqa: E731
B = lambda: sx.rect(20, 20, 40, 40)  # noqa: E731


def test_union_intersection_difference_exclusion():
    assert list(box(sx.union(A, B))) == [0, 0, 60, 60]
    assert list(box(sx.intersection(A, B))) == [20, 20, 40, 40]
    diff = capture(sx.difference(A, B, fill="#ff0000")).items
    assert diff[0].look["fill"] == "#ff0000" and list(np.round(diff[0].bbox(), 1)) == [0, 0, 40, 40]
    assert len(diff[0].subs[0][0]) >= 5, "an L shape: the corner cut out"
    ex = capture(sx.exclusion(A, B)).items
    assert sum(len(it.subs) for it in ex) == 2, "two pieces"
    circle = lambda: sx.circle(0, 0, 10)  # noqa: E731
    half = sx.intersection(circle, lambda: sx.rect(-20, -20, 40, 20))
    x0, y0, x1, y1 = box(half)
    assert (x0, y0, x1, y1) == pytest.approx((-10, -10, 10, 0), abs=0.2), "curves are kept exact"
    with pytest.raises(ValueError):
        sx.union(A)()
