"""splinx.math.mesh: discrete curvature, Gauss–Bonnet, developability, and cutting a mesh into flat pieces."""
import numpy as np
import pytest

import splinx.math as sm


def grid_mesh(X, n, m, wrap_u=False, wrap_v=False):
    """A triangle mesh of the surface X(u, v) on an n × m grid of (u, v) in [0, 1)², optionally closed in u / v."""
    u = np.arange(n) / (n if wrap_u else n - 1)
    v = np.arange(m) / (m if wrap_v else m - 1)
    U, Vv = np.meshgrid(u, v, indexing="ij")
    P = np.stack(X(U, Vv), -1).reshape(-1, 3)
    idx = np.arange(n * m).reshape(n, m)
    nu, nv = (n if wrap_u else n - 1), (m if wrap_v else m - 1)
    F = []
    for i in range(nu):
        for j in range(nv):
            a, b = idx[i, j], idx[(i + 1) % n, j]
            c, d = idx[(i + 1) % n, (j + 1) % m], idx[i, (j + 1) % m]
            F += [(a, b, c), (a, c, d)]
    return P, np.array(F)


def sphere(n=24):
    """An icosphere-free unit sphere: a cube's faces subdivided and pushed out (closed, χ = 2)."""
    s = np.linspace(-1, 1, n + 1)
    A, B = np.meshgrid(s, s, indexing="ij")
    P, F = [], []
    for axis in range(3):
        for sign in (-1, 1):
            Q = np.zeros((n + 1, n + 1, 3))
            Q[..., axis] = sign
            Q[..., (axis + 1) % 3] = A
            Q[..., (axis + 2) % 3] = B * sign
            base = len(P) * 0 + sum(len(p) for p in P)
            P.append(Q.reshape(-1, 3))
            idx = np.arange((n + 1) ** 2).reshape(n + 1, n + 1) + base
            for i in range(n):
                for j in range(n):
                    F += [(idx[i, j], idx[i + 1, j], idx[i + 1, j + 1]), (idx[i, j], idx[i + 1, j + 1], idx[i, j + 1])]
    P = np.concatenate(P)
    key, inv = np.unique(np.round(P, 9), axis=0, return_inverse=True)   # weld the shared cube edges
    F = inv.ravel()[np.array(F)]
    V = key / np.linalg.norm(key, axis=1, keepdims=True)
    N = sm.face_normals(V, F)
    flip = np.einsum("ij,ij->i", N, V[F].mean(1)) < 0
    F[flip] = F[flip][:, ::-1]
    return V, F


def torus(R=2.0, r=0.7, n=60, m=30):
    return grid_mesh(lambda u, v: ((R + r * np.cos(2 * np.pi * v)) * np.cos(2 * np.pi * u),
                                   (R + r * np.cos(2 * np.pi * v)) * np.sin(2 * np.pi * u), r * np.sin(2 * np.pi * v)),
                     n, m, wrap_u=True, wrap_v=True)


def cylinder(n=40, m=12):
    return grid_mesh(lambda u, v: (np.cos(2 * np.pi * u), np.sin(2 * np.pi * u), 2 * v), n, m, wrap_u=True)


def test_gauss_bonnet_holds_exactly_on_closed_and_open_meshes():
    for (V, F), chi in ((sphere(), 2), (torus(), 0), (cylinder(), 0)):
        assert sm.euler_characteristic(V, F) == chi
        total, two_pi_chi = sm.gauss_bonnet(V, F)
        assert total == pytest.approx(two_pi_chi, abs=1e-9)
    V, F = torus()
    rng = np.random.default_rng(0)
    bent = V + 0.05 * rng.standard_normal(V.shape)   # bending moves curvature around, never the total
    assert sm.gauss_bonnet(bent, F)[0] == pytest.approx(0.0, abs=1e-9)


def test_curvatures_of_a_unit_sphere():
    V, F = sphere()
    K, H = sm.gaussian_curvature(V, F), sm.mean_curvature(V, F)
    assert np.median(K) == pytest.approx(1.0, rel=0.03)
    assert np.median(H) == pytest.approx(1.0, rel=0.03), "positive on convex parts, outward normals"
    k1, k2 = sm.principal_curvatures(V, F)
    assert np.all(k1 >= k2) and np.median(k1) == pytest.approx(1.0, rel=0.05)


def test_a_cylinder_is_flat_in_one_direction():
    V, F = cylinder(60, 16)
    inner = np.abs(V[:, 2] - 1) < 0.6
    K, H = sm.gaussian_curvature(V, F)[inner], sm.mean_curvature(V, F)[inner]
    assert np.abs(K).max() < 1e-6
    assert np.median(H) == pytest.approx(0.5, rel=0.03)
    d1, d2 = sm.principal_directions(V, F)
    assert np.median(np.abs(d2[inner, 2])) > 0.99, "the least bent direction runs along the axis"
    assert sm.developability(V, F)[inner].max() < 1e-9


def test_the_torus_has_saddles_inside_and_domes_outside():
    V, F = torus()
    K = sm.gaussian_curvature(V, F)
    rho = np.hypot(V[:, 0], V[:, 1])
    assert K[rho > 2.6].min() > 0 and K[rho < 1.4].max() < 0


def test_developable_flow_lowers_the_energy_and_keeps_gauss_bonnet():
    V, F = sphere(10)
    snaps = sm.developable_flow(V, F, iterations=60, keep=6)
    assert len(snaps) == 7 and np.array_equal(snaps[0], V)
    E = [sm.developability(S, F).sum() for S in snaps]
    assert E[-1] < 0.8 * E[0]
    assert sm.gauss_bonnet(snaps[-1], F)[0] == pytest.approx(4 * np.pi, abs=1e-9)


def test_load_mesh_reads_obj_and_ply(tmp_path):
    obj = tmp_path / "quad.obj"
    obj.write_text("v 0 0 0\nv 1 0 0\nv 1 1 0\nv 0 1 0\nv 9 9 9\nf 1/1 2/2 3/3 4/4\n")
    V, F = sm.load_mesh(str(obj), normalize=False)
    assert len(V) == 4 and len(F) == 2, "polygon fanned, unused vertex dropped"
    ply = tmp_path / "tri.ply"
    ply.write_text("ply\nformat ascii 1.0\nelement vertex 3\nproperty float x\nproperty float y\nproperty float z\n"
                   "element face 1\nproperty list uchar int vertex_indices\nend_header\n0 0 0\n2 0 0\n0 2 0\n3 0 1 2\n")
    V, F = sm.load_mesh(str(ply))
    assert F.tolist() == [[0, 1, 2]] and np.abs(V).max() == pytest.approx(1.0)


def test_smooth_values_averages_noise_away():
    V, F = sphere(12)
    noisy = np.random.default_rng(1).standard_normal(len(V))
    assert sm.smooth_values(V, F, noisy, 8).std() < 0.3 * noisy.std()


def test_a_cylinder_patch_flattens_without_stretch():
    V, F = grid_mesh(lambda u, v: (np.cos(2 * u), np.sin(2 * u), v), 30, 12)
    U = sm.flatten_patch(V, F)
    assert np.percentile(sm.patch_stretch(V, F, U), 95) < 0.01
    edges = np.r_[F[:, [0, 1]], F[:, [1, 2]]]
    l3 = np.linalg.norm(V[edges[:, 0]] - V[edges[:, 1]], axis=1)
    l2 = np.linalg.norm(U[edges[:, 0]] - U[edges[:, 1]], axis=1)
    assert np.abs(l2 / l3 - 1).max() < 0.02, "lengths kept: an isometry"


def test_papercraft_cuts_a_sphere_into_flat_pieces():
    V, F = sphere(16)
    P = sm.papercraft(V, F, pieces=12, tolerance=0.1, min_faces=40)
    assert len(P) >= 6
    assert np.array_equal(np.sort(np.concatenate([p["faces"] for p in P.pieces])), np.arange(len(F)))
    assert max(p["stretch"] for p in P.pieces) <= 0.1
    for p in P.pieces:
        assert np.isfinite(sm.patch_stretch(V[p["verts"]], p["F"], p["uv"])).all(), "no face turned over"
    assert len(P.seams) and np.all(P.labels[P.seams].shape == P.seams.shape)
    cols = P.colors()
    assert cols.shape == (len(P), 3)
    # the packed sheet: no two pieces' boxes overlap
    boxes = [(o - np.ptp(p["uv"], 0) / 2, o + np.ptp(p["uv"], 0) / 2) for o, p in zip(P.sheet, P.pieces)]
    for i in range(len(boxes)):
        for j in range(i + 1, len(boxes)):
            (a0, a1), (b0, b1) = boxes[i], boxes[j]
            assert np.any(a1 <= b0 + 1e-9) or np.any(b1 <= a0 + 1e-9)


def test_obj_text_writes_vertex_colours():
    from splinx.three.live import obj_text
    V = np.array([[0, 0, 0], [1, 0, 0], [0, 1, 0]], float)
    text = obj_text(V, [[0, 1, 2]], colors=[[255, 0, 0], [0, 255, 0], [0, 0, 255]])
    assert text.splitlines()[:3] == ["v 0 0 0 1.0000 0.0000 0.0000", "v 1 0 0 0.0000 1.0000 0.0000",
                                     "v 0 1 0 0.0000 0.0000 1.0000"]
    assert obj_text(V, [[0, 1, 2]], colors=np.full((3, 3), 0.5)).splitlines()[0].endswith("0.5000 0.5000 0.5000")
    assert obj_text(V, [[0, 1, 2]]).splitlines()[0] == "v 0 0 0"
