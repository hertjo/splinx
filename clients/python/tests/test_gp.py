"""Geometry processing: the operators, sparse solves and eigenmodes (native and numpy agree), the heat method."""
import numpy as np
import pytest

from splinx.math import gp


def icosphere(k):
    t = (1 + 5 ** 0.5) / 2
    V = np.array([[-1, t, 0], [1, t, 0], [-1, -t, 0], [1, -t, 0], [0, -1, t], [0, 1, t], [0, -1, -t], [0, 1, -t],
                  [t, 0, -1], [t, 0, 1], [-t, 0, -1], [-t, 0, 1]], float)
    F = np.array([[0, 11, 5], [0, 5, 1], [0, 1, 7], [0, 7, 10], [0, 10, 11], [1, 5, 9], [5, 11, 4], [11, 10, 2],
                  [10, 7, 6], [7, 1, 8], [3, 9, 4], [3, 4, 2], [3, 2, 6], [3, 6, 8], [3, 8, 9], [4, 9, 5], [2, 4, 11],
                  [6, 2, 10], [8, 6, 7], [9, 8, 1]])
    V /= np.linalg.norm(V, axis=1)[:, None]
    for _ in range(k):
        cache, Vl, Fn = {}, list(V), []

        def mid(a, b):
            key = (min(a, b), max(a, b))
            if key not in cache:
                m = (Vl[a] + Vl[b]) / 2
                Vl.append(m / np.linalg.norm(m))
                cache[key] = len(Vl) - 1
            return cache[key]
        for a, b, c in F:
            ab, bc, ca = mid(a, b), mid(b, c), mid(c, a)
            Fn += [[a, ab, ca], [b, bc, ab], [c, ca, bc], [ab, bc, ca]]
        V, F = np.array(Vl), np.array(Fn)
    return V, F


SPHERE = icosphere(3)


def test_operators():
    V, F = SPHERE
    L, M = gp.laplacian(V, F), gp.mass(V, F)
    A = L.dense()
    assert np.allclose(A, A.T) and np.allclose(A.sum(1), 0, atol=1e-12)
    assert np.linalg.eigvalsh(A).min() > -1e-9, "positive semidefinite"
    assert M.sum() == pytest.approx(4 * np.pi, rel=0.01), "the sphere's area"
    u = np.random.default_rng(0).normal(size=len(V))
    assert np.allclose(L @ u, A @ u)
    # the discrete identity: div ∇u = −L u (integrated), exactly
    assert np.allclose(gp.divergence(V, F, gp.gradient(V, F, u)), -(L @ u), atol=1e-9)


def test_gradient_of_a_linear_function_is_exact():
    V = np.array([[0, 0, 0], [2, 0, 0], [0, 3, 0], [2, 3, 0.0]])
    F = np.array([[0, 1, 2], [1, 3, 2]])
    u = 1.5 * V[:, 0] - 0.5 * V[:, 1]
    assert np.allclose(gp.gradient(V, F, u), [[1.5, -0.5, 0]] * 2)


def test_native_and_numpy_solves_agree():
    V, F = SPHERE
    A = gp.Sparse.diagonal(gp.mass(V, F)) + gp.laplacian(V, F) * 0.01
    b = np.random.default_rng(1).normal(size=(len(V), 2))
    x = gp.solve(A, b)
    assert np.allclose(A @ x, b, atol=1e-8)
    assert np.allclose(gp._cg(A, b[:, 0]), x[:, 0], atol=1e-7)


def test_the_spheres_spectrum():
    V, F = SPHERE
    lam, phi = gp.eigenmodes(V, F, 16)
    want = [0] + [2] * 3 + [6] * 5 + [12] * 7
    assert np.allclose(lam, want, rtol=0.02, atol=1e-6), "ℓ(ℓ+1), 2ℓ+1 times"
    M = gp.mass(V, F)
    assert np.allclose(phi.T @ (M[:, None] * phi), np.eye(16), atol=1e-6), "M-orthonormal"
    L = gp.laplacian(V, F)
    assert np.allclose(L @ phi[:, 5], lam[5] * M * phi[:, 5], atol=1e-6)


def test_heat_method_on_the_sphere():
    V, F = icosphere(4)
    d = gp.geodesic_distance(V, F, 0)
    exact = np.arccos(np.clip(V @ V[0], -1, 1))
    assert d[0] == pytest.approx(0, abs=1e-9)
    assert np.abs(d - exact).mean() < 0.02
    near = exact < 2.5   # (the method is least accurate at the antipode)
    assert np.abs(d - exact)[near].max() < 0.06


def test_geodesic_paths_go_downhill_to_the_source():
    V, F = icosphere(4)
    d = gp.geodesic_distance(V, F, 0)
    far = int(np.argmax(d))
    P = gp.geodesic_path(V, F, d, far)
    assert np.linalg.norm(P[0] - V[far]) < 1e-12 and np.linalg.norm(P[-1] - V[0]) < 1e-12
    length = np.linalg.norm(np.diff(P, axis=0), axis=1).sum()
    assert length == pytest.approx(d[far], rel=0.08), "about the geodesic distance"


def test_without_the_helper_the_numpy_paths_agree(monkeypatch):
    V, F = icosphere(2)
    lam_native, _ = gp.eigenmodes(V, F, 9)
    d_native = gp.geodesic_distance(V, F, 0)
    monkeypatch.setenv("SPLINX_NATIVE", "0")
    lam, _ = gp.eigenmodes(V, F, 9)
    assert np.allclose(lam, lam_native, atol=1e-6)
    assert np.allclose(gp.geodesic_distance(V, F, 0), d_native, atol=1e-5)


def test_fill_holes_closes_and_keeps_orientation():
    V, F = icosphere(2)
    for gone in ([5], [8, 9, 10, 11]):        # one face; the four children of one face: one hole each
        Fo = np.delete(F, gone, axis=0)
        V2, F2, n = gp.fill_holes(V, Fo)
        assert n == len(V) and len(V2) == len(V) + 1
        half = np.concatenate([F2[:, [0, 1]], F2[:, [1, 2]], F2[:, [2, 0]]])
        assert len(np.unique(half, axis=0)) == len(half), "each directed edge once: one orientation"
        E = np.unique(np.sort(half, 1), axis=0)
        assert len(V2) - len(E) + len(F2) == 2, "a closed sphere again"


def test_conformal_flow_rounds_an_ellipsoid_and_keeps_its_area():
    V, F = icosphere(3)
    E = V * [1.0, 0.6, 0.35]
    S = gp.mean_curvature_flow(E, F, steps=16, h=0.05 * gp.mass(E, F).sum())
    X = S[-1]
    r = np.linalg.norm(X - X.mean(0), axis=1)
    assert r.std() / r.mean() < 0.02, "round (to the mesh's resolution)"
    assert gp.mass(X, F).sum() == pytest.approx(gp.mass(E, F).sum(), rel=1e-9)
    # conformal: the angles of each triangle about kept, ellipsoid → sphere (the map is close to angle-preserving)
    def angles(P):
        T = P[F]
        out = []
        for c in range(3):
            a, b = T[:, (c + 1) % 3] - T[:, c], T[:, (c + 2) % 3] - T[:, c]
            out.append(np.arccos(np.clip((a * b).sum(1) / np.linalg.norm(a, axis=1) / np.linalg.norm(b, axis=1), -1, 1)))
        return np.stack(out, 1)
    assert np.median(np.abs(angles(X) - angles(E))) < 0.06
    S2 = gp.mean_curvature_flow(V, F, steps=3, h=0.05 * gp.mass(V, F).sum())
    assert np.allclose(np.linalg.norm(S2[-1] - S2[-1].mean(0), axis=1), np.linalg.norm(V, axis=1), atol=4e-3), \
        "a sphere stays a sphere"


def test_checkerboard_on_sphere_coordinates():
    V, F = icosphere(3)
    uv = gp.sphere_coordinates(V)
    assert np.all(np.abs(uv[:, 1]) <= np.pi / 2 + 1e-12)
    c = gp.checkerboard(uv, cells=(4, 2))
    assert set(map(tuple, c.astype(int))) == {(236, 233, 255), (59, 57, 144)}


def test_spectral_reconstruction_converges():
    V, F = icosphere(2)
    E = V * [1.0, 0.7, 0.5]
    lam, phi = gp.eigenmodes(E, F, len(E))
    M = gp.mass(E, F)
    c = phi.T @ (M[:, None] * E)
    errs = [np.sqrt((M[:, None] * (phi[:, :k] @ c[:k] - E) ** 2).sum()) for k in (1, 4, 10, 40, len(E))]
    assert all(a >= b - 1e-12 for a, b in zip(errs, errs[1:])), "more harmonics, closer"
    assert errs[-1] < 1e-8, "all of them: exact"


def test_stereographic_projection():
    t = np.linspace(0, 2 * np.pi, 9)[:-1]
    eq = np.c_[np.cos(t), np.sin(t), np.zeros_like(t)]
    P = np.vstack([eq, [[0, 0, -1.0]]])
    uv = gp.stereographic(P, pole=(0, 0, 1))
    assert np.allclose(np.linalg.norm(uv[:-1], axis=1), 1), "the equator: the unit circle"
    assert np.allclose(uv[-1], 0), "the pole's antipode: the origin"


def test_conformal_flattening_keeps_angles():
    errs = []
    for k in (3, 4):
        V, F = icosphere(k)
        E = V * [1.0, 0.7, 0.5]
        uv = gp.conformal_flatten(E, F)
        assert np.all(np.isfinite(uv))
        errs.append(np.degrees(np.median(gp.angle_distortion(E, F, uv))))
    assert errs[1] < 3.0 and errs[1] < 0.6 * errs[0], "angles kept, better as the mesh refines"


def test_direction_fields_obey_poincare_hopf():
    V, F = icosphere(3)
    for n in (1, 2, 4):
        f = gp.direction_field(V, F, n)
        assert abs(f.energy - n) / n < 0.05            # on the unit sphere the smoothest n-field's eigenvalue is n
        faces, index = gp.singularities(f)
        assert abs(index.sum() - 2) < 1e-9             # Poincaré–Hopf: χ = 2
        assert np.allclose(index * n, np.round(index * n))
        assert np.allclose(np.linalg.norm(f.vectors, axis=-1), 1)
        assert np.abs((f.vectors * f.N[:, None]).sum(-1)).max() < 1e-9   # tangent
    E = V * np.array([1.0, 0.7, 0.45])
    for n in (1, 4):
        assert abs(gp.singularities(gp.direction_field(E, F, n, smooth_steps=2))[1].sum() - 2) < 1e-9


def test_streamlines_follow_the_field():
    V, F = icosphere(3)
    f = gp.direction_field(V, F, 1)
    lines = gp.streamlines(V, F, f, count=40, steps=10)
    assert len(lines) > 30
    for L in lines:
        assert np.abs(np.linalg.norm(L, axis=1) - 1).max() < 0.05   # they stay on the surface


def test_pinned_points_ride_along():
    V, F = icosphere(3)
    f = gp.direction_field(V, F, 4)
    lines, pins = gp.streamlines(V, F, f, count=30, steps=8, anchors=True)
    assert len(lines) == len(pins) > 20
    for L, pin in zip(lines, pins):
        assert np.abs(gp.on_surface(V, F, pin) - L).max() < 1e-12
        assert np.allclose(pin[1].sum(1), 1) and pin[1].min() >= 0
        Y = gp.on_surface(V * 2.0 + 1.0, F, pin)              # an affine copy: the points move with it
        assert np.allclose(Y, L * 2.0 + 1.0)
    tri, bary = gp.locate(V, F, V[F[:5]].mean(1), F[:5, 0])
    assert np.array_equal(tri, np.arange(5)) and np.allclose(bary, 1 / 3)
