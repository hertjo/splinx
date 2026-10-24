"""More shapes: polygons, stars, ellipses, arcs, sectors, rings, arrows with options, angle marks."""
import numpy as np
import pytest

from splinx import draw as sx
from splinx.morph import _lengths, capture


def one(fn):
    items = capture(fn).items
    return items


def bbox(items):
    b = np.array([it.bbox() for it in items])
    return np.round([b[:, 0].min(), b[:, 1].min(), b[:, 2].max(), b[:, 3].max()], 2)


def test_regular_polygons_and_stars():
    hexagon, = one(lambda: sx.polygon(0, 0, 10, 6, fill="#000000"))
    assert len(hexagon.subs[0][0]) == 6 and hexagon.subs[0][1]
    assert np.allclose(hexagon.subs[0][0][0, 0], [0, -10]), "a corner straight up"
    s, = one(lambda: sx.star(0, 0, 10, 5, inner=0.5))
    P = s.subs[0][0][:, 0]
    r = np.hypot(P[:, 0], P[:, 1])
    assert len(P) == 10 and np.allclose(r[::2], 10, atol=0.01) and np.allclose(r[1::2], 5, atol=0.01)


def test_ellipses_arcs_sectors_and_rings():
    e, = one(lambda: sx.ellipse(50, 50, 20, 10))
    assert list(bbox([e])) == [30, 40, 70, 60]
    a, = one(lambda: sx.arc(0, 0, 10, 0, 90))
    assert a.look["fill"] is None and not a.subs[0][1]
    assert np.allclose(a.subs[0][0][0, 0], [10, 0]) and np.allclose(a.subs[0][0][-1, 3], [0, -10]), "anticlockwise, y down"
    assert _lengths(a.subs[0][0]).sum() == pytest.approx(np.pi * 5, rel=5e-3)
    sl, = one(lambda: sx.sector(0, 0, 10, 0, 90, fill="#000000"))
    assert list(bbox([sl])) == [0, -10, 10, 0]
    ring_slice, = one(lambda: sx.sector(0, 0, 10, 0, 180, inner=5, fill="#000000"))
    assert list(bbox([ring_slice])) == [-10, -10, 10, 0]
    ring, = one(lambda: sx.annulus(0, 0, 10, 4, fill="#000000"))
    assert len(ring.subs) == 2


def test_arrows_with_two_heads_bends_and_tips():
    plain = one(lambda: sx.arrow((0, 0), (100, 0)))
    both = one(lambda: sx.arrow((0, 0), (100, 0), both=True))
    assert sum(len(it.subs) for it in both) == sum(len(it.subs) for it in plain) + 1
    bent = one(lambda: sx.arrow((0, 0), (100, 0), bend=60))
    x0, y0, x1, y1 = bbox(bent)
    assert y0 < -10 and y1 <= 5, "bulges to the left of travel: up the page"
    shaft = [it for it in bent if it.look["fill"] is None][0]
    assert _lengths(shaft.subs[0][0]).sum() > 100
    for tip in ("stealth", "dot", "bar"):
        assert one(lambda: sx.arrow((0, 0), (50, 0), tip=tip))
    with pytest.raises(ValueError, match="tip"):
        one(lambda: sx.arrow((0, 0), (50, 0), tip="feather"))


def test_angle_marks():
    arc, = one(lambda: sx.angle((0, 0), (10, 0), (10, -10), r=8))
    assert _lengths(arc.subs[0][0]).sum() == pytest.approx(2 * np.pi * 8 / 8, rel=5e-3), "45°"
    sq, = one(lambda: sx.angle((0, 0), (10, 0), (0, -10), r=8))
    assert len(sq.subs[0][0]) == 2, "a right angle: two straight sides of a square"
    assert list(bbox([sq])) == pytest.approx([0, -5.66, 5.66, 0], abs=0.01)


def test_line_polyline_and_dot_are_thin_paths():
    a, = one(lambda: sx.line(10, 20, 30, 40, stroke="#1EAAF3", width=2, opacity=50))
    b, = one(lambda: sx.line((10, 20), (30, 40), color="#1EAAF3", width=2, opacity=50))
    assert list(bbox([a])) == list(bbox([b])) == [10, 20, 30, 40]
    assert a.look["stroke"] == b.look["stroke"] == "#1EAAF3" and a.look["fill"] is None
    p, = one(lambda: sx.polyline([(0, 0), (10, 0), (10, 10)], col="#ECE9FF"))
    assert not p.subs[0][1] and p.look["stroke"] == "#ECE9FF", "open, stroked"
    d, = one(lambda: sx.dot(5, 5, 2, color="#9C9AE8"))
    assert list(bbox([d])) == [3, 3, 7, 7]
