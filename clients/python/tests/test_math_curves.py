"""splinx.math.curves: Frenet frames, curvature and torsion, osculating circles, evolutes, involutes, geodesics."""
import numpy as np
import pytest

from splinx import Session
from splinx import draw as sx
import splinx.math as sm


@pytest.mark.parametrize("a, b", [(2.0, 0.5), (1.0, 1.0), (0.5, -0.8)])
def test_a_helix_has_constant_curvature_and_torsion(a, b):
    C = sm.SpaceCurve(lambda t: (a * np.cos(t), a * np.sin(t), b * t))
    for t in (0.3, 1.7, 4.0):
        assert C.curvature(t) == pytest.approx(a / (a * a + b * b), rel=1e-5)
        assert C.torsion(t) == pytest.approx(b / (a * a + b * b), rel=1e-4)
        r, T, N, B = C.frame(t)
        M = np.array([T, N, B])
        np.testing.assert_allclose(M @ M.T, np.eye(3), atol=1e-6)
        assert np.linalg.det(M) == pytest.approx(1.0, abs=1e-6), "right-handed"
        np.testing.assert_allclose(N, [-np.cos(t), -np.sin(t), 0], atol=1e-6), "N points at the axis"


def test_a_straight_line_has_no_normal():
    C = sm.SpaceCurve(lambda t: (t, 2 * t, -t))
    r, T, N, B = C.frame(0.5)
    assert C.curvature(0.5) == pytest.approx(0, abs=1e-6) and not N.any() and not B.any()
    np.testing.assert_allclose(T, np.array([1, 2, -1]) / np.sqrt(6))


def test_osculating_circles_and_the_evolute_of_an_ellipse():
    c, r = sm.osculating_circle(lambda t: (3 * np.cos(t), 3 * np.sin(t)), 1.1)
    np.testing.assert_allclose(c, [0, 0], atol=1e-5)
    assert r == pytest.approx(3, rel=1e-5)
    a, b = 2.6, 1.5
    f = lambda t: (a * np.cos(t), b * np.sin(t))  # noqa: E731
    ts = np.linspace(0.1, 6.2, 40)
    E = sm.evolute(f, ts)
    c2 = a * a - b * b  # the evolute is the astroid-like curve (ax)^(2/3) + (by)^(2/3) = (a² − b²)^(2/3)
    np.testing.assert_allclose(np.abs(a * E[:, 0]) ** (2 / 3) + np.abs(b * E[:, 1]) ** (2 / 3), c2 ** (2 / 3), rtol=1e-4)
    assert sm.osculating_circle(lambda t: (t, 0.0 * t), 0.3)[1] == float("inf")


def test_the_involute_of_a_circle():
    ts = np.linspace(0, 3, 7)
    I = sm.involute(lambda t: (np.cos(t), np.sin(t)), ts, 0.0)
    np.testing.assert_allclose(I, np.c_[np.cos(ts) + ts * np.sin(ts), np.sin(ts) - ts * np.cos(ts)], atol=1e-4)


def test_geodesics_on_a_sphere_are_great_circles_and_on_a_torus_the_equator_is_one():
    sphere = lambda u, v: (np.cos(u) * np.cos(v), np.sin(u) * np.cos(v), np.sin(v))  # noqa: E731
    uv, xyz = sm.geodesic(sphere, (0.3, -0.4), (0.7, 1.0), length=5.0, steps=500)
    n = np.cross(xyz[0], xyz[60])
    n /= np.linalg.norm(n)
    assert np.abs(xyz @ n).max() < 1e-6, "in a plane through the centre"
    assert np.sum(np.linalg.norm(np.diff(xyz, axis=0), axis=1)) == pytest.approx(5.0, rel=1e-3), "unit speed"
    torus = lambda u, v: ((2 + 0.8 * np.cos(v)) * np.cos(u), (2 + 0.8 * np.cos(v)) * np.sin(u), 0.8 * np.sin(v))  # noqa: E731
    uv, xyz = sm.geodesic(torus, (0.0, 0.0), (1.0, 0.0), length=6.0, steps=300)
    assert np.abs(uv[:, 1]).max() < 1e-9, "the outer equator is a geodesic"


def test_the_frame_draws_in_a_scene(tmp_path):
    sx.use(Session())
    sx.OUT = str(tmp_path)
    try:
        def fig():
            S = sx.Scene3D(200, 150, box=((-3, 3),) * 3, res=0.25)
            sm.frenet_arrows(S, sm.SpaceCurve(lambda t: (2 * np.cos(t), 2 * np.sin(t), 0.4 * t)), 0.5)
        sx.single("frame", 200, 150, fig)
    finally:
        sx.session().close()
        sx._S = None


def test_many_different_latex_labels_print_a_hint_once(capsys, monkeypatch):
    from splinx import tex
    monkeypatch.setattr(tex, "_COMPILES", [tex.HINT_AFTER - 2, False])
    for i in range(4):
        tex._note_compile(f"$x = {i}$")
    err = capsys.readouterr().err
    assert err.count("sx.decimal") == 1, err
