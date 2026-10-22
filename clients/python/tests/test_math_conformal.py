"""Conformal grids: refinement within tolerance, clean cuts at poles and branch cuts, right angles kept where
f′ ≠ 0 and doubled at a critical point, critical points found, moves on the timeline, any drawing bent."""
import numpy as np
import pytest

from splinx import draw as sx
import splinx.math as sm
from splinx.math.conformal import _Frame


def _P():
    return sx.Plot(0, 0, 480, 270, (-2.4, 2.4), (-1.35, 1.35))


def _all_segments(runs):
    return np.concatenate([np.hypot(*np.diff(r, axis=0).T) for v in runs.values() for r in v])


def _at(G, s):
    G.s._now = float(s)


def test_refined_within_tolerance_of_the_true_image():
    P = _P()
    G = sm.ConformalGrid(P, tol=0.25)
    G.to(lambda z: z**2)
    _at(G, 1)
    m, u, _ = G._move_now()
    G.runs()
    s, cid = m._s, m._cid
    same = cid[1:] == cid[:-1]
    mid = 0.5 * (s[1:] + s[:-1])[same]
    F = _Frame(P)
    W = m.at(1.0)[0]
    a, b = F.pt(W[:-1][same]), F.pt(W[1:][same])
    true = F.pt(G.C.z(mid) ** 2)
    inside = (true[:, 0] > 0) & (true[:, 0] < 480) & (true[:, 1] > 0) & (true[:, 1] < 270)
    dev = np.hypot(*(true - 0.5 * (a + b)).T)[inside]
    assert dev.max() < 0.25 * 1.05, dev.max()


def test_lines_through_a_pole_are_cut_not_joined_across():
    P = _P()
    G = sm.ConformalGrid(P, domain=(-3, -3, 3, 3), f=lambda z: 1 / z)
    R = G.runs()
    assert len(R["axes"]) >= 4, "both axes broken at 0 (each image runs off to infinity both ways)"
    assert _all_segments(R).max() < 40, "no straight chord across the window"
    for v in R.values():
        for r in v:
            assert (r[:, 0] >= -1e-6).all() and (r[:, 0] <= 480 + 1e-6).all(), "clipped to the window"


def test_a_branch_cut_is_cut():
    P = _P()
    G = sm.ConformalGrid(P, f=np.sqrt, domain=(-2, -2, 2, 2))
    R = G.runs()
    assert _all_segments(R).max() < 40
    # each vertical line x = c < 0 crosses the cut: its image is two pieces (upper and lower half planes)
    m, _, _ = G._move_now()
    assert m._brk_b[m._cid[:-1] == m._cid[1:]].sum() >= 4


def test_marks_stay_square_and_the_angle_doubles_at_a_critical_point():
    P = _P()
    G = sm.ConformalGrid(P, marks=[0, 0.5 + 0.5j, -0.4 + 0.3j])
    G.to(lambda z: z**2, path=sm.power_path(2))
    for s, n_sq in ((0.0, 3), (0.5, 2), (1.0, 2)):
        _at(G, s)
        sq, arcs = G._mark_shapes()
        assert len(sq) == n_sq and len(arcs) == 3 - n_sq, s
        for p in sq:
            e1, e2 = p[0] - p[1], p[2] - p[1]
            assert abs(e1 @ e2) < 1e-6 * (e1 @ e1), "a right angle"
    for s, deg in ((0.5, 135.0), (1.0, 180.0)):
        _at(G, s)
        _, arcs = G._mark_shapes()
        p, c = arcs[0]
        a = np.degrees(np.arctan2(-(p[-1] - c)[1], (p[-1] - c)[0]) - np.arctan2(-(p[0] - c)[1], (p[0] - c)[0])) % 360
        assert a == pytest.approx(deg, abs=0.5), "the angle at 0 grows to 2 × 90°"


def test_conformality_of_exp_everywhere():
    z0 = np.array([0.3 + 0.2j, -1 + 1j, 2 - 0.7j])
    eps = 1e-6
    for f in (np.exp, np.sin, lambda z: (z - 1) / (z + 2)):
        d1, d2 = f(z0 + eps) - f(z0), f(z0 + 1j * eps) - f(z0)
        assert np.allclose(np.angle(d2 / d1), np.pi / 2, atol=1e-4)
        assert np.allclose(np.abs(d2 / d1), 1, atol=1e-4)
        assert np.allclose(sm.cderiv(f, z0), d1 / eps, rtol=1e-4)


def test_critical_points():
    assert np.allclose(sm.critical_points(lambda z: z**2, (-2, -2, 2, 2)), [0], atol=1e-5)
    assert np.allclose(sm.critical_points(lambda z: z + 1 / z, (-2, -1.5, 2, 1.5)), [-1, 1], atol=1e-6)
    assert np.allclose(sm.critical_points(lambda z: z**3 - 3j * z, (-2, -2, 2, 2)),
                       sorted(np.roots([3, 0, -3j]), key=lambda c: (round(c.real, 6), round(c.imag, 6))), atol=1e-6)
    assert len(sm.critical_points(np.exp, (-2, -2, 2, 2))) == 0


def test_moves_on_the_timeline_and_compose():
    P = _P()
    G = sm.ConformalGrid(P)
    seq = sx.Sequence()
    seq.add(G)
    seq.play(G.to(lambda z: z**2), duration=1)
    seq.play(sm.ApplyConformal(G, lambda w: w + 1), duration=1)
    seq.play(G.reset(), duration=1)
    z = np.array([0.3 + 0.7j])
    seq._update_values(1.0)
    assert np.allclose(G.map_now()(z), z**2)
    seq._update_values(2.0)
    assert np.allclose(G.map_now()(z), z**2 + 1)
    seq._update_values(1.5)
    u = sx.ease("smooth")(0.5)
    assert np.allclose(G.map_now()(z), z**2 + u)
    seq._update_values(3.0)
    assert np.allclose(G.map_now()(z), z)


def test_a_frame_is_a_handful_of_paths():
    P = _P()
    G = sm.ConformalGrid(P, f=lambda z: z**2, marks=[0, 1 + 1j])
    items = sx.capture(G).items
    assert len(items) <= 9


def test_any_drawing_bent_onto_its_image():
    P = _P()
    th = np.linspace(0, 2 * np.pi, 80)
    circ = np.c_[P.X(0.5 + 0.6 * np.cos(th)), P.Y(0.6 * np.sin(th))]

    def ring():
        sx.poly(circ[:-1], False, stroke="#1EAAF3", width=1.2, fill=None)
    a = sm.ApplyConformal(ring, lambda z: z**2, P)
    pts = np.concatenate([sg[:, 3] for it in a._items(1.0) for sg, _ in it.subs])  # segment ends
    F = _Frame(P)
    w = (pts[:, 0] - F.ox) / F.kx + 1j * (pts[:, 1] - F.oy) / F.ky
    r = np.abs(np.sqrt(w) - 0.5)
    r2 = np.abs(-np.sqrt(w) - 0.5)
    assert np.minimum(abs(r - 0.6), abs(r2 - 0.6)).max() < 6e-4, "every point on the image of the (80-gon) circle"


def test_lines_data_are_the_drawn_lines_in_data_units():
    P = _P()
    G = sm.ConformalGrid(P, f=lambda z: z**2, domain=(-1, -1, 1, 1), step=0.5, minor=1)
    lines = G.lines_data()
    pts = np.concatenate(lines)
    src = np.sqrt(pts)  # z² is 2-to-1: one root lies on the source grid
    on = lambda w: np.minimum(np.abs(w.real * 2 - np.round(w.real * 2)), np.abs(w.imag * 2 - np.round(w.imag * 2)))
    assert np.minimum(on(src), on(-src)).max() < 1e-6, "every point the image of a grid point"
    assert sum(len(l) for l in G.lines_data("axes")) > 0 and set(G.style()) == {"x", "x_minor", "y", "y_minor", "axes"}
    assert len(G.lines_data("x")) == 4, "x = ±0.5, ±1 (the axis x = 0 is its own class)"
