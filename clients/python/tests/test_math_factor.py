"""Factorisations: the factors multiply back to A, rotations stay rigid, the plane ends at A."""
import numpy as np
import pytest

from splinx import draw as sx
import splinx.math as sm


def _play(L, F):
    seq = sx.Sequence()
    seq.add(L, F)
    for s in F.steps():
        seq.play(s, duration=1)
    return seq


@pytest.mark.parametrize("A", [[[2, 1], [1, 2]], [[3, 1], [0, 2]], [[1, 2], [3, 1]], [[2, 0], [0, 2]]])
def test_eigen_decomposition_rebuilds_a(A):
    P = sx.Plot(0, 0, 300, 200, (-4, 4), (-3, 3))
    L = sm.LinearMap(P)
    E = sm.EigenDecomposition(L, A, 10, 30)
    assert np.allclose(E.P @ E.D @ E.Pinv, A)
    seq = _play(L, E)
    seq._update_values(1.0)
    assert np.allclose(L.matrix(), E.Pinv)
    seq._update_values(seq.duration)
    assert np.allclose(L.matrix(), A)
    assert sx.capture(E).items


def test_eigenvectors_read_well():
    E = sm.EigenDecomposition(sm.LinearMap(sx.Plot(0, 0, 300, 200, (-4, 4), (-3, 3))), [[2, 1], [1, 2]], 0, 0)
    assert np.allclose(np.abs(E.P), 1), "(1, 1) and (−1, 1), not 0.71s"


def test_no_real_eigenbasis_is_refused():
    L = sm.LinearMap(sx.Plot(0, 0, 300, 200, (-4, 4), (-3, 3)))
    with pytest.raises(ValueError):
        sm.EigenDecomposition(L, [[1, 1], [0, 1]], 0, 0)
    with pytest.raises(ValueError):
        sm.EigenDecomposition(L, [[0, -1], [1, 0]], 0, 0)


@pytest.mark.parametrize("A", [[[1, 2], [-0.5, 1.5]], [[2, 1], [1, 3]], [[0, -2], [1, 0]], [[1, 2], [3, 1]]])
def test_svd_rotate_stretch_rotate(A):
    P = sx.Plot(0, 0, 300, 200, (-4, 4), (-3, 3))
    L = sm.LinearMap(P)
    S = sm.SVD(L, A, 10, 30)
    assert np.allclose(S.U @ S.S @ S.Vt, A)
    assert np.linalg.det(S.Vt) == pytest.approx(1), "V a rotation"
    assert np.all(np.diag(S.S) >= 0)
    seq = _play(L, S)
    for t in np.linspace(0, 1, 9):  # Vᵀ: rigid all the way
        seq._update_values(float(t))
        M = L.matrix()
        assert np.allclose(M.T @ M, np.eye(2), atol=1e-9)
    seq._update_values(seq.duration)
    assert np.allclose(L.matrix(), A)
