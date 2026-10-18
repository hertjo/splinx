"""Number lines, polar grids and implicit curves."""
import numpy as np
import pytest

from splinx import draw as sx
from splinx.axes import contour_lines
from splinx.morph import capture


def test_number_line_maps_numbers_to_points_and_back():
    L = sx.NumberLine(10, 50, 200, (-2, 2), step=1, numbers=False)
    assert np.allclose(L.n2p(0), [110, 50]) and np.allclose(L.n2p([-2, 2]), [[10, 50], [210, 50]])
    assert L.p2n((160, 70)) == pytest.approx(1)
    assert L.values() == [-2, -1, 0, 1, 2]
    items = capture(L).items
    ticks = [it for it in items if len(it.subs) == 5]
    assert ticks, "five ticks"
    V = sx.NumberLine(10, 250, 200, (0, 4), vertical=True, numbers=False)
    assert np.allclose(V.n2p(4), [10, 50]), "upwards"
    assert sx.NumberLine(0, 0, 100, (0, 1), step=0.25).values() == [0, 0.25, 0.5, 0.75, 1]


def test_contours_join_into_curves():
    xs = ys = np.linspace(-2, 2, 81)
    X, Y = np.meshgrid(xs, ys)
    lines = contour_lines(X ** 2 + Y ** 2 - 1, xs, ys)
    assert len(lines) == 1, "the unit circle is one curve"
    r = np.hypot(lines[0][:, 0], lines[0][:, 1])
    assert np.allclose(r, 1, atol=0.01) and np.allclose(lines[0][0], lines[0][-1]), "closed"
    two = contour_lines(X * Y - 0.25, xs, ys)
    assert len(two) == 2, "a hyperbola's two branches"
    assert contour_lines(X * 0 + 1, xs, ys) == []


def test_plot_polar_and_implicit_draw():
    P = sx.Plot(0, 0, 200, 200, (-2, 2), (-2, 2))
    grid, = capture(lambda: P.polar(rings=3, spokes=8)).items
    assert len(grid.subs) == 11
    curve, = capture(lambda: P.implicit(lambda x, y: x ** 2 + y ** 2 - 1, n=60)).items
    x0, y0, x1, y1 = curve.bbox()
    assert (x0, y0, x1, y1) == pytest.approx((50, 50, 150, 150), abs=1.5)
    labels = capture(lambda: P.polar(rings=2, spokes=4, labels="pi")).items
    assert len(labels) > 1
