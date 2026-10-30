"""splinx.math.symmetry: dihedral groups, Cayley graphs, Platonic solids and wallpaper patterns."""
import itertools

import numpy as np
import pytest

from splinx import Session
from splinx import draw as sx
import splinx.math as sm


@pytest.mark.parametrize("n", [2, 3, 4, 6])
def test_dihedral_groups_satisfy_the_group_axioms(n):
    D = sm.Dihedral(n)
    T = D.table()
    assert T.shape == (2 * n, 2 * n)
    assert (T[0] == np.arange(2 * n)).all() and (T[:, 0] == np.arange(2 * n)).all(), "e is the identity"
    assert all(len(set(r)) == 2 * n for r in T) and all(len(set(c)) == 2 * n for c in T.T), "a Latin square"
    for a, b, c in itertools.islice(itertools.product(range(2 * n), repeat=3), 0, None, 7):
        assert T[T[a, b], c] == T[a, T[b, c]], "associative"
    for g in range(2 * n):
        assert np.allclose(D.motion(g, 1.0), D.matrix(g)) and np.allclose(D.motion(g, 0.0), np.eye(2))
        assert D.is_reflection(g) == (np.linalg.det(D.matrix(g)) < 0)
    if n >= 3:
        assert (T != T.T).any(), "not commutative"
    assert D.names[:2] == ["e", "r"] and D.tex_names[n] == "s"
    if n > 2:
        assert D.tex_names[2] == "r^{2}" and D.names[2] == "r²"


def test_the_cayley_graph_has_an_edge_per_element_and_generator():
    D = sm.Dihedral(5)
    nodes, edges = sm.cayley_graph(D, ["r", "s"])
    assert nodes.shape == (10, 2) and len(edges) == 20
    r = D.index("r")
    assert all(h == D.mul(r, g) for g, h, name in edges if name == "r")
    np.testing.assert_allclose(np.linalg.norm(nodes[:5], axis=1), 1.0)


@pytest.mark.parametrize("name, faces, k, axes", [
    ("tetrahedron", 4, 3, {3: 4, 2: 3}), ("cube", 6, 4, {4: 3, 3: 4, 2: 6}), ("octahedron", 8, 3, {4: 3, 3: 4, 2: 6}),
    ("dodecahedron", 12, 5, {5: 6, 3: 10, 2: 15}), ("icosahedron", 20, 3, {5: 6, 3: 10, 2: 15})])
def test_platonic_solids_are_regular_and_have_their_axes(name, faces, k, axes):
    V, F = sm.PLATONIC[name]
    assert len(F) == faces and all(len(f) == k for f in F)
    E = {tuple(sorted(e)) for f in F for e in zip(f, f[1:] + f[:1])}
    assert len(V) - len(E) + len(F) == 2, "Euler"
    np.testing.assert_allclose(np.linalg.norm(V, axis=1), 1.0)
    lengths = [np.linalg.norm(V[a] - V[b]) for a, b in E]
    assert max(lengths) - min(lengths) < 1e-9, "all edges equal"
    for f in F:  # counter-clockwise seen from outside: the normal points away from the centre
        P = V[f]
        assert np.cross(P[1] - P[0], P[2] - P[0]) @ P.mean(0) > 0
    assert {kk: len(a) for kk, a in sm.rotation_axes(name).items()} == axes
    R = sm.rotate_about([1, 2, 3], 0.7)
    np.testing.assert_allclose(R @ R.T, np.eye(3), atol=1e-12)


@pytest.mark.parametrize("group, ops, mirrored", [("p1", 1, 0), ("p2", 2, 0), ("pg", 2, 1), ("p4m", 8, 4),
                                                  ("p6m", 12, 6)])
def test_wallpaper_patterns_repeat_the_motif_by_the_group(group, ops, mirrored):
    flag = np.array([(0.06, 0.02), (0.1, 0.02), (0.1, 0.24), (0.3, 0.3), (0.1, 0.36), (0.1, 0.44), (0.06, 0.44)])
    tiles = sm.wallpaper(group, flag, (3, 2))
    assert len(tiles) == ops * 5 * 4, "the point group's images over the patch and its border"
    sign = lambda P: np.sign(np.sum(P[:, 0] * np.roll(P[:, 1], -1) - np.roll(P[:, 0], -1) * P[:, 1]))  # noqa: E731
    flipped = sum(sign(P) != sign(flag) for P in tiles[:ops])
    assert flipped == mirrored
    with pytest.raises(ValueError):
        sm.wallpaper("p7", flag)


def test_a_polyhedron_draws_in_a_scene(tmp_path):
    sx.use(Session())
    sx.OUT = str(tmp_path)
    try:
        def fig():
            S = sx.Scene3D(200, 150, box=((-1.2, 1.2),) * 3, res=0.25)
            V, F = sm.PLATONIC["icosahedron"]
            sm.draw_polyhedron(S, V, F, R=sm.rotate_about([0, 0, 1], 0.3))
        sx.single("poly", 200, 150, fig)
    finally:
        sx.session().close()
        sx._S = None
