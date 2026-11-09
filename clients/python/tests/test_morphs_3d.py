"""Hinge unfolding, shape-to-shape mesh morphs, lifting a drawing into 3D and dissolves."""
import numpy as np
import pytest

from splinx import draw as sx
import splinx.math as sm

CUBE_V = np.array([[x, y, z] for x in (0, 1) for y in (0, 1) for z in (0, 1)], float)
CUBE_F = np.array([[0, 1, 3], [0, 3, 2], [4, 6, 7], [4, 7, 5], [0, 4, 5], [0, 5, 1], [2, 3, 7], [2, 7, 6],
                   [0, 2, 6], [0, 6, 4], [1, 5, 7], [1, 7, 3]])


@pytest.mark.parametrize("name", ["cube", "icosahedron", "dodecahedron"])
def test_a_polyhedron_unfolds_flat_rigidly_and_stays_attached(name):
    if name == "cube":
        V, F = CUBE_V, CUBE_F
    else:
        V, polys = sm.PLATONIC[name]
        V = np.asarray(V, float)
        F = np.array([[p[0], p[i], p[i + 1]] for p in polys for i in range(1, len(p) - 1)])
    U = sm.unfold(V, F)
    assert np.allclose(U.at(0.0).reshape(-1, 3, 3), V[F]), "t = 0: as given"
    P = U.at(1.0).reshape(-1, 3, 3)
    r = P[U.root]
    n = np.cross(r[1] - r[0], r[2] - r[0])
    n /= np.linalg.norm(n)
    assert np.abs((P.reshape(-1, 3) - r[0]) @ n).max() < 1e-9, "flat in the root face's plane"
    edges = lambda Q: np.linalg.norm(Q[:, [1, 2, 0]] - Q, axis=2)  # noqa: E731
    assert np.abs(edges(P) - edges(V[F])).max() < 1e-9, "each face rigid"
    for f in range(len(F)):
        if U.hinges[f, 0] >= 0:
            p = U.parent[f]
            for v in U.hinges[f]:
                assert np.allclose(P[f][list(F[f]).index(v)], P[p][list(F[p]).index(v)]), "hinges stay attached"
    mid = U.at(0.5).reshape(-1, 3, 3)
    assert np.abs(edges(mid) - edges(V[F])).max() < 1e-9, "rigid on the way too"
    assert U.flat().shape == (3 * len(F), 2)


def test_the_wave_turns_hinges_in_order():
    V, polys = sm.PLATONIC["icosahedron"]
    U = sm.unfold(np.asarray(V, float), np.asarray(polys), wave=0.8)
    s = U.amounts(0.3)
    assert s[U.depth == 1].mean() > s[U.depth == U.depth.max()].mean()
    assert np.allclose(sm.unfold(np.asarray(V, float), np.asarray(polys), wave=0).amounts(0.3), 0.3)
    assert np.allclose(U.amounts(1.0), 1.0) and np.allclose(U.amounts(0.0), 0.0)


def test_smoothing_keeps_size_and_match_shape_lands_on_the_target():
    u, v = np.meshgrid(np.linspace(0, 2 * np.pi, 40, endpoint=False), np.linspace(0.1, np.pi - 0.1, 20))
    r = 1 + 0.2 * np.sin(5 * u) * np.sin(3 * v)        # a bumpy sphere
    V = np.c_[(r * np.sin(v) * np.cos(u)).ravel(), (r * np.sin(v) * np.sin(u)).ravel(), (r * np.cos(v)).ravel()]
    idx = np.arange(800).reshape(20, 40)
    F = np.array([t for i in range(19) for j in range(40)
                  for t in ((idx[i, j], idx[i + 1, j], idx[i + 1, (j + 1) % 40]), (idx[i, j], idx[i + 1, (j + 1) % 40], idx[i, (j + 1) % 40]))])
    snaps = sm.smoothing_flow(V, F, iterations=300, keep=6)
    assert len(snaps) == 7 and np.array_equal(snaps[0], V)
    rad = lambda X: np.linalg.norm(X, axis=1)  # noqa: E731
    assert rad(snaps[-1]).std() < 0.6 * rad(V).std(), "bumps smoothed"
    assert abs(rad(snaps[-1]).mean() - rad(V).mean()) < 0.1, "without shrinking"
    target = np.random.default_rng(0).normal(size=(5000, 3))
    target = 2.0 * target / np.linalg.norm(target, axis=1, keepdims=True)
    M = sm.match_shape(V, target, center=(0, 0, 0))
    assert np.allclose(rad(M), 2.0, atol=0.02)
    assert np.allclose(M / rad(M)[:, None], V / rad(V)[:, None]), "each vertex moves along its own direction"


def test_lift_keeps_the_drawing_at_zero_and_tilts_it_later():
    from splinx.anim.morphs import capture

    def square():
        sx.poly(np.array([[0, 0], [100, 0], [100, 100], [0, 100]], float), closed=True, fill="#ff0000", stroke=None)

    flat = capture(square).items[0].points()
    at0 = capture(lambda: sx.lift(square, 0.0)).items[0].points()
    assert np.allclose(at0, flat, atol=0.01), "paths keep two decimals"
    tilted = capture(lambda: sx.lift(square, 1.0, tilt=60, turn=0)).items[0].points()
    assert np.ptp(tilted[:, 1]) < 0.75 * np.ptp(flat[:, 1]), "tipped back: shorter on screen"
    raised = capture(lambda: sx.lift(square, 1.0, tilt=60, turn=0, heights=lambda x, y: 0 * x + 40)).items[0].points()
    assert raised[:, 1].mean() < tilted[:, 1].mean(), "heights rise (up the page)"


def test_dissolve_goes_from_a_to_b(monkeypatch):
    import splinx.draw as d
    from splinx.anim import lift
    a = np.zeros((40, 60, 3), np.uint8)
    b = np.full((40, 60, 3), 200, np.uint8)
    seen = {}
    monkeypatch.setattr(d, "image", lambda arr, *box, **kw: seen.update(img=arr))
    for style in ("noise", "wipe", "radial", "pixels"):
        lift.dissolve(a, b, 0.0, 0, 0, 60, 40, style=style)
        assert seen["img"][..., :3].max() == 0
        lift.dissolve(a, b, 1.0, 0, 0, 60, 40, style=style)
        assert seen["img"][..., :3].min() == 200
        lift.dissolve(a, b, 0.5, 0, 0, 60, 40, style=style)
        assert 0.15 < (seen["img"][..., 0] > 100).mean() < 0.85, style
    with pytest.raises(ValueError):
        lift.dissolve(a, b, 0.5, 0, 0, 60, 40, style="swirl")
