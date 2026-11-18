"""Tangent constructions through the engine: Apollonius circles, common tangents, crossings and trimming."""
import math

import pytest

from splinx import draw as sx


def disc(x, y, r):
    return lambda: sx.circle(x, y, r)


def test_three_discs_have_eight_touching_circles_and_two_and_a_radius_their_own():
    found = sx.tangent_circles(disc(0, 0, 10), disc(40, 0, 10), disc(0, 30, 10))
    assert len(found) == 8
    # The circumcentre (20, 15) is 25 from each centre: radius 15 outside all three, 35 holding all three.
    assert any(math.hypot(x - 20, y - 15) < 0.05 and abs(r - 15) < 0.05 for x, y, r in found)
    assert any(math.hypot(x - 20, y - 15) < 0.05 and abs(r - 35) < 0.05 for x, y, r in found)
    two = sx.tangent_circles(disc(0, 0, 10), disc(30, 0, 10), radius=20)
    assert two and all(abs(r - 20) < 1e-9 for *_, r in two)
    assert sx.tangent_circles(disc(0, 0, 10), disc(300, 0, 10), radius=5) == []
    with pytest.raises(ValueError):
        sx.tangent_circles(disc(0, 0, 10), disc(30, 0, 10))


def test_common_tangents_are_outer_then_inner_and_touch_both_discs():
    lines = sx.common_tangents(disc(0, 0, 20), disc(200, 0, 40))
    assert [t.kind for t in lines] == ["external", "external", "internal", "internal"]
    for t in lines:
        assert abs(math.hypot(*t.start) - 20) < 0.02 and abs(math.hypot(t.end[0] - 200, t.end[1]) - 40) < 0.05
    assert len(sx.common_tangents(disc(0, 0, 20), disc(200, 0, 40), kind="internal")) == 2
    with pytest.raises(ValueError):
        sx.common_tangents(disc(0, 0, 1), disc(5, 0, 1), kind="both")


def test_crossings_and_trim():
    bow = lambda: sx.poly([(0, 0), (100, 100), (100, 0), (0, 100)])  # noqa: E731
    assert sx.crossings(bow) == [(50.0, 50.0)]
    assert sx.crossings(bow, self_crossings=False) == []
    across = lambda: sx.line(0, 50, 300, 50)  # noqa: E731
    up = lambda: sx.line(150, 0, 150, 100)  # noqa: E731
    left = sx.trim_at_crossings(across, up, at=(220, 50))
    assert len(left) == 2, "the line across lost its right end; the upright is untouched"
