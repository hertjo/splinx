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


def test_nothing_in_common_is_an_empty_drawing():
    far = lambda: sx.rect(100, 100, 10, 10)  # noqa: E731
    assert capture(sx.intersection(A, far)).items == []
    assert capture(sx.difference(A, lambda: sx.rect(-10, -10, 80, 80))).items == []


def test_results_take_the_first_look_nest_follow_values_and_morph():
    from splinx.transitions import Sequence, Transform
    a = lambda: sx.circle(0, 0, 20, fill="#1EAAF3", stroke="#ECE9FF", width=2, opacity=80)  # noqa: E731
    b = lambda: sx.circle(20, 0, 20, fill="#6B67EE", stroke=None)  # noqa: E731
    lens = sx.Intersection(a, b)
    it, = capture(lens).items
    assert (it.look["fill"], it.look["stroke"], it.look["width"], it.look["opacity"]) == ("#1EAAF3", "#ECE9FF", 2, 80)
    assert isinstance(lens, sx.Boolean) and sx.Union is sx.union and sx.Exclusion is sx.exclusion
    moon = sx.difference(sx.union(a, b), lens, fill="#C9C6FF")
    assert capture(moon).items[0].look["fill"] == "#C9C6FF"
    assert box(moon)[0] == pytest.approx(-20, abs=0.2) and box(moon)[2] == pytest.approx(40, abs=0.2)
    assert sum(len(i.subs) for i in capture(moon).items) == 2, "the two outer crescents"
    x = sx.Value(40.0)
    moving = sx.intersection(a, lambda: sx.circle(x(), 0, 20))
    q = Sequence().add(moving).play(x.to(0), duration=1, ease="linear")
    w = [capture(lambda: q.at(t)).bbox() for t in (0.0, 0.5, 0.999)]
    assert w[0] == (0.0, 0.0, 0.0, 0.0), "apart: nothing in common"
    assert 15 < w[1][2] - w[1][0] < 25 and w[2][2] - w[2][0] == pytest.approx(40, abs=0.5), "the lens grows"
    u = sx.union(a, b)
    t = Sequence().add(u).play(Transform(u, lens), duration=1)
    assert capture(lambda: t.at(0.5)).items, "one result morphs into another"
